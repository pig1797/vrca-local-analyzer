use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, BufWriter, Cursor, Read, Seek, SeekFrom, Write};
use std::path::Path;
use xz2::read::XzDecoder;
use xz2::stream::{LzmaOptions, Stream};
use xz2::write::XzEncoder;

const MAX_META_BYTES: usize = 32 * 1024 * 1024;
const MAX_SINGLE_NODE_BYTES: usize = 512 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct BlockInfo {
    pub uncompressed_size: u32,
    pub compressed_size: u32,
    pub flags: u16,
}

#[derive(Debug, Clone)]
pub struct DirectoryNode {
    pub index: usize,
    pub offset: u64,
    pub size: u64,
    pub flags: u32,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct UnityFsBundle {
    pub signature: String,
    pub format_version: u32,
    pub version_player: String,
    pub version_engine: String,
    pub bundle_size: u64,
    pub compressed_meta_size: u32,
    pub uncompressed_meta_size: u32,
    pub header_flags: u32,
    pub uses_block_alignment: bool,
    pub uses_new_archive_flags: bool,
    pub data_start: u64,
    pub uncompressed_data_hash: [u8; 16],
    pub blocks: Vec<BlockInfo>,
    pub nodes: Vec<DirectoryNode>,
    pub source_sha256: String,
}

#[derive(Debug, Clone)]
pub struct ExtractedNode {
    pub node: DirectoryNode,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct FixedBytePatch {
    pub node_index: usize,
    pub offset_in_node: usize,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
    pub description: String,
}

fn read_u16_be<R: Read>(r: &mut R) -> Result<u16, String> {
    let mut b = [0u8; 2];
    r.read_exact(&mut b).map_err(|e| format!("读取 u16 失败: {e}"))?;
    Ok(u16::from_be_bytes(b))
}

fn read_u32_be<R: Read>(r: &mut R) -> Result<u32, String> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).map_err(|e| format!("读取 u32 失败: {e}"))?;
    Ok(u32::from_be_bytes(b))
}

fn read_i32_be<R: Read>(r: &mut R) -> Result<i32, String> {
    Ok(read_u32_be(r)? as i32)
}

fn read_u64_be<R: Read>(r: &mut R) -> Result<u64, String> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b).map_err(|e| format!("读取 u64 失败: {e}"))?;
    Ok(u64::from_be_bytes(b))
}

fn read_cstring<R: Read>(r: &mut R, limit: usize) -> Result<String, String> {
    let mut buf = Vec::with_capacity(32);
    let mut byte = [0u8; 1];
    for _ in 0..limit {
        r.read_exact(&mut byte)
            .map_err(|e| format!("读取字符串失败: {e}"))?;
        if byte[0] == 0 {
            return String::from_utf8(buf)
                .map_err(|_| "UnityFS 头部包含非法 UTF-8 字符串".to_string());
        }
        buf.push(byte[0]);
    }
    Err("UnityFS 字符串超出安全长度上限".to_string())
}

fn write_cstring<W: Write>(w: &mut W, s: &str) -> Result<(), String> {
    w.write_all(s.as_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&[0u8]).map_err(|e| e.to_string())
}

pub fn parse_engine_tuple(version_engine: &str) -> (u32, u32, u32) {
    let mut nums = [0u32; 3];
    let mut idx = 0;
    let mut cur = String::new();
    for ch in version_engine.chars() {
        if ch.is_ascii_digit() {
            cur.push(ch);
        } else if !cur.is_empty() {
            if let Ok(v) = cur.parse::<u32>() {
                nums[idx] = v;
            }
            cur.clear();
            idx += 1;
            if idx >= 3 {
                break;
            }
        }
    }
    if idx < 3 && !cur.is_empty() {
        if let Ok(v) = cur.parse::<u32>() {
            nums[idx] = v;
        }
    }
    (nums[0], nums[1], nums[2])
}

fn read_lzma_exact_or_eos<R: Read>(decoder: &mut R, dst: &mut [u8]) -> Result<(), std::io::Error> {
    let mut filled = 0usize;
    while filled < dst.len() {
        match decoder.read(&mut dst[filled..]) {
            Ok(0) => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    format!("LZMA 流提前结束 ({}/{})", filled, dst.len()),
                ));
            }
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn build_lzma_alone_header(
    header5: &[u8; 5],
    uncompressed_size: u64,
) -> Result<([u8; 13], Stream), String> {
    let props = header5[0];
    if props >= 9 * 5 * 5 {
        return Err(format!("非法 LZMA 属性字节: 0x{props:02x}"));
    }
    let dict_size = u32::from_le_bytes([header5[1], header5[2], header5[3], header5[4]]);
    if dict_size > 256 * 1024 * 1024 {
        return Err(format!("LZMA 字典过大: {dict_size} bytes"));
    }
    let mut hdr13 = [0u8; 13];
    hdr13[..5].copy_from_slice(header5);
    hdr13[5..13].copy_from_slice(&uncompressed_size.to_le_bytes());
    let stream = Stream::new_lzma_decoder(1024 * 1024 * 1024)
        .map_err(|e| format!("创建 LZMA 解码器失败: {e}"))?;
    Ok((hdr13, stream))
}

pub fn decompress_unity_block(
    compressed: &[u8],
    uncompressed_size: usize,
    flags: u32,
) -> Result<Vec<u8>, String> {
    let kind = flags & 0x3F;
    match kind {
        0 => {
            if compressed.len() != uncompressed_size {
                return Err(format!(
                    "未压缩块长度不匹配: 实际 {} != 声明 {}",
                    compressed.len(),
                    uncompressed_size
                ));
            }
            Ok(compressed.to_vec())
        }
        1 => {
            if compressed.len() < 5 {
                return Err("LZMA 块不足 5 字节头".to_string());
            }
            let header5: [u8; 5] = compressed[..5].try_into().unwrap();

            let (hdr_eos, stream_eos) = build_lzma_alone_header(&header5, u64::MAX)?;
            let chained = Cursor::new(hdr_eos).chain(&compressed[5..]);
            let mut decoder = XzDecoder::new_stream(chained, stream_eos);
            let mut out = vec![0u8; uncompressed_size];
            if read_lzma_exact_or_eos(&mut decoder, &mut out).is_ok() {
                return Ok(out);
            }

            let (hdr_exact, stream_exact) =
                build_lzma_alone_header(&header5, uncompressed_size as u64)?;
            let chained2 = Cursor::new(hdr_exact).chain(&compressed[5..]);
            let mut decoder2 = XzDecoder::new_stream(chained2, stream_exact);
            out.fill(0);
            read_lzma_exact_or_eos(&mut decoder2, &mut out)
                .map_err(|e| format!("LZMA 解压失败: {e}"))?;
            Ok(out)
        }
        2 | 3 => lz4_flex::block::decompress(compressed, uncompressed_size)
            .map_err(|e| format!("LZ4 解压失败: {e}")),
        other => Err(format!("不支持的 UnityFS 压缩类型: {other}")),
    }
}

pub fn compress_unity_block(raw: &[u8], kind: u32) -> Result<(Vec<u8>, u16), String> {
    match kind & 0x3F {
        0 => Ok((raw.to_vec(), 0)),
        1 => {
            let dict_size: u32 = 8 * 1024 * 1024;
            let mut opts =
                LzmaOptions::new_preset(5).map_err(|e| format!("LZMA 编码预设失败: {e}"))?;
            opts.literal_context_bits(3);
            opts.literal_position_bits(0);
            opts.position_bits(2);
            opts.dict_size(dict_size);
            let stream =
                Stream::new_lzma_encoder(&opts).map_err(|e| format!("创建 LZMA 编码器失败: {e}"))?;
            let mut alone = Vec::with_capacity(raw.len() / 2 + 64);
            {
                let mut encoder = XzEncoder::new_stream(&mut alone, stream);
                encoder
                    .write_all(raw)
                    .map_err(|e| format!("LZMA 写入失败: {e}"))?;
                encoder
                    .finish()
                    .map_err(|e| format!("LZMA 收尾失败: {e}"))?;
            }
            if alone.len() < 13 {
                return Err("LZMA 编码产物异常过短".to_string());
            }

            let mut out = Vec::with_capacity(alone.len() - 8);
            out.extend_from_slice(&alone[..5]);
            out.extend_from_slice(&alone[13..]);
            Ok((out, 1))
        }
        2 | 3 => {
            let compressed = lz4_flex::block::compress(raw);
            if compressed.len() >= raw.len() {
                Ok((raw.to_vec(), 0))
            } else {
                Ok((compressed, 2))
            }
        }
        other => Err(format!("不支持的写回压缩类型: {other}")),
    }
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let f = File::open(path).map_err(|e| format!("无法打开文件 {}: {e}", path.display()))?;
    let mut reader = BufReader::with_capacity(1024 * 1024, f);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("读取文件失败: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:X}", hasher.finalize()))
}

impl UnityFsBundle {
    pub fn inspect(path: &Path) -> Result<Self, String> {
        let meta = std::fs::metadata(path)
            .map_err(|e| format!("无法读取文件元数据 {}: {e}", path.display()))?;
        let actual_len = meta.len();
        if actual_len < 32 {
            return Err("文件过小，不是有效的 .vrca / UnityFS 包".to_string());
        }
        let source_sha256 = sha256_file(path)?;

        let f = File::open(path).map_err(|e| format!("打开文件失败: {e}"))?;
        let mut r = BufReader::new(f);

        let signature = read_cstring(&mut r, 32)?;
        if signature != "UnityFS" {
            return Err(format!("不支持的资源包签名 `{signature}`（仅支持 UnityFS）"));
        }
        let format_version = read_u32_be(&mut r)?;
        let version_player = read_cstring(&mut r, 128)?;
        let version_engine = read_cstring(&mut r, 128)?;
        let bundle_size = read_u64_be(&mut r)?;
        let compressed_meta_size = read_u32_be(&mut r)?;
        let uncompressed_meta_size = read_u32_be(&mut r)?;
        let header_flags = read_u32_be(&mut r)?;

        if bundle_size < 32 {
            return Err(format!("UnityFS 声明长度异常过小 ({bundle_size})，属于空壳或损坏文件"));
        }
        if actual_len < bundle_size {
            return Err(format!(
                "UnityFS 文件被截断：声明长度 ({bundle_size}) 大于实际文件大小 ({actual_len})"
            ));
        }
        if (compressed_meta_size as usize) > MAX_META_BYTES
            || (uncompressed_meta_size as usize) > MAX_META_BYTES
        {
            return Err("UnityFS 块目录元数据超出安全上限".to_string());
        }

        let ver = parse_engine_tuple(&version_engine);
        let uses_new_archive_flags = !(ver.0 < 2020
            || (ver.0 == 2020 && ver < (2020, 3, 34))
            || (ver.0 == 2021 && ver < (2021, 3, 2))
            || (ver.0 == 2022 && ver < (2022, 1, 1)));

        let encrypted = if uses_new_archive_flags {
            (header_flags & 0x1400) != 0
        } else {
            (header_flags & 0x0200) != 0
        };
        if encrypted {
            return Err("该 UnityFS 包启用了引擎级流加密 (AssetBundleEncryption)，不支持直接解析".to_string());
        }

        let uses_block_alignment =
            format_version >= 7 || (ver.0 == 2019 && ver >= (2019, 4, 15));
        if uses_block_alignment {
            let pos = r.stream_position().map_err(|e| e.to_string())?;
            let aligned = (pos + 15) & !15;
            r.seek(SeekFrom::Start(aligned)).map_err(|e| e.to_string())?;
        }

        let after_header = r.stream_position().map_err(|e| e.to_string())?;
        let blocks_info_at_end = (header_flags & 0x80) != 0;
        let mut comp_meta = vec![0u8; compressed_meta_size as usize];
        if blocks_info_at_end {
            if bundle_size < compressed_meta_size as u64 {
                return Err("UnityFS 尾部元数据越界".to_string());
            }
            r.seek(SeekFrom::Start(bundle_size - compressed_meta_size as u64))
                .map_err(|e| e.to_string())?;
            r.read_exact(&mut comp_meta)
                .map_err(|e| format!("读取尾部块目录失败: {e}"))?;
            r.seek(SeekFrom::Start(after_header))
                .map_err(|e| e.to_string())?;
        } else {
            r.read_exact(&mut comp_meta)
                .map_err(|e| format!("读取头部块目录失败: {e}"))?;
        }

        let mut data_start = r.stream_position().map_err(|e| e.to_string())?;
        if uses_new_archive_flags && (header_flags & 0x200) != 0 {
            data_start = (data_start + 15) & !15;
        }

        let meta_raw =
            decompress_unity_block(&comp_meta, uncompressed_meta_size as usize, header_flags)?;
        let mut mr = Cursor::new(meta_raw.as_slice());
        let mut uncompressed_data_hash = [0u8; 16];
        mr.read_exact(&mut uncompressed_data_hash)
            .map_err(|e| format!("读取块目录哈希失败: {e}"))?;

        let block_count = read_i32_be(&mut mr)?;
        if !(0..=200_000).contains(&block_count) {
            return Err(format!("异常块数量: {block_count}"));
        }
        let mut blocks = Vec::with_capacity(block_count as usize);
        let mut total_uncompressed = 0u64;
        let mut total_compressed = 0u64;
        for _ in 0..block_count {
            let uncompressed_size = read_u32_be(&mut mr)?;
            let compressed_size = read_u32_be(&mut mr)?;
            let flags = read_u16_be(&mut mr)?;
            total_uncompressed = total_uncompressed.saturating_add(uncompressed_size as u64);
            total_compressed = total_compressed.saturating_add(compressed_size as u64);
            blocks.push(BlockInfo {
                uncompressed_size,
                compressed_size,
                flags,
            });
        }

        let data_limit = if blocks_info_at_end {
            bundle_size - compressed_meta_size as u64
        } else {
            bundle_size
        };
        if data_start + total_compressed > data_limit {
            return Err("UnityFS 压缩数据块超出文件物理边界".to_string());
        }

        let node_count = read_i32_be(&mut mr)?;
        if !(0..=10_000).contains(&node_count) {
            return Err(format!("异常目录节点数: {node_count}"));
        }
        let mut nodes = Vec::with_capacity(node_count as usize);
        for index in 0..(node_count as usize) {
            let offset = read_u64_be(&mut mr)?;
            let size = read_u64_be(&mut mr)?;
            let flags = read_u32_be(&mut mr)?;
            let name = read_cstring(&mut mr, 2048)?;
            if offset.saturating_add(size) > total_uncompressed {
                return Err(format!("目录节点 `{name}` 越界"));
            }
            nodes.push(DirectoryNode {
                index,
                offset,
                size,
                flags,
                name,
            });
        }

        Ok(Self {
            signature,
            format_version,
            version_player,
            version_engine,
            bundle_size,
            compressed_meta_size,
            uncompressed_meta_size,
            header_flags,
            uses_block_alignment,
            uses_new_archive_flags,
            data_start,
            uncompressed_data_hash,
            blocks,
            nodes,
            source_sha256,
        })
    }

    pub fn extract_serialized_nodes(&self, path: &Path) -> Result<Vec<ExtractedNode>, String> {
        let selected: Vec<&DirectoryNode> = self
            .nodes
            .iter()
            .filter(|n| {
                let lower = n.name.to_ascii_lowercase();
                !lower.ends_with(".ress")
                    && !lower.ends_with(".resource")
                    && !lower.ends_with(".sharedassets.ress")
            })
            .collect();
        if selected.is_empty() {
            return Err("UnityFS 中未找到可解析的序列化资产节点 (CAB-*)".to_string());
        }
        for n in &selected {
            if n.size as usize > MAX_SINGLE_NODE_BYTES {
                return Err(format!("序列化节点 `{}` 过大 ({} MiB)", n.name, n.size >> 20));
            }
        }

        let max_needed_end = selected
            .iter()
            .map(|n| n.offset + n.size)
            .max()
            .unwrap_or(0);

        let mut buffers: Vec<Vec<u8>> = selected
            .iter()
            .map(|n| Vec::with_capacity(n.size as usize))
            .collect();

        let f = File::open(path).map_err(|e| format!("打开文件失败: {e}"))?;
        let mut r = BufReader::with_capacity(512 * 1024, f);
        r.seek(SeekFrom::Start(self.data_start))
            .map_err(|e| e.to_string())?;

        let mut stream_offset = 0u64;
        for blk in &self.blocks {
            let blk_start = stream_offset;
            let blk_end = blk_start + blk.uncompressed_size as u64;
            if blk_start >= max_needed_end {
                break;
            }
            let needed = selected
                .iter()
                .any(|n| n.offset < blk_end && n.offset + n.size > blk_start);
            if !needed {
                r.seek(SeekFrom::Current(blk.compressed_size as i64))
                    .map_err(|e| e.to_string())?;
                stream_offset = blk_end;
                continue;
            }

            let kind = (blk.flags & 0x3F) as u32;
            if kind == 1 && blk_end > max_needed_end + (4 * 1024 * 1024) {

                let need_in_block = (max_needed_end - blk_start) as usize;
                let block_file_start = r.stream_position().map_err(|e| e.to_string())?;
                let next_block_file_pos = block_file_start + blk.compressed_size as u64;
                let mut header5 = [0u8; 5];
                r.read_exact(&mut header5)
                    .map_err(|e| format!("读取 LZMA 头失败: {e}"))?;
                let (hdr13, stream) = build_lzma_alone_header(&header5, u64::MAX)?;
                let limited =
                    Cursor::new(hdr13).chain((&mut r).take((blk.compressed_size - 5) as u64));
                let mut decoder = XzDecoder::new_stream(limited, stream);
                let mut partial = vec![0u8; need_in_block];
                if read_lzma_exact_or_eos(&mut decoder, &mut partial).is_err() {
                    r.seek(SeekFrom::Start(block_file_start + 5))
                        .map_err(|e| e.to_string())?;
                    let (hdr_exact, stream_exact) =
                        build_lzma_alone_header(&header5, blk.uncompressed_size as u64)?;
                    let limited2 = Cursor::new(hdr_exact)
                        .chain((&mut r).take((blk.compressed_size - 5) as u64));
                    let mut decoder2 = XzDecoder::new_stream(limited2, stream_exact);
                    partial.fill(0);
                    read_lzma_exact_or_eos(&mut decoder2, &mut partial)
                        .map_err(|e| format!("流式解压 CAB 节点失败: {e}"))?;
                }
                copy_slice_to_selected(blk_start, &partial, &selected, &mut buffers);
                r.seek(SeekFrom::Start(next_block_file_pos))
                    .map_err(|e| e.to_string())?;
                break;
            } else {
                let mut comp = vec![0u8; blk.compressed_size as usize];
                r.read_exact(&mut comp)
                    .map_err(|e| format!("读取压缩块失败: {e}"))?;
                let raw = decompress_unity_block(&comp, blk.uncompressed_size as usize, kind)?;
                copy_slice_to_selected(blk_start, &raw, &selected, &mut buffers);
            }
            stream_offset = blk_end;
        }

        let mut out = Vec::with_capacity(selected.len());
        for (node, bytes) in selected.into_iter().zip(buffers.into_iter()) {
            if bytes.len() != node.size as usize {
                return Err(format!(
                    "节点 `{}` 提取长度不完整 ({}/{})",
                    node.name,
                    bytes.len(),
                    node.size
                ));
            }
            out.push(ExtractedNode {
                node: node.clone(),
                bytes,
            });
        }
        Ok(out)
    }

    pub fn extract_node_ranges(
        &self,
        path: &Path,
        requests: &[(String, u64, usize)],
    ) -> Result<Vec<Vec<u8>>, String> {
        if requests.is_empty() {
            return Ok(Vec::new());
        }
        let mut resolved: Vec<Option<(u64, u64)>> = Vec::with_capacity(requests.len());
        let mut out: Vec<Vec<u8>> = Vec::with_capacity(requests.len());
        let mut max_needed_end = 0u64;

        for (req_path, rel_off, size) in requests {
            let base = req_path
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(req_path.as_str())
                .to_ascii_lowercase();
            let matched = self.nodes.iter().find(|n| {
                let nl = n.name.to_ascii_lowercase();
                nl == base || nl.ends_with(&base)
            });
            if let Some(node) = matched {
                if *size > 0 && rel_off.saturating_add(*size as u64) <= node.size {
                    let abs_start = node.offset + *rel_off;
                    let abs_end = abs_start + *size as u64;
                    max_needed_end = max_needed_end.max(abs_end);
                    resolved.push(Some((abs_start, abs_end)));
                    out.push(vec![0u8; *size]);
                    continue;
                }
            }
            resolved.push(None);
            out.push(Vec::new());
        }

        if max_needed_end == 0 {
            return Ok(out);
        }

        let copy_chunk = |chunk_start: u64,
                          chunk: &[u8],
                          resolved: &[Option<(u64, u64)>],
                          out: &mut [Vec<u8>]| {
            let chunk_end = chunk_start + chunk.len() as u64;
            for (idx, range_opt) in resolved.iter().enumerate() {
                let Some((r_start, r_end)) = *range_opt else {
                    continue;
                };
                let lo = chunk_start.max(r_start);
                let hi = chunk_end.min(r_end);
                if lo < hi {
                    let src_lo = (lo - chunk_start) as usize;
                    let src_hi = (hi - chunk_start) as usize;
                    let dst_lo = (lo - r_start) as usize;
                    let dst_hi = dst_lo + (src_hi - src_lo);
                    out[idx][dst_lo..dst_hi].copy_from_slice(&chunk[src_lo..src_hi]);
                }
            }
        };

        let f = File::open(path).map_err(|e| format!("打开文件失败: {e}"))?;
        let mut r = BufReader::with_capacity(512 * 1024, f);
        r.seek(SeekFrom::Start(self.data_start))
            .map_err(|e| e.to_string())?;

        let mut stream_offset = 0u64;
        for blk in &self.blocks {
            let blk_start = stream_offset;
            let blk_end = blk_start + blk.uncompressed_size as u64;
            if blk_start >= max_needed_end {
                break;
            }
            let needed = resolved.iter().any(|ro| {
                ro.map(|(s, e)| s < blk_end && e > blk_start)
                    .unwrap_or(false)
            });
            if !needed {
                r.seek(SeekFrom::Current(blk.compressed_size as i64))
                    .map_err(|e| e.to_string())?;
                stream_offset = blk_end;
                continue;
            }

            let kind = (blk.flags & 0x3F) as u32;
            if kind == 1 && blk.uncompressed_size > 4 * 1024 * 1024 {

                let block_file_start = r.stream_position().map_err(|e| e.to_string())?;
                let next_block_file_pos = block_file_start + blk.compressed_size as u64;
                let mut header5 = [0u8; 5];
                r.read_exact(&mut header5)
                    .map_err(|e| format!("读取 LZMA 头失败: {e}"))?;
                let stop_in_block = blk_end.min(max_needed_end) - blk_start;
                let stream_decode = |reader: &mut BufReader<File>,
                                     uncomp_hdr: u64,
                                     out_bufs: &mut [Vec<u8>]|
                 -> Result<(), String> {
                    reader
                        .seek(SeekFrom::Start(block_file_start + 5))
                        .map_err(|e| e.to_string())?;
                    let (hdr13, st) = build_lzma_alone_header(&header5, uncomp_hdr)?;
                    let limited =
                        Cursor::new(hdr13).chain(reader.take((blk.compressed_size - 5) as u64));
                    let mut dec = XzDecoder::new_stream(limited, st);
                    let mut buf = vec![0u8; 256 * 1024];
                    let mut done = 0u64;
                    while done < stop_in_block {
                        let want = ((stop_in_block - done) as usize).min(buf.len());
                        let n = dec
                            .read(&mut buf[..want])
                            .map_err(|e| format!("流式解压资源块失败: {e}"))?;
                        if n == 0 {
                            return Err("流式解压资源块提前结束".to_string());
                        }
                        copy_chunk(blk_start + done, &buf[..n], &resolved, out_bufs);
                        done += n as u64;
                    }
                    Ok(())
                };
                if stream_decode(&mut r, u64::MAX, &mut out).is_err() {
                    stream_decode(&mut r, blk.uncompressed_size as u64, &mut out)?;
                }
                r.seek(SeekFrom::Start(next_block_file_pos))
                    .map_err(|e| e.to_string())?;
            } else {
                let mut comp = vec![0u8; blk.compressed_size as usize];
                r.read_exact(&mut comp)
                    .map_err(|e| format!("读取压缩块失败: {e}"))?;
                let raw = decompress_unity_block(&comp, blk.uncompressed_size as usize, kind)?;
                copy_chunk(blk_start, &raw, &resolved, &mut out);
            }
            stream_offset = blk_end;
        }

        Ok(out)
    }

    pub fn repack_with_fixed_patches(
        &self,
        source_path: &Path,
        output_path: &Path,
        patches: &[FixedBytePatch],
    ) -> Result<(), String> {
        if patches.is_empty() {
            return Err("没有任何待写回的补丁项".to_string());
        }
        if let (Ok(src_canon), Ok(dst_canon)) =
            (source_path.canonicalize(), output_path.canonicalize())
        {
            if src_canon == dst_canon {
                return Err("安全拦截：禁止直接覆盖原始模型文件".to_string());
            }
        }

        struct AbsPatch<'a> {
            start: u64,
            end: u64,
            patch: &'a FixedBytePatch,
        }
        fn apply_overlapping_patches(
            chunk_start: u64,
            chunk_end: u64,
            buf: &mut [u8],
            overlapping: &[(usize, &AbsPatch)],
            applied_counts: &mut [usize],
        ) -> Result<(), String> {
            for (patch_idx, abs) in overlapping {
                let lo = chunk_start.max(abs.start);
                let hi = chunk_end.min(abs.end);
                for pos in lo..hi {
                    let local_idx = (pos - chunk_start) as usize;
                    let patch_byte_idx = (pos - abs.start) as usize;
                    let expected = abs.patch.before[patch_byte_idx];
                    if buf[local_idx] != expected {
                        return Err(format!(
                            "补丁 `{}` 原始字节校验失败 (偏移 0x{:X}: 实际 0x{:02X} != 期望 0x{:02X})",
                            abs.patch.description, pos, buf[local_idx], expected
                        ));
                    }
                    buf[local_idx] = abs.patch.after[patch_byte_idx];
                    applied_counts[*patch_idx] += 1;
                }
            }
            Ok(())
        }
        let mut abs_patches = Vec::with_capacity(patches.len());
        for p in patches {
            if p.before.is_empty() || p.before.len() != p.after.len() {
                return Err(format!("补丁 `{}` 长度非法（必须等长替换）", p.description));
            }
            let node = self
                .nodes
                .get(p.node_index)
                .ok_or_else(|| "补丁引用了不存在的节点索引".to_string())?;
            let end_in_node = (p.offset_in_node as u64) + (p.before.len() as u64);
            if end_in_node > node.size {
                return Err(format!("补丁 `{}` 超出序列化节点范围", p.description));
            }
            let start = node.offset + p.offset_in_node as u64;
            let end = start + p.before.len() as u64;
            abs_patches.push(AbsPatch {
                start,
                end,
                patch: p,
            });
        }
        abs_patches.sort_by_key(|a| a.start);
        for pair in abs_patches.windows(2) {
            if pair[0].end > pair[1].start {
                return Err(format!(
                    "补丁区间重叠: `{}` 与 `{}`",
                    pair[0].patch.description, pair[1].patch.description
                ));
            }
        }

        if let Some(parent) = output_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("创建导出目录失败: {e}"))?;
        }
        let partial_path = output_path.with_extension("vrca.partial");
        if partial_path.exists() {
            let _ = std::fs::remove_file(&partial_path);
        }

        let src_file = File::open(source_path).map_err(|e| format!("打开原模型失败: {e}"))?;
        let mut r = BufReader::with_capacity(1024 * 1024, src_file);
        r.seek(SeekFrom::Start(self.data_start))
            .map_err(|e| e.to_string())?;

        let mut header_prefix = Vec::with_capacity(128);
        write_cstring(&mut header_prefix, &self.signature)?;
        header_prefix.extend_from_slice(&self.format_version.to_be_bytes());
        write_cstring(&mut header_prefix, &self.version_player)?;
        write_cstring(&mut header_prefix, &self.version_engine)?;
        let header_fields_pos = header_prefix.len();
        header_prefix.extend_from_slice(&0u64.to_be_bytes());
        header_prefix.extend_from_slice(&0u32.to_be_bytes());
        header_prefix.extend_from_slice(&0u32.to_be_bytes());

        let out_header_flags: u32 = if self.uses_new_archive_flags {
            0x02C2
        } else {
            0x00C2
        };
        header_prefix.extend_from_slice(&out_header_flags.to_be_bytes());
        if self.uses_block_alignment || (self.uses_new_archive_flags && (out_header_flags & 0x200) != 0) {
            while header_prefix.len() % 16 != 0 {
                header_prefix.push(0);
            }
        }

        let mut new_blocks: Vec<BlockInfo> = Vec::with_capacity(self.blocks.len() + 64);
        let mut patch_applied_bytes = vec![0usize; abs_patches.len()];

        {
            let out_file = File::create(&partial_path)
                .map_err(|e| format!("创建临时输出文件失败: {e}"))?;
            let mut w = BufWriter::with_capacity(1024 * 1024, out_file);
            w.write_all(&header_prefix).map_err(|e| e.to_string())?;

            let mut stream_pos = 0u64;
            for blk in &self.blocks {
                let blk_start = stream_pos;
                let blk_end = blk_start + blk.uncompressed_size as u64;
                let overlapping: Vec<(usize, &AbsPatch)> = abs_patches
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.start < blk_end && p.end > blk_start)
                    .collect();

                if overlapping.is_empty() {

                    let mut raw_comp = vec![0u8; blk.compressed_size as usize];
                    r.read_exact(&mut raw_comp)
                        .map_err(|e| format!("复制原数据块失败: {e}"))?;
                    w.write_all(&raw_comp).map_err(|e| e.to_string())?;
                    new_blocks.push(blk.clone());
                } else if (blk.flags & 0x3F) == 1 && blk.uncompressed_size > 4 * 1024 * 1024 {

                    let mut header5 = [0u8; 5];
                    r.read_exact(&mut header5)
                        .map_err(|e| format!("读取 LZMA 块头失败: {e}"))?;
                    let (hdr13, lzma_stream) = build_lzma_alone_header(&header5, u64::MAX)?;
                    let limited =
                        Cursor::new(hdr13).chain((&mut r).take((blk.compressed_size - 5) as u64));
                    let mut decoder = XzDecoder::new_stream(limited, lzma_stream);

                    const CHUNK_SIZE: usize = 128 * 1024;
                    let mut remaining = blk.uncompressed_size as usize;
                    let mut local_off = 0u64;
                    let mut chunk = vec![0u8; CHUNK_SIZE];
                    while remaining > 0 {
                        let want = remaining.min(CHUNK_SIZE);
                        read_lzma_exact_or_eos(&mut decoder, &mut chunk[..want])
                            .map_err(|e| format!("流式解码 LZMA 数据失败: {e}"))?;
                        let c_start = blk_start + local_off;
                        let c_end = c_start + want as u64;
                        apply_overlapping_patches(
                            c_start,
                            c_end,
                            &mut chunk[..want],
                            &overlapping,
                            &mut patch_applied_bytes,
                        )?;
                        let (comp_chunk, comp_flag) = compress_unity_block(&chunk[..want], 2)?;
                        w.write_all(&comp_chunk).map_err(|e| e.to_string())?;
                        new_blocks.push(BlockInfo {
                            uncompressed_size: want as u32,
                            compressed_size: comp_chunk.len() as u32,
                            flags: comp_flag,
                        });
                        remaining -= want;
                        local_off += want as u64;
                    }

                    let mut drain = [0u8; 64];
                    let mut tail = decoder.into_inner();
                    while tail.read(&mut drain).map_err(|e| e.to_string())? > 0 {}
                } else {
                    let mut comp = vec![0u8; blk.compressed_size as usize];
                    r.read_exact(&mut comp)
                        .map_err(|e| format!("读取待补丁块失败: {e}"))?;
                    let mut raw = decompress_unity_block(
                        &comp,
                        blk.uncompressed_size as usize,
                        blk.flags as u32,
                    )?;
                    apply_overlapping_patches(
                        blk_start,
                        blk_end,
                        &mut raw,
                        &overlapping,
                        &mut patch_applied_bytes,
                    )?;
                    let out_kind = match blk.flags & 0x3F {
                        0 => 0,
                        1 => 1,
                        _ => 2,
                    };
                    let (recomp, out_flag) = compress_unity_block(&raw, out_kind)?;
                    w.write_all(&recomp).map_err(|e| e.to_string())?;
                    new_blocks.push(BlockInfo {
                        uncompressed_size: raw.len() as u32,
                        compressed_size: recomp.len() as u32,
                        flags: (blk.flags & !0x3F) | out_flag,
                    });
                }

                stream_pos = blk_end;
            }

            for (idx, p) in abs_patches.iter().enumerate() {
                if patch_applied_bytes[idx] != p.patch.before.len() {
                    return Err(format!(
                        "补丁 `{}` 未能完整命中 ({}/{})",
                        p.patch.description,
                        patch_applied_bytes[idx],
                        p.patch.before.len()
                    ));
                }
            }

            let mut meta_uncomp = Vec::with_capacity(64 + new_blocks.len() * 10 + self.nodes.len() * 48);
            meta_uncomp.extend_from_slice(&[0u8; 16]);
            meta_uncomp.extend_from_slice(&(new_blocks.len() as i32).to_be_bytes());
            for nb in &new_blocks {
                meta_uncomp.extend_from_slice(&nb.uncompressed_size.to_be_bytes());
                meta_uncomp.extend_from_slice(&nb.compressed_size.to_be_bytes());
                meta_uncomp.extend_from_slice(&nb.flags.to_be_bytes());
            }
            meta_uncomp.extend_from_slice(&(self.nodes.len() as i32).to_be_bytes());
            for node in &self.nodes {
                meta_uncomp.extend_from_slice(&node.offset.to_be_bytes());
                meta_uncomp.extend_from_slice(&node.size.to_be_bytes());
                meta_uncomp.extend_from_slice(&node.flags.to_be_bytes());
                write_cstring(&mut meta_uncomp, &node.name)?;
            }

            let meta_comp = lz4_flex::block::compress(&meta_uncomp);
            w.write_all(&meta_comp).map_err(|e| e.to_string())?;
            w.flush().map_err(|e| e.to_string())?;

            let mut out_file = w.into_inner().map_err(|e| e.error().to_string())?;
            let final_size = out_file.stream_position().map_err(|e| e.to_string())?;
            out_file
                .seek(SeekFrom::Start(header_fields_pos as u64))
                .map_err(|e| e.to_string())?;
            out_file
                .write_all(&final_size.to_be_bytes())
                .map_err(|e| e.to_string())?;
            out_file
                .write_all(&(meta_comp.len() as u32).to_be_bytes())
                .map_err(|e| e.to_string())?;
            out_file
                .write_all(&(meta_uncomp.len() as u32).to_be_bytes())
                .map_err(|e| e.to_string())?;
            out_file.sync_all().map_err(|e| e.to_string())?;
        }

        if output_path.exists() {
            std::fs::remove_file(output_path)
                .map_err(|e| format!("替换目标文件失败: {e}"))?;
        }
        std::fs::rename(&partial_path, output_path)
            .map_err(|e| format!("重命名导出文件失败: {e}"))?;
        Ok(())
    }
}

fn copy_slice_to_selected(
    blk_start: u64,
    raw: &[u8],
    selected: &[&DirectoryNode],
    buffers: &mut [Vec<u8>],
) {
    let blk_end = blk_start + raw.len() as u64;
    for (n, out_buf) in selected.iter().zip(buffers.iter_mut()) {
        let lo = blk_start.max(n.offset);
        let hi = blk_end.min(n.offset + n.size);
        if hi > lo {
            let s = (lo - blk_start) as usize;
            let e = (hi - blk_start) as usize;
            out_buf.extend_from_slice(&raw[s..e]);
        }
    }
}
