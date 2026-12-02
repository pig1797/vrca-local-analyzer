use crate::serialized_file::SerializedAssetFile;
use crate::typetree::TtValue;
use crate::unityfs::UnityFsBundle;
use crate::vrca_model::MenuAsset;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use std::collections::{HashMap, HashSet};
use std::path::Path;

const MAX_ICONS: usize = 256;
const MAX_TEX_DIM: usize = 4096;
const MAX_TEX_BYTES: usize = 32 * 1024 * 1024;
const THUMB_MAX_DIM: usize = 96;

struct PendingTex {
    path_id: i64,
    width: usize,
    height: usize,
    format: i32,
    inline_data: Vec<u8>,
    stream_req_idx: Option<usize>,
}

pub fn extract_menu_icon_data_urls(
    path: &Path,
    bundle: &UnityFsBundle,
    asset: &SerializedAssetFile,
    menus: &HashMap<i64, MenuAsset>,
) -> HashMap<String, String> {
    let mut icon_ids: Vec<i64> = Vec::new();
    let mut seen: HashSet<i64> = HashSet::new();
    for menu in menus.values() {
        for ctl in &menu.controls {
            if ctl.icon_id != 0 && seen.insert(ctl.icon_id) {
                icon_ids.push(ctl.icon_id);
                if icon_ids.len() >= MAX_ICONS {
                    break;
                }
            }
        }
        if icon_ids.len() >= MAX_ICONS {
            break;
        }
    }
    if icon_ids.is_empty() {
        return HashMap::new();
    }

    let mut pending: Vec<PendingTex> = Vec::new();
    let mut stream_reqs: Vec<(String, u64, usize)> = Vec::new();

    for pid in icon_ids {
        let Some(obj) = asset.objects.get(&pid) else {
            continue;
        };
        if obj.class_id != 28 {
            continue;
        }
        let Ok(tree) = asset.read_object(obj) else {
            continue;
        };
        let width = tree.get("m_Width").and_then(|v| v.as_i64()).unwrap_or(0) as usize;
        let height = tree.get("m_Height").and_then(|v| v.as_i64()).unwrap_or(0) as usize;
        let format = tree
            .get("m_TextureFormat")
            .and_then(|v| v.as_i64())
            .unwrap_or(0) as i32;
        if width == 0 || height == 0 || width > MAX_TEX_DIM || height > MAX_TEX_DIM {
            continue;
        }

        let inline_data = match tree.get("image data") {
            Some(TtValue::Bytes(b)) if !b.is_empty() => b.clone(),
            _ => Vec::new(),
        };

        let mut stream_req_idx = None;
        if inline_data.is_empty() {
            if let Some(sd) = tree.get("m_StreamData") {
                let s_off = sd.get("offset").and_then(|v| v.as_u64()).unwrap_or(0);
                let s_size = sd.get("size").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let s_path = sd.get("path").and_then(|v| v.as_str()).unwrap_or_default();
                if s_size > 0 && s_size <= MAX_TEX_BYTES && !s_path.is_empty() {
                    stream_req_idx = Some(stream_reqs.len());
                    stream_reqs.push((s_path, s_off, s_size));
                }
            }
        }

        if !inline_data.is_empty() || stream_req_idx.is_some() {
            pending.push(PendingTex {
                path_id: pid,
                width,
                height,
                format,
                inline_data,
                stream_req_idx,
            });
        }
    }

    let streamed_slices = if !stream_reqs.is_empty() {
        bundle
            .extract_node_ranges(path, &stream_reqs)
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let mut result = HashMap::new();
    for tex in pending {
        let raw: &[u8] = if !tex.inline_data.is_empty() {
            &tex.inline_data
        } else if let Some(ri) = tex.stream_req_idx {
            match streamed_slices.get(ri) {
                Some(v) if !v.is_empty() => v.as_slice(),
                _ => continue,
            }
        } else {
            continue;
        };

        if let Some(rgba_top_down) = decode_unity_texture_to_rgba(raw, tex.width, tex.height, tex.format) {
            let (tw, th, thumb) = downsample_rgba(&rgba_top_down, tex.width, tex.height, THUMB_MAX_DIM);
            if let Some(png_bytes) = encode_rgba_png(&thumb, tw, th) {
                let url = format!("data:image/png;base64,{}", B64.encode(&png_bytes));
                result.insert(tex.path_id.to_string(), url);
            }
        }
    }

    result
}

fn decode_unity_texture_to_rgba(raw: &[u8], w: usize, h: usize, fmt: i32) -> Option<Vec<u8>> {
    let pixel_count = w.checked_mul(h)?;

    let bgra_u32_to_topdown_rgba = |buf: &[u32]| -> Vec<u8> {
        let mut out = vec![0u8; pixel_count * 4];
        for y in 0..h {
            let src_row = (h - 1 - y) * w;
            let dst_row = y * w * 4;
            for x in 0..w {
                let [b, g, r, a] = buf[src_row + x].to_le_bytes();
                let o = dst_row + x * 4;
                out[o] = r;
                out[o + 1] = g;
                out[o + 2] = b;
                out[o + 3] = a;
            }
        }
        out
    };

    match fmt {

        1 | 63 => {
            if raw.len() < pixel_count {
                return None;
            }
            let mut out = vec![0u8; pixel_count * 4];
            for y in 0..h {
                let src_row = (h - 1 - y) * w;
                let dst_row = y * w * 4;
                for x in 0..w {
                    let v = raw[src_row + x];
                    let o = dst_row + x * 4;
                    if fmt == 1 {
                        out[o] = 255;
                        out[o + 1] = 255;
                        out[o + 2] = 255;
                        out[o + 3] = v;
                    } else {
                        out[o] = v;
                        out[o + 1] = v;
                        out[o + 2] = v;
                        out[o + 3] = 255;
                    }
                }
            }
            Some(out)
        }

        3 => {
            if raw.len() < pixel_count * 3 {
                return None;
            }
            let mut out = vec![0u8; pixel_count * 4];
            for y in 0..h {
                let src_row = (h - 1 - y) * w * 3;
                let dst_row = y * w * 4;
                for x in 0..w {
                    let si = src_row + x * 3;
                    let di = dst_row + x * 4;
                    out[di] = raw[si];
                    out[di + 1] = raw[si + 1];
                    out[di + 2] = raw[si + 2];
                    out[di + 3] = 255;
                }
            }
            Some(out)
        }

        4 => {
            if raw.len() < pixel_count * 4 {
                return None;
            }
            let mut out = vec![0u8; pixel_count * 4];
            for y in 0..h {
                let src_row = (h - 1 - y) * w * 4;
                let dst_row = y * w * 4;
                out[dst_row..dst_row + w * 4].copy_from_slice(&raw[src_row..src_row + w * 4]);
            }
            Some(out)
        }

        5 => {
            if raw.len() < pixel_count * 4 {
                return None;
            }
            let mut out = vec![0u8; pixel_count * 4];
            for y in 0..h {
                let src_row = (h - 1 - y) * w * 4;
                let dst_row = y * w * 4;
                for x in 0..w {
                    let si = src_row + x * 4;
                    let di = dst_row + x * 4;
                    out[di] = raw[si + 1];
                    out[di + 1] = raw[si + 2];
                    out[di + 2] = raw[si + 3];
                    out[di + 3] = raw[si];
                }
            }
            Some(out)
        }

        7 => {
            if raw.len() < pixel_count * 2 {
                return None;
            }
            let mut out = vec![0u8; pixel_count * 4];
            for y in 0..h {
                let src_row = (h - 1 - y) * w * 2;
                let dst_row = y * w * 4;
                for x in 0..w {
                    let si = src_row + x * 2;
                    let v = u16::from_le_bytes([raw[si], raw[si + 1]]);
                    let r = ((v >> 11) & 0x1F) as u8;
                    let g = ((v >> 5) & 0x3F) as u8;
                    let b = (v & 0x1F) as u8;
                    let di = dst_row + x * 4;
                    out[di] = (r << 3) | (r >> 2);
                    out[di + 1] = (g << 2) | (g >> 4);
                    out[di + 2] = (b << 3) | (b >> 2);
                    out[di + 3] = 255;
                }
            }
            Some(out)
        }

        14 => {
            if raw.len() < pixel_count * 4 {
                return None;
            }
            let mut out = vec![0u8; pixel_count * 4];
            for y in 0..h {
                let src_row = (h - 1 - y) * w * 4;
                let dst_row = y * w * 4;
                for x in 0..w {
                    let si = src_row + x * 4;
                    let di = dst_row + x * 4;
                    out[di] = raw[si + 2];
                    out[di + 1] = raw[si + 1];
                    out[di + 2] = raw[si];
                    out[di + 3] = raw[si + 3];
                }
            }
            Some(out)
        }

        2 | 13 => {
            if raw.len() < pixel_count * 2 {
                return None;
            }
            let mut out = vec![0u8; pixel_count * 4];
            for y in 0..h {
                let src_row = (h - 1 - y) * w * 2;
                let dst_row = y * w * 4;
                for x in 0..w {
                    let si = src_row + x * 2;
                    let v = u16::from_le_bytes([raw[si], raw[si + 1]]);
                    let di = dst_row + x * 4;
                    if fmt == 13 {
                        let r = ((v >> 12) & 0xF) as u8;
                        let g = ((v >> 8) & 0xF) as u8;
                        let b = ((v >> 4) & 0xF) as u8;
                        let a = (v & 0xF) as u8;
                        out[di] = r * 17;
                        out[di + 1] = g * 17;
                        out[di + 2] = b * 17;
                        out[di + 3] = a * 17;
                    } else {
                        let a = ((v >> 12) & 0xF) as u8;
                        let r = ((v >> 8) & 0xF) as u8;
                        let g = ((v >> 4) & 0xF) as u8;
                        let b = (v & 0xF) as u8;
                        out[di] = r * 17;
                        out[di + 1] = g * 17;
                        out[di + 2] = b * 17;
                        out[di + 3] = a * 17;
                    }
                }
            }
            Some(out)
        }

        10 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_bc1(raw, w, h, &mut buf).ok()?;
            Some(bgra_u32_to_topdown_rgba(&buf))
        }

        12 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_bc3(raw, w, h, &mut buf).ok()?;
            Some(bgra_u32_to_topdown_rgba(&buf))
        }

        25 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_bc7(raw, w, h, &mut buf).ok()?;
            Some(bgra_u32_to_topdown_rgba(&buf))
        }

        26 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_bc4(raw, w, h, &mut buf).ok()?;
            Some(bgra_u32_to_topdown_rgba(&buf))
        }

        27 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_bc5(raw, w, h, &mut buf).ok()?;
            Some(bgra_u32_to_topdown_rgba(&buf))
        }

        28 | 29 | 64 | 65 => {
            let mut buf = vec![0u32; pixel_count];
            if texture2ddecoder::decode_unity_crunch(raw, w, h, &mut buf).is_err() {
                texture2ddecoder::decode_crunch(raw, w, h, &mut buf).ok()?;
            }
            Some(bgra_u32_to_topdown_rgba(&buf))
        }

        34 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_etc1(raw, w, h, &mut buf).ok()?;
            Some(bgra_u32_to_topdown_rgba(&buf))
        }
        45 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_etc2_rgb(raw, w, h, &mut buf).ok()?;
            Some(bgra_u32_to_topdown_rgba(&buf))
        }
        46 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_etc2_rgba1(raw, w, h, &mut buf).ok()?;
            Some(bgra_u32_to_topdown_rgba(&buf))
        }
        47 => {
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_etc2_rgba8(raw, w, h, &mut buf).ok()?;
            Some(bgra_u32_to_topdown_rgba(&buf))
        }

        48..=54 => {
            let block = match fmt {
                48 => 4,
                49 => 5,
                50 => 6,
                51 => 8,
                52 => 10,
                _ => 12,
            };
            let mut buf = vec![0u32; pixel_count];
            texture2ddecoder::decode_astc(raw, w, h, block, block, &mut buf).ok()?;
            Some(bgra_u32_to_topdown_rgba(&buf))
        }
        _ => None,
    }
}

fn downsample_rgba(src: &[u8], w: usize, h: usize, max_dim: usize) -> (usize, usize, Vec<u8>) {
    if w <= max_dim && h <= max_dim {
        return (w, h, src.to_vec());
    }
    let scale = (max_dim as f64) / (w.max(h) as f64);
    let tw = ((w as f64 * scale).round() as usize).max(1);
    let th = ((h as f64 * scale).round() as usize).max(1);
    let mut dst = vec![0u8; tw * th * 4];

    for ty in 0..th {
        let y0 = (ty * h) / th;
        let y1 = (((ty + 1) * h) / th).max(y0 + 1).min(h);
        for tx in 0..tw {
            let x0 = (tx * w) / tw;
            let x1 = (((tx + 1) * w) / tw).max(x0 + 1).min(w);
            let mut sr = 0u64;
            let mut sg = 0u64;
            let mut sb = 0u64;
            let mut sa = 0u64;
            let mut cnt = 0u64;
            for sy in y0..y1 {
                let row = sy * w * 4;
                for sx in x0..x1 {
                    let i = row + sx * 4;
                    let a = src[i + 3] as u64;
                    sr += src[i] as u64 * a;
                    sg += src[i + 1] as u64 * a;
                    sb += src[i + 2] as u64 * a;
                    sa += a;
                    cnt += 1;
                }
            }
            let di = (ty * tw + tx) * 4;
            if sa > 0 {
                dst[di] = (sr / sa).min(255) as u8;
                dst[di + 1] = (sg / sa).min(255) as u8;
                dst[di + 2] = (sb / sa).min(255) as u8;
                dst[di + 3] = (sa / cnt).min(255) as u8;
            }
        }
    }
    (tw, th, dst)
}

fn encode_rgba_png(rgba: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(w * h);
    {
        let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut writer = enc.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    Some(out)
}
