use crate::typetree::{
    read_typetree, read_typetree_root_filtered, write_typetree, BinReader, Endian, TtValue,
    TypeTreeNode,
};
use crate::unityfs::FixedBytePatch;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct SerializedType {
    pub class_id: i32,
    pub is_stripped_type: bool,
    pub script_type_index: i16,
    pub script_id: Option<[u8; 16]>,
    pub old_type_hash: Option<[u8; 16]>,
    pub node: Option<TypeTreeNode>,
    pub class_name: Option<String>,
    pub namespace: Option<String>,
    pub assembly_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ObjectInfo {
    pub path_id: i64,
    pub byte_start: usize,
    pub byte_size: usize,
    pub type_id: usize,
    pub class_id: i32,
}

#[derive(Debug, Clone)]
pub struct SerializedAssetFile {
    pub node_index: usize,
    pub name: String,
    pub format_version: u32,
    pub data_offset: usize,
    pub endian: Endian,
    pub unity_version: String,
    pub target_platform: i32,
    pub enable_type_tree: bool,
    pub types: Vec<SerializedType>,
    pub ref_types: Vec<SerializedType>,
    pub objects: HashMap<i64, ObjectInfo>,
    pub object_order: Vec<i64>,
    pub raw_bytes: Vec<u8>,
}

impl SerializedAssetFile {
    pub fn parse(node_index: usize, name: String, raw_bytes: Vec<u8>) -> Result<Self, String> {
        if raw_bytes.len() < 20 {
            return Err(format!("SerializedFile `{name}` 过短"));
        }
        let mut hr = BinReader::new(&raw_bytes, Endian::Big, 0);
        let mut metadata_size = hr.read_u32()? as usize;
        let mut file_size = hr.read_u32()? as u64;
        let format_version = hr.read_u32()?;
        let mut data_offset = hr.read_u32()? as usize;

        let endian = if format_version >= 9 {
            let big = hr.read_u8()? != 0;
            let _reserved = hr.read_slice(3)?;
            if format_version >= 22 {
                metadata_size = hr.read_u32()? as usize;
                file_size = hr.read_u64()?;
                data_offset = hr.read_u64()? as usize;
                let _unknown = hr.read_i64()?;
            }
            if big {
                Endian::Big
            } else {
                Endian::Little
            }
        } else {
            return Err(format!("不支持过旧的 SerializedFile 版本: {format_version}"));
        };

        if file_size as usize > raw_bytes.len() || data_offset > raw_bytes.len() {
            return Err(format!(
                "SerializedFile `{name}` 声明大小越界 (file_size={file_size}, actual={})",
                raw_bytes.len()
            ));
        }
        let _ = metadata_size;

        let mut r = BinReader::new(&raw_bytes[hr.pos..], endian, hr.pos & 3);
        let unity_version = if format_version >= 7 {
            r.read_cstring()?
        } else {
            String::new()
        };
        let target_platform = if format_version >= 8 {
            r.read_i32()?
        } else {
            0
        };
        let enable_type_tree = if format_version >= 13 {
            r.read_u8()? != 0
        } else {
            true
        };

        let type_count = r.read_i32()?;
        if !(0..=100_000).contains(&type_count) {
            return Err(format!("异常 SerializedType 数量: {type_count}"));
        }
        let mut types = Vec::with_capacity(type_count as usize);
        for _ in 0..type_count {
            types.push(parse_serialized_type(
                &mut r,
                format_version,
                enable_type_tree,
                false,
            )?);
        }

        let big_id_enabled = if (7..14).contains(&format_version) {
            r.read_i32()? != 0
        } else {
            false
        };

        let object_count = r.read_i32()?;
        if !(0..=1_000_000).contains(&object_count) {
            return Err(format!("异常 ObjectInfo 数量: {object_count}"));
        }
        let mut objects = HashMap::with_capacity(object_count as usize);
        let mut object_order = Vec::with_capacity(object_count as usize);
        for _ in 0..object_count {
            let path_id = if big_id_enabled {
                r.read_i64()?
            } else if format_version < 14 {
                r.read_i32()? as i64
            } else {
                r.align(4)?;
                r.read_i64()?
            };

            let rel_start = if format_version >= 22 {
                r.read_i64()? as usize
            } else {
                r.read_u32()? as usize
            };
            let byte_start = data_offset
                .checked_add(rel_start)
                .ok_or("ObjectInfo byte_start 溢出")?;
            let byte_size = r.read_u32()? as usize;
            if byte_start.saturating_add(byte_size) > raw_bytes.len() {
                return Err(format!(
                    "Object (path_id={path_id}) 数据范围越界 ({byte_start} + {byte_size} > {})",
                    raw_bytes.len()
                ));
            }

            let raw_type_id = r.read_i32()?;
            let (type_id, class_id) = if format_version < 16 {
                let cid = r.read_u16()? as i32;
                let tid = types
                    .iter()
                    .position(|t| t.class_id == raw_type_id)
                    .ok_or("未找到旧版 SerializedType")?;
                (tid, cid)
            } else {
                let tid = usize::try_from(raw_type_id).map_err(|_| "负数 type_id")?;
                let typ = types.get(tid).ok_or("ObjectInfo type_id 越界")?;
                (tid, typ.class_id)
            };

            if format_version < 11 {
                let _is_destroyed = r.read_u16()?;
            }
            if (11..17).contains(&format_version) {
                let _script_type_index = r.read_i16()?;
            }
            if format_version == 15 || format_version == 16 {
                let _stripped = r.read_u8()?;
            }

            object_order.push(path_id);
            objects.insert(
                path_id,
                ObjectInfo {
                    path_id,
                    byte_start,
                    byte_size,
                    type_id,
                    class_id,
                },
            );
        }

        if format_version >= 11 {
            let script_count = r.read_i32()?;
            if !(0..=100_000).contains(&script_count) {
                return Err("异常 ScriptTypes 数量".to_string());
            }
            for _ in 0..script_count {
                let _file_idx = r.read_i32()?;
                if format_version < 14 {
                    let _id = r.read_i32()?;
                } else {
                    r.align(4)?;
                    let _id = r.read_i64()?;
                }
            }
        }

        let ext_count = r.read_i32()?;
        if !(0..=100_000).contains(&ext_count) {
            return Err("异常 Externals 数量".to_string());
        }
        for _ in 0..ext_count {
            if format_version >= 6 {
                let _tmp = r.read_cstring()?;
            }
            if format_version >= 5 {
                let _guid = r.read_slice(16)?;
                let _typ = r.read_i32()?;
            }
            let _path = r.read_cstring()?;
        }

        let mut ref_types = Vec::new();
        if format_version >= 20 {
            let ref_count = r.read_i32()?;
            if !(0..=100_000).contains(&ref_count) {
                return Err("异常 RefTypes 数量".to_string());
            }
            for _ in 0..ref_count {
                ref_types.push(parse_serialized_type(
                    &mut r,
                    format_version,
                    enable_type_tree,
                    true,
                )?);
            }
        }

        Ok(Self {
            node_index,
            name,
            format_version,
            data_offset,
            endian,
            unity_version,
            target_platform,
            enable_type_tree,
            types,
            ref_types,
            objects,
            object_order,
            raw_bytes,
        })
    }

    #[inline]
    pub fn object_bytes(&self, info: &ObjectInfo) -> &[u8] {
        &self.raw_bytes[info.byte_start..info.byte_start + info.byte_size]
    }

    #[inline]
    pub fn type_tree_for(&self, info: &ObjectInfo) -> Option<&TypeTreeNode> {
        self.types.get(info.type_id)?.node.as_ref()
    }

    pub fn read_object_filtered(
        &self,
        info: &ObjectInfo,
        keep_fields: &[&str],
    ) -> Result<TtValue, String> {
        let node = self.type_tree_for(info).ok_or("缺少内嵌 TypeTree")?;
        let raw = self.object_bytes(info);
        let phase = info.byte_start & 3;
        read_typetree_root_filtered(node, raw, self.endian, phase, &self.ref_types, keep_fields)
    }

    pub fn read_object(&self, info: &ObjectInfo) -> Result<TtValue, String> {
        let node = self
            .type_tree_for(info)
            .ok_or_else(|| format!("对象 {} (class={}) 缺少内嵌 TypeTree", info.path_id, info.class_id))?;
        let raw = self.object_bytes(info);
        let phase = info.byte_start & 3;
        match read_typetree(node, raw, self.endian, phase, &self.ref_types, true) {
            Ok(v) => Ok(v),
            Err(first_err) => {

                if matches!(info.class_id, 91 | 74 | 115) && raw.len() > 8 {
                    let mut candidates = Vec::new();
                    for shift in 1..=4usize {
                        let mut repaired = Vec::with_capacity(raw.len());
                        repaired.extend_from_slice(&raw[shift..]);
                        repaired.resize(raw.len(), 0);
                        if let Ok(v) =
                            read_typetree(node, &repaired, self.endian, phase, &self.ref_types, false)
                        {
                            candidates.push(v);
                        }
                    }
                    if candidates.len() == 1 {
                        return Ok(candidates.pop().unwrap());
                    }
                }
                Err(first_err)
            }
        }
    }

    pub fn build_surgical_patches<F>(
        &self,
        path_id: i64,
        description_prefix: &str,
        mutator: F,
    ) -> Result<Vec<FixedBytePatch>, String>
    where
        F: FnOnce(&mut TtValue) -> Result<(), String>,
    {
        let info = self
            .objects
            .get(&path_id)
            .ok_or_else(|| format!("未找到目标对象 PathID={path_id}"))?;
        let node = self
            .type_tree_for(info)
            .ok_or_else(|| format!("目标对象 PathID={path_id} 缺少 TypeTree，拒绝盲改"))?;
        let orig = self.object_bytes(info);
        let phase = info.byte_start & 3;

        let mut tree = read_typetree(node, orig, self.endian, phase, &self.ref_types, true)
            .map_err(|e| format!("目标对象 PathID={path_id} 严格解析未通过，拒绝写回: {e}"))?;

        let roundtrip = write_typetree(&tree, node, self.endian, phase, &self.ref_types, orig.len())?;
        if roundtrip != orig {
            return Err(format!(
                "目标对象 PathID={path_id} 序列化自检不一致，安全门禁拦截写回"
            ));
        }

        mutator(&mut tree)?;
        let mutated = write_typetree(&tree, node, self.endian, phase, &self.ref_types, orig.len())?;
        if mutated.len() != orig.len() {
            return Err(format!(
                "目标对象 PathID={path_id} 修改后长度发生变化 ({} -> {})，不支持等长原位补丁",
                orig.len(),
                mutated.len()
            ));
        }

        let mut patches = Vec::new();
        let mut i = 0;
        while i < orig.len() {
            if orig[i] != mutated[i] {
                let start = i;
                while i < orig.len() && orig[i] != mutated[i] {
                    i += 1;
                }
                patches.push(FixedBytePatch {
                    node_index: self.node_index,
                    offset_in_node: info.byte_start + start,
                    before: orig[start..i].to_vec(),
                    after: mutated[start..i].to_vec(),
                    description: format!("{description_prefix} [PathID={path_id} +0x{start:X}]"),
                });
            } else {
                i += 1;
            }
        }
        Ok(patches)
    }
}

fn parse_serialized_type(
    r: &mut BinReader,
    format_version: u32,
    enable_type_tree: bool,
    is_ref_type: bool,
) -> Result<SerializedType, String> {
    let class_id = r.read_i32()?;
    let is_stripped_type = if format_version >= 16 {
        r.read_u8()? != 0
    } else {
        false
    };
    let script_type_index = if format_version >= 17 {
        r.read_i16()?
    } else {
        -1
    };

    let mut script_id = None;
    let mut old_type_hash = None;
    if format_version >= 13 {
        let has_script_id = (is_ref_type && script_type_index >= 0)
            || (format_version < 16 && class_id < 0)
            || (format_version >= 16 && class_id == 114);
        if has_script_id {
            let mut s = [0u8; 16];
            s.copy_from_slice(r.read_slice(16)?);
            script_id = Some(s);
        }
        let mut h = [0u8; 16];
        h.copy_from_slice(r.read_slice(16)?);
        old_type_hash = Some(h);
    }

    let mut node = None;
    let mut class_name = None;
    let mut namespace = None;
    let mut assembly_name = None;

    if enable_type_tree {
        node = Some(if format_version >= 12 || format_version == 10 {
            TypeTreeNode::parse_blob(r, format_version)?
        } else {
            TypeTreeNode::parse_legacy(r, format_version)?
        });

        if format_version >= 21 {
            if is_ref_type {
                class_name = Some(r.read_cstring()?);
                namespace = Some(r.read_cstring()?);
                assembly_name = Some(r.read_cstring()?);
            } else {
                let dep_count = r.read_i32()?;
                if !(0..=100_000).contains(&dep_count) {
                    return Err("非法 type_dependencies 长度".to_string());
                }
                r.read_slice(dep_count as usize * 4)?;
            }
        }
    }

    Ok(SerializedType {
        class_id,
        is_stripped_type,
        script_type_index,
        script_id,
        old_type_hash,
        node,
        class_name,
        namespace,
        assembly_name,
    })
}
