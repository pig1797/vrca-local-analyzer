use crate::serialized_file::SerializedAssetFile;
use crate::solver_unlock::{UnlockActionSummary, UnlockReceipt};
use crate::typetree::TtValue;
use crate::unityfs::{FixedBytePatch, UnityFsBundle};
use crate::vrca_model::AvatarBundleModel;
use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, c_int, c_uint, c_ulonglong, c_void, CString};
use std::path::Path;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct AjisaiTexPair {
    pub enc_tex_pid: i64,
    pub fallback_tex_pid: i64,
    pub nonce0: u32,
    pub nonce1: u32,
    pub token: u32,
}

#[derive(Debug, Clone)]
pub struct LockedSmrTarget {
    pub smr_pid: i64,
    pub mesh_pid: i64,
    pub unlock_bs_idx: usize,
    pub unlock_bs_name: String,
}

#[derive(Debug, Clone)]
pub struct AjisaiProfile {
    pub ar_material_pids: Vec<i64>,
    pub tex_pairs: Vec<AjisaiTexPair>,
    pub locked_smrs: Vec<LockedSmrTarget>,
    pub tk_fx_layers: Vec<(i64, usize)>,
    pub mesh_unlock_layers: Vec<(i64, usize, usize)>,
}

impl AjisaiProfile {
    pub fn is_detected(&self) -> bool {
        !self.ar_material_pids.is_empty() || !self.locked_smrs.is_empty()
    }

    pub fn has_encrypted_textures(&self) -> bool {
        !self.ar_material_pids.is_empty() && !self.tex_pairs.is_empty()
    }
}

pub struct TkRecoveryResult {
    pub tk: u32,
    pub elapsed_ms: u128,
    pub matched_pixels: usize,
    pub total_pixels: usize,
    pub device_name: String,
}

fn join16(fs: &HashMap<String, f32>, lo: &str, hi: &str) -> Option<u32> {
    let a = *fs.get(lo)?;
    let b = *fs.get(hi)?;
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    if a < 0.0 || a > 65535.0 || b < 0.0 || b > 65535.0 {
        return None;
    }
    if (a - a.trunc()).abs() > 1e-4 || (b - b.trunc()).abs() > 1e-4 {
        return None;
    }
    Some((a as u32) | ((b as u32) << 16))
}

fn parse_material_props(tree: &TtValue) -> (HashMap<String, f32>, HashMap<String, i64>) {
    let mut floats = HashMap::new();
    let mut texs = HashMap::new();
    let Some(saved) = tree.get("m_SavedProperties") else {
        return (floats, texs);
    };
    if let Some(arr) = saved.get("m_Floats").and_then(|v| v.as_array()) {
        for pair in arr {
            if let TtValue::Pair(b) = pair.unwrap_data() {
                if let (Some(k), Some(v)) = (b.0.as_str(), b.1.as_f64()) {
                    floats.insert(k, v as f32);
                }
            }
        }
    }
    if let Some(arr) = saved.get("m_TexEnvs").and_then(|v| v.as_array()) {
        for pair in arr {
            if let TtValue::Pair(b) = pair.unwrap_data() {
                if let Some(k) = b.0.as_str() {
                    if let Some(pid) = b.1.get("m_Texture").and_then(|t| t.local_pptr()) {
                        if pid != 0 {
                            texs.insert(k, pid);
                        }
                    }
                }
            }
        }
    }
    (floats, texs)
}

pub fn detect_ajisai_profile(
    asset: &SerializedAssetFile,
    model: &AvatarBundleModel,
) -> AjisaiProfile {
    let mut ar_material_pids = Vec::new();
    let mut tex_pairs = Vec::new();
    let mut seen_tex_pairs: HashSet<(i64, i64)> = HashSet::new();

    for obj in asset.objects.values() {
        if obj.class_id != 21 {
            continue;
        }
        let Ok(tree) = asset.read_object_filtered(obj, &["m_Name", "m_SavedProperties"]) else {
            continue;
        };
        let (fs, texs) = parse_material_props(&tree);
        if fs.get("_AR_CryptoFormat").copied().unwrap_or(0.0) != 2.0 {
            continue;
        }
        if fs.contains_key("_AR_TK0")
            && fs.contains_key("_AR_TK1")
            && fs.contains_key("_AR_TK2")
            && fs.contains_key("_AR_TK3")
        {
            ar_material_pids.push(obj.path_id);
        }
        let Some(nonce0) = join16(&fs, "_AR_TexNonce0", "_AR_TexNonce1") else {
            continue;
        };
        let Some(nonce1) = join16(&fs, "_AR_TexNonce2", "_AR_TexNonce3") else {
            continue;
        };
        for (prop, &enc_pid) in &texs {
            let Some(base) = prop.strip_prefix("_AR_Enc") else {
                continue;
            };
            let Some(&fb_pid) = texs.get(base) else {
                continue;
            };
            let lo_key = format!("_AR{base}SeedLo");
            let hi_key = format!("_AR{base}SeedHi");
            let Some(token) = join16(&fs, &lo_key, &hi_key) else {
                continue;
            };
            if token == 0 {
                continue;
            }
            if seen_tex_pairs.insert((enc_pid, fb_pid)) {
                tex_pairs.push(AjisaiTexPair {
                    enc_tex_pid: enc_pid,
                    fallback_tex_pid: fb_pid,
                    nonce0,
                    nonce1,
                    token,
                });
            }
        }
    }
    ar_material_pids.sort_unstable();

    let mut locked_mesh_map: HashMap<i64, (usize, String)> = HashMap::new();
    let mut bs_name_counts: HashMap<String, usize> = HashMap::new();
    let mut mesh_candidates: Vec<(i64, bool, usize, String)> = Vec::new();

    for obj in asset.objects.values() {
        if obj.class_id != 43 {
            continue;
        }
        let Ok(tree) =
            asset.read_object_filtered(obj, &["m_Name", "m_Shapes", "m_VertexData"])
        else {
            continue;
        };
        let mname = tree.get("m_Name").and_then(|v| v.as_str()).unwrap_or_default();
        let is_named_locked = mname.contains("(Locked)");
        let vcount = tree
            .get("m_VertexData")
            .and_then(|vd| vd.get("m_VertexCount"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize;
        if vcount == 0 {
            continue;
        }
        let Some(shapes) = tree.get("m_Shapes") else {
            continue;
        };
        let Some(channels) = shapes.get("channels").and_then(|v| v.as_array()) else {
            continue;
        };
        let Some(frames) = shapes.get("shapes").and_then(|v| v.as_array()) else {
            continue;
        };
        for (ci, ch) in channels.iter().enumerate() {
            let fi = ch
                .get("frameIndex")
                .and_then(|v| v.as_u64())
                .unwrap_or(usize::MAX as u64) as usize;
            if fi >= frames.len() {
                continue;
            }
            let vc = frames[fi]
                .get("vertexCount")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize;
            if vc == vcount {
                let bname = ch.get("name").and_then(|v| v.as_str()).unwrap_or_default();
                if !bname.is_empty() {
                    *bs_name_counts.entry(bname.clone()).or_insert(0) += 1;
                    mesh_candidates.push((obj.path_id, is_named_locked, ci, bname));
                    break;
                }
            }
        }
    }

    for (mpid, is_named_locked, ci, bname) in mesh_candidates {
        let shared = bs_name_counts.get(&bname).copied().unwrap_or(0) >= 3;
        if is_named_locked || (shared && !ar_material_pids.is_empty()) {
            locked_mesh_map.insert(mpid, (ci, bname));
        }
    }

    let mut locked_smrs = Vec::new();
    let mut unlock_bs_crcs: HashSet<u32> = HashSet::new();
    if !locked_mesh_map.is_empty() {
        for obj in asset.objects.values() {
            if obj.class_id != 137 {
                continue;
            }
            let Ok(tree) = asset.read_object(obj) else {
                continue;
            };
            let Some(mpid) = tree.get("m_Mesh").and_then(|v| v.local_pptr()) else {
                continue;
            };
            let Some((u_idx, u_name)) = locked_mesh_map.get(&mpid) else {
                continue;
            };
            let wlen = tree
                .get("m_BlendShapeWeights")
                .map(|v| match v.unwrap_data() {
                    TtValue::F32List(l) => l.len(),
                    TtValue::Array(a) => a.len(),
                    _ => 0,
                })
                .unwrap_or(0);
            if *u_idx < wlen {
                unlock_bs_crcs.insert(crc32fast::hash(u_name.as_bytes()));
                locked_smrs.push(LockedSmrTarget {
                    smr_pid: obj.path_id,
                    mesh_pid: mpid,
                    unlock_bs_idx: *u_idx,
                    unlock_bs_name: u_name.clone(),
                });
            }
        }
    }
    locked_smrs.sort_by_key(|x| x.smr_pid);

    let mut tk_fx_layers = Vec::new();
    let mut mesh_unlock_layers = Vec::new();
    let tk_attr_hashes: HashSet<u32> = ["_AR_TK0", "_AR_TK1", "_AR_TK2", "_AR_TK3"]
        .iter()
        .flat_map(|s| {
            let full = format!("material.{s}");
            [
                crc32fast::hash(full.as_bytes()),
                0x8000_0000 | (crc32fast::hash(s.as_bytes()) & 0x0FFF_FFFF),
            ]
        })
        .collect();

    if !ar_material_pids.is_empty() || !locked_smrs.is_empty() {
        for ctrl in &model.controllers {
            if !ctrl.is_active_playable {
                continue;
            }
            let Some(c_obj) = asset.objects.get(&ctrl.path_id) else {
                continue;
            };
            let Ok(c_tree) = asset.read_object(c_obj) else {
                continue;
            };
            let clip_pids: Vec<i64> = c_tree
                .get("m_AnimationClips")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().map(|p| p.local_pptr().unwrap_or(0)).collect())
                .unwrap_or_default();
            let Some(inner) = c_tree.get("m_Controller") else {
                continue;
            };
            let Some(layers) = inner.get("m_LayerArray").and_then(|v| v.as_array()) else {
                continue;
            };
            let Some(sms) = inner.get("m_StateMachineArray").and_then(|v| v.as_array()) else {
                continue;
            };

            let mut clip_cache: HashMap<i64, (bool, bool, bool, bool)> = HashMap::new();
            let mut inspect_clip = |cid: i64| -> (bool, bool, bool, bool) {
                if let Some(&v) = clip_cache.get(&cid) {
                    return v;
                }
                let mut has_tk22 = false;
                let mut has_unlock_bs = false;
                let mut has_high = false;
                let mut has_low = false;
                if let Some(obj) = asset.objects.get(&cid) {
                    if let Ok(ct) = asset.read_object(obj) {
                        if let Some(gbs) = ct
                            .get("m_ClipBindingConstant")
                            .and_then(|cb| cb.get("genericBindings"))
                            .and_then(|v| v.as_array())
                        {
                            for rb in gbs {
                                let gb = rb.unwrap_data();
                                let ctype = gb.get("customType").and_then(|v| v.as_u64()).unwrap_or(0);
                                let attr = gb.get("attribute").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                                if ctype == 22 && tk_attr_hashes.contains(&attr) {
                                    has_tk22 = true;
                                } else if ctype == 20 && unlock_bs_crcs.contains(&attr) {
                                    has_unlock_bs = true;
                                }
                            }
                        }
                        if has_unlock_bs {
                            let clip_node = ct.get("m_MuscleClip").and_then(|mc| mc.get("m_Clip")).map(|c| {
                                let u = c.unwrap_data();
                                if u.get("m_ConstantClip").is_some() {
                                    u
                                } else {
                                    u.get("data").unwrap_or(u)
                                }
                            });
                            let cvals: Vec<f32> = clip_node
                                .and_then(|d| d.get("m_ConstantClip"))
                                .and_then(|cc| cc.as_f32_vec())
                                .unwrap_or_default();
                            if cvals.iter().any(|&v| v >= 99.0) {
                                has_high = true;
                            } else if !cvals.is_empty() && cvals.iter().all(|&v| v <= 1.0) {
                                has_low = true;
                            } else {
                                let s_words = clip_node
                                    .and_then(|d| d.get("m_StreamedClip"))
                                    .and_then(|s| s.get("data"))
                                    .and_then(|a| a.as_u32_vec())
                                    .unwrap_or_default();
                                if s_words.iter().any(|&w| {
                                    let f = f32::from_bits(w);
                                    f.is_finite() && (f - 100.0).abs() < 1.0
                                }) {
                                    has_high = true;
                                } else {
                                    has_low = true;
                                }
                            }
                        }
                    }
                }
                let res = (has_tk22, has_unlock_bs, has_high, has_low);
                clip_cache.insert(cid, res);
                res
            };

            for (li, l_val) in layers.iter().enumerate() {
                let l = l_val.unwrap_data();
                let smi = l
                    .get("m_StateMachineIndex")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(usize::MAX as u64) as usize;
                if smi >= sms.len() {
                    continue;
                }
                let sm = sms[smi].unwrap_data();
                let Some(states) = sm.get("m_StateConstantArray").and_then(|v| v.as_array()) else {
                    continue;
                };

                if states.len() == 1 && !ar_material_pids.is_empty() {
                    let st = states[0].unwrap_data();
                    let mut tk_clips = 0usize;
                    if let Some(bts) = st.get("m_BlendTreeConstantArray").and_then(|v| v.as_array()) {
                        for bt_v in bts {
                            let bt = bt_v.unwrap_data();
                            if let Some(nodes) = bt.get("m_NodeArray").and_then(|v| v.as_array()) {
                                for n_v in nodes {
                                    let n = n_v.unwrap_data();
                                    if let Some(ci) = n.get("m_ClipID").and_then(|v| v.as_i64()) {
                                        if ci >= 0 && (ci as usize) < clip_pids.len() {
                                            if inspect_clip(clip_pids[ci as usize]).0 {
                                                tk_clips += 1;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if tk_clips >= 4 {
                        tk_fx_layers.push((ctrl.path_id, li));
                    }
                } else if states.len() >= 2 && !unlock_bs_crcs.is_empty() {
                    let mut locked_st = None;
                    let mut unlocked_st = None;
                    for (si, st_v) in states.iter().enumerate() {
                        let st = st_v.unwrap_data();
                        if let Some(bts) = st.get("m_BlendTreeConstantArray").and_then(|v| v.as_array()) {
                            for bt_v in bts {
                                let bt = bt_v.unwrap_data();
                                if let Some(nodes) = bt.get("m_NodeArray").and_then(|v| v.as_array()) {
                                    for n_v in nodes {
                                        let n = n_v.unwrap_data();
                                        if let Some(ci) = n.get("m_ClipID").and_then(|v| v.as_i64()) {
                                            if ci >= 0 && (ci as usize) < clip_pids.len() {
                                                let (_, hbs, hi, lo) = inspect_clip(clip_pids[ci as usize]);
                                                if hbs {
                                                    if hi {
                                                        unlocked_st = Some(si);
                                                    } else if lo {
                                                        locked_st = Some(si);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if let (Some(_), Some(u_si)) = (locked_st, unlocked_st) {
                        mesh_unlock_layers.push((ctrl.path_id, smi, u_si));
                    }
                }
            }
        }
    }

    AjisaiProfile {
        ar_material_pids,
        tex_pairs,
        locked_smrs,
        tk_fx_layers,
        mesh_unlock_layers,
    }
}

#[inline(always)]
fn rotl32(x: u32, r: u32) -> u32 {
    x.rotate_left(r)
}

#[inline(always)]
fn hs_rnd(a: &mut u32, b: &mut u32, c: &mut u32, d: &mut u32) {
    *a = a.wrapping_add(*b);
    *b = rotl32(*b, 5) ^ *a;
    *a = rotl32(*a, 16);
    *c = c.wrapping_add(*d);
    *d = rotl32(*d, 8) ^ *c;
    *a = a.wrapping_add(*d);
    *d = rotl32(*d, 7) ^ *a;
    *c = c.wrapping_add(*b);
    *b = rotl32(*b, 13) ^ *c;
    *c = rotl32(*c, 16);
}

#[inline(always)]
fn hs_absorb(a: &mut u32, b: &mut u32, c: &mut u32, d: &mut u32, w: u32) {
    *d ^= w;
    hs_rnd(a, b, c, d);
    hs_rnd(a, b, c, d);
    *a ^= w;
}

fn hs_prefix(k: u32, n0: u32, n1: u32, token: u32) -> (u32, u32, u32, u32) {
    let mut a = k;
    let mut b = 0x3154_5241u32;
    let mut c = 0x6c79_6765u32 ^ k;
    let mut d = 0x4531_3623u32;
    hs_absorb(&mut a, &mut b, &mut c, &mut d, n0);
    hs_absorb(&mut a, &mut b, &mut c, &mut d, n1);
    hs_absorb(&mut a, &mut b, &mut c, &mut d, token);
    (a, b, c, d)
}

fn hs_word(p: (u32, u32, u32, u32), ix: u32) -> u32 {
    let (mut a, mut b, mut c, mut d) = p;
    hs_absorb(&mut a, &mut b, &mut c, &mut d, ix);
    hs_absorb(&mut a, &mut b, &mut c, &mut d, 0x1000_0000u32);
    c ^= 255u32;
    for _ in 0..4 {
        hs_rnd(&mut a, &mut b, &mut c, &mut d);
    }
    b ^ d
}

fn sample4_indices(w: usize, h: usize, sw: usize, sh: usize, x: usize, y: usize) -> [usize; 4] {
    let sx = (x as f64 + 0.5) * (w as f64) / (sw as f64) - 0.5;
    let sy = (y as f64 + 0.5) * (h as f64) / (sh as f64) - 0.5;
    let x0 = (sx.floor() as isize).clamp(0, (w - 1) as isize) as usize;
    let y0 = (sy.floor() as isize).clamp(0, (h - 1) as isize) as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    [y0 * w + x0, y0 * w + x1, y1 * w + x0, y1 * w + x1]
}

struct TexRaw {
    width: usize,
    height: usize,
    format: i32,
    color_space: i32,
    bytes: Vec<u8>,
}

fn load_texture_bytes(
    path: &Path,
    bundle: &UnityFsBundle,
    asset: &SerializedAssetFile,
    pids: &[i64],
) -> HashMap<i64, TexRaw> {
    struct Pending {
        pid: i64,
        w: usize,
        h: usize,
        fmt: i32,
        cs: i32,
        inline: Vec<u8>,
        req_idx: Option<usize>,
    }
    let mut pending = Vec::new();
    let mut reqs: Vec<(String, u64, usize)> = Vec::new();
    let mut seen = HashSet::new();

    for &pid in pids {
        if !seen.insert(pid) {
            continue;
        }
        let Some(obj) = asset.objects.get(&pid) else {
            continue;
        };
        if obj.class_id != 28 {
            continue;
        }
        let Ok(tree) = asset.read_object(obj) else {
            continue;
        };
        let w = tree.get("m_Width").and_then(|v| v.as_i64()).unwrap_or(0) as usize;
        let h = tree.get("m_Height").and_then(|v| v.as_i64()).unwrap_or(0) as usize;
        let fmt = tree.get("m_TextureFormat").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let cs = tree.get("m_ColorSpace").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
        if w == 0 || h == 0 || fmt != 4 {
            continue;
        }
        let need = w * h * 4;
        let inline = match tree.get("image data") {
            Some(TtValue::Bytes(b)) if b.len() >= need => b[..need].to_vec(),
            _ => Vec::new(),
        };
        let mut req_idx = None;
        if inline.is_empty() {
            if let Some(sd) = tree.get("m_StreamData") {
                let s_off = sd.get("offset").and_then(|v| v.as_u64()).unwrap_or(0);
                let s_size = sd.get("size").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let s_path = sd.get("path").and_then(|v| v.as_str()).unwrap_or_default();
                if s_size >= need && !s_path.is_empty() {
                    req_idx = Some(reqs.len());
                    reqs.push((s_path, s_off, need));
                }
            }
        }
        if !inline.is_empty() || req_idx.is_some() {
            pending.push(Pending {
                pid,
                w,
                h,
                fmt,
                cs,
                inline,
                req_idx,
            });
        }
    }

    let streamed = if !reqs.is_empty() {
        bundle.extract_node_ranges(path, &reqs).unwrap_or_default()
    } else {
        Vec::new()
    };

    let mut out = HashMap::new();
    for p in pending {
        let bytes = if !p.inline.is_empty() {
            p.inline
        } else if let Some(ri) = p.req_idx {
            match streamed.get(ri) {
                Some(b) if b.len() >= p.w * p.h * 4 => b[..p.w * p.h * 4].to_vec(),
                _ => continue,
            }
        } else {
            continue;
        };
        out.insert(
            p.pid,
            TexRaw {
                width: p.w,
                height: p.h,
                format: p.fmt,
                color_space: p.cs,
                bytes,
            },
        );
    }
    out
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(lpLibFileName: *const c_char) -> *mut c_void;
    fn GetProcAddress(hModule: *mut c_void, lpProcName: *const c_char) -> *mut c_void;
    fn FreeLibrary(hLibModule: *mut c_void) -> c_int;
}

const OPENCL_SCAN_KERNEL: &str = r#"
inline uint rotl32(uint x, uint r) { return (x << r) | (x >> (32u - r)); }
#define RND(a, b, c, d) do { \
    a += b; b = rotl32(b, 5u) ^ a; a = rotl32(a, 16u); \
    c += d; d = rotl32(d, 8u) ^ c; \
    a += d; d = rotl32(d, 7u) ^ a; \
    c += b; b = rotl32(b, 13u) ^ c; c = rotl32(c, 16u); \
} while (0)
#define ABSORB(a, b, c, d, w) do { \
    d ^= (w); RND(a, b, c, d); RND(a, b, c, d); a ^= (w); \
} while (0)
inline uint eval_word(uint pa, uint pb, uint pc, uint pd, uint ix) {
    uint a = pa, b = pb, c = pc, d = pd;
    ABSORB(a, b, c, d, ix);
    ABSORB(a, b, c, d, 0x10000000u);
    c ^= 255u;
    RND(a, b, c, d); RND(a, b, c, d); RND(a, b, c, d); RND(a, b, c, d);
    return b ^ d;
}
__kernel void scan_tk(
    const uint base_k, const uint n0, const uint n1, const uint token,
    const uint ix0, const uint obs0,
    const uint ix1, const uint obs1,
    const uint ix2, const uint obs2,
    __global uint* hits, __global volatile uint* hit_count, const uint max_hits
) {
    uint k = base_k + (uint)get_global_id(0);
    uint a = k, b = 0x31545241u, c = 0x6c796765u ^ k, d = 0x45313623u;
    ABSORB(a, b, c, d, n0);
    ABSORB(a, b, c, d, n1);
    ABSORB(a, b, c, d, token);
    if ((eval_word(a, b, c, d, ix0) & 0x00FFFFFFu) != obs0) return;
    if ((eval_word(a, b, c, d, ix1) & 0x00FFFFFFu) != obs1) return;
    if ((eval_word(a, b, c, d, ix2) & 0x00FFFFFFu) != obs2) return;
    uint slot = atomic_inc(hit_count);
    if (slot < max_hits) hits[slot] = k;
}
"#;

type ClGetPlatformIDs =
    unsafe extern "system" fn(c_uint, *mut *mut c_void, *mut c_uint) -> c_int;
type ClGetDeviceIDs =
    unsafe extern "system" fn(*mut c_void, c_ulonglong, c_uint, *mut *mut c_void, *mut c_uint) -> c_int;
type ClGetDeviceInfo =
    unsafe extern "system" fn(*mut c_void, c_uint, usize, *mut c_void, *mut usize) -> c_int;
type ClCreateContext = unsafe extern "system" fn(
    *const c_void,
    c_uint,
    *const *mut c_void,
    *const c_void,
    *mut c_void,
    *mut c_int,
) -> *mut c_void;
type ClCreateCommandQueue =
    unsafe extern "system" fn(*mut c_void, *mut c_void, c_ulonglong, *mut c_int) -> *mut c_void;
type ClCreateProgramWithSource = unsafe extern "system" fn(
    *mut c_void,
    c_uint,
    *const *const c_char,
    *const usize,
    *mut c_int,
) -> *mut c_void;
type ClBuildProgram = unsafe extern "system" fn(
    *mut c_void,
    c_uint,
    *const *mut c_void,
    *const c_char,
    *const c_void,
    *mut c_void,
) -> c_int;
type ClCreateKernel =
    unsafe extern "system" fn(*mut c_void, *const c_char, *mut c_int) -> *mut c_void;
type ClCreateBuffer = unsafe extern "system" fn(
    *mut c_void,
    c_ulonglong,
    usize,
    *mut c_void,
    *mut c_int,
) -> *mut c_void;
type ClSetKernelArg =
    unsafe extern "system" fn(*mut c_void, c_uint, usize, *const c_void) -> c_int;
type ClEnqueueWriteBuffer = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    c_uint,
    usize,
    usize,
    *const c_void,
    c_uint,
    *const *mut c_void,
    *mut *mut c_void,
) -> c_int;
type ClEnqueueReadBuffer = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    c_uint,
    usize,
    usize,
    *mut c_void,
    c_uint,
    *const *mut c_void,
    *mut *mut c_void,
) -> c_int;
type ClEnqueueNDRangeKernel = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    c_uint,
    *const usize,
    *const usize,
    *const usize,
    c_uint,
    *const *mut c_void,
    *mut *mut c_void,
) -> c_int;
type ClFinish = unsafe extern "system" fn(*mut c_void) -> c_int;
type ClReleaseObj = unsafe extern "system" fn(*mut c_void) -> c_int;

unsafe fn load_sym<T>(h: *mut c_void, name: &[u8]) -> Result<T, String> {
    let p = GetProcAddress(h, name.as_ptr() as *const c_char);
    if p.is_null() {
        return Err(format!(
            "OpenCL 符号缺失: {}",
            String::from_utf8_lossy(name)
        ));
    }
    Ok(std::mem::transmute_copy(&p))
}

fn gpu_scan_full_u32(
    n0: u32,
    n1: u32,
    token: u32,
    triples: [(u32, u32); 3],
) -> Result<(Vec<u32>, String), String> {
    unsafe {
        let lib_name = CString::new("OpenCL.dll").unwrap();
        let h = LoadLibraryA(lib_name.as_ptr());
        if h.is_null() {
            return Err("未检测到 OpenCL.dll，请安装显卡驱动以启用 GPU 离线恢复".to_string());
        }

        let res = (|| -> Result<(Vec<u32>, String), String> {
            let cl_get_platforms: ClGetPlatformIDs = load_sym(h, b"clGetPlatformIDs\0")?;
            let cl_get_devices: ClGetDeviceIDs = load_sym(h, b"clGetDeviceIDs\0")?;
            let cl_get_dev_info: ClGetDeviceInfo = load_sym(h, b"clGetDeviceInfo\0")?;
            let cl_create_ctx: ClCreateContext = load_sym(h, b"clCreateContext\0")?;
            let cl_create_queue: ClCreateCommandQueue = load_sym(h, b"clCreateCommandQueue\0")?;
            let cl_create_prog: ClCreateProgramWithSource =
                load_sym(h, b"clCreateProgramWithSource\0")?;
            let cl_build_prog: ClBuildProgram = load_sym(h, b"clBuildProgram\0")?;
            let cl_create_kern: ClCreateKernel = load_sym(h, b"clCreateKernel\0")?;
            let cl_create_buf: ClCreateBuffer = load_sym(h, b"clCreateBuffer\0")?;
            let cl_set_arg: ClSetKernelArg = load_sym(h, b"clSetKernelArg\0")?;
            let cl_write_buf: ClEnqueueWriteBuffer = load_sym(h, b"clEnqueueWriteBuffer\0")?;
            let cl_read_buf: ClEnqueueReadBuffer = load_sym(h, b"clEnqueueReadBuffer\0")?;
            let cl_ndrange: ClEnqueueNDRangeKernel = load_sym(h, b"clEnqueueNDRangeKernel\0")?;
            let cl_finish: ClFinish = load_sym(h, b"clFinish\0")?;
            let cl_rel_mem: ClReleaseObj = load_sym(h, b"clReleaseMemObject\0")?;
            let cl_rel_kern: ClReleaseObj = load_sym(h, b"clReleaseKernel\0")?;
            let cl_rel_prog: ClReleaseObj = load_sym(h, b"clReleaseProgram\0")?;
            let cl_rel_queue: ClReleaseObj = load_sym(h, b"clReleaseCommandQueue\0")?;
            let cl_rel_ctx: ClReleaseObj = load_sym(h, b"clReleaseContext\0")?;

            let mut n_plat: c_uint = 0;
            if cl_get_platforms(0, std::ptr::null_mut(), &mut n_plat) != 0 || n_plat == 0 {
                return Err("未找到可用的 OpenCL 平台".to_string());
            }
            let mut plats = vec![std::ptr::null_mut(); n_plat as usize];
            cl_get_platforms(n_plat, plats.as_mut_ptr(), std::ptr::null_mut());

            let mut chosen_dev: *mut c_void = std::ptr::null_mut();
            for p in &plats {
                let mut n_dev: c_uint = 0;
                if cl_get_devices(*p, 4, 0, std::ptr::null_mut(), &mut n_dev) == 0 && n_dev > 0 {
                    let mut devs = vec![std::ptr::null_mut(); n_dev as usize];
                    if cl_get_devices(*p, 4, n_dev, devs.as_mut_ptr(), std::ptr::null_mut()) == 0 {
                        chosen_dev = devs[0];
                        break;
                    }
                }
            }
            if chosen_dev.is_null() {
                return Err("未找到支持 OpenCL 的 GPU 设备".to_string());
            }

            let mut name_buf = vec![0u8; 256];
            let mut name_len: usize = 0;
            let dev_name = if cl_get_dev_info(
                chosen_dev,
                0x102B,
                name_buf.len(),
                name_buf.as_mut_ptr() as *mut c_void,
                &mut name_len,
            ) == 0
            {
                let end = name_buf.iter().position(|&b| b == 0).unwrap_or(name_len.min(255));
                String::from_utf8_lossy(&name_buf[..end]).trim().to_string()
            } else {
                "OpenCL GPU".to_string()
            };

            let mut err: c_int = 0;
            let ctx = cl_create_ctx(
                std::ptr::null(),
                1,
                &chosen_dev,
                std::ptr::null(),
                std::ptr::null_mut(),
                &mut err,
            );
            if ctx.is_null() || err != 0 {
                return Err(format!("创建 OpenCL 上下文失败 ({err})"));
            }
            let queue = cl_create_queue(ctx, chosen_dev, 0, &mut err);
            if queue.is_null() || err != 0 {
                cl_rel_ctx(ctx);
                return Err(format!("创建 OpenCL 命令队列失败 ({err})"));
            }

            let src_ptr = OPENCL_SCAN_KERNEL.as_ptr() as *const c_char;
            let src_len = OPENCL_SCAN_KERNEL.len();
            let prog = cl_create_prog(ctx, 1, &src_ptr, &src_len, &mut err);
            if prog.is_null() || err != 0 {
                cl_rel_queue(queue);
                cl_rel_ctx(ctx);
                return Err(format!("创建 OpenCL 程序失败 ({err})"));
            }
            let opts = CString::new("-cl-mad-enable").unwrap();
            let b_err = cl_build_prog(
                prog,
                1,
                &chosen_dev,
                opts.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
            );
            if b_err != 0 {
                cl_rel_prog(prog);
                cl_rel_queue(queue);
                cl_rel_ctx(ctx);
                return Err(format!("编译 OpenCL 内核失败 ({b_err})"));
            }

            let kname = CString::new("scan_tk").unwrap();
            let kern = cl_create_kern(prog, kname.as_ptr(), &mut err);
            if kern.is_null() || err != 0 {
                cl_rel_prog(prog);
                cl_rel_queue(queue);
                cl_rel_ctx(ctx);
                return Err(format!("创建 OpenCL 内核失败 ({err})"));
            }

            let max_hits: u32 = 1024;
            let buf_hits = cl_create_buf(ctx, 1, (max_hits as usize) * 4, std::ptr::null_mut(), &mut err);
            let buf_cnt = cl_create_buf(ctx, 1, 4, std::ptr::null_mut(), &mut err);
            let zero: u32 = 0;
            cl_write_buf(
                queue,
                buf_cnt,
                1,
                0,
                4,
                &zero as *const u32 as *const c_void,
                0,
                std::ptr::null(),
                std::ptr::null_mut(),
            );

            let fixed_u32 = [
                n0,
                n1,
                token,
                triples[0].0,
                triples[0].1,
                triples[1].0,
                triples[1].1,
                triples[2].0,
                triples[2].1,
            ];
            for (idx, val) in fixed_u32.iter().enumerate() {
                cl_set_arg(kern, (idx + 1) as c_uint, 4, val as *const u32 as *const c_void);
            }
            cl_set_arg(
                kern,
                10,
                std::mem::size_of::<*mut c_void>(),
                &buf_hits as *const *mut c_void as *const c_void,
            );
            cl_set_arg(
                kern,
                11,
                std::mem::size_of::<*mut c_void>(),
                &buf_cnt as *const *mut c_void as *const c_void,
            );
            cl_set_arg(kern, 12, 4, &max_hits as *const u32 as *const c_void);

            let batch: u64 = 1u64 << 25;
            let total: u64 = 1u64 << 32;
            let g_sz: usize = batch as usize;
            let l_sz: usize = 256;
            let mut done: u64 = 0;
            while done < total {
                let base_k = done as u32;
                cl_set_arg(kern, 0, 4, &base_k as *const u32 as *const c_void);
                let run_err = cl_ndrange(
                    queue,
                    kern,
                    1,
                    std::ptr::null(),
                    &g_sz,
                    &l_sz,
                    0,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                );
                if run_err != 0 {
                    cl_rel_mem(buf_hits);
                    cl_rel_mem(buf_cnt);
                    cl_rel_kern(kern);
                    cl_rel_prog(prog);
                    cl_rel_queue(queue);
                    cl_rel_ctx(ctx);
                    return Err(format!("OpenCL 执行异常 ({run_err})"));
                }
                cl_finish(queue);
                done += batch;
            }

            let mut cnt: u32 = 0;
            cl_read_buf(
                queue,
                buf_cnt,
                1,
                0,
                4,
                &mut cnt as *mut u32 as *mut c_void,
                0,
                std::ptr::null(),
                std::ptr::null_mut(),
            );
            let take = (cnt as usize).min(max_hits as usize);
            let mut hits = vec![0u32; take];
            if take > 0 {
                cl_read_buf(
                    queue,
                    buf_hits,
                    1,
                    0,
                    take * 4,
                    hits.as_mut_ptr() as *mut c_void,
                    0,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                );
            }

            cl_rel_mem(buf_hits);
            cl_rel_mem(buf_cnt);
            cl_rel_kern(kern);
            cl_rel_prog(prog);
            cl_rel_queue(queue);
            cl_rel_ctx(ctx);

            Ok((hits, dev_name))
        })();

        FreeLibrary(h);
        res
    }
}

pub fn recover_tk_gpu(
    path: &Path,
    bundle: &UnityFsBundle,
    asset: &SerializedAssetFile,
    profile: &AjisaiProfile,
) -> Result<TkRecoveryResult, String> {
    let t0 = Instant::now();
    let mut need_pids = Vec::new();
    for p in &profile.tex_pairs {
        need_pids.push(p.enc_tex_pid);
        need_pids.push(p.fallback_tex_pid);
    }
    let tex_map = load_texture_bytes(path, bundle, asset, &need_pids);

    let mut pair_constraints: Vec<(&AjisaiTexPair, HashMap<u32, [Option<u8>; 3]>)> = Vec::new();
    for p in &profile.tex_pairs {
        let (Some(enc), Some(fb)) = (tex_map.get(&p.enc_tex_pid), tex_map.get(&p.fallback_tex_pid))
        else {
            continue;
        };
        if fb.width != 64 || fb.height != 64 || fb.color_space != 1 {
            continue;
        }
        let mut cs: HashMap<u32, [Option<u8>; 3]> = HashMap::new();
        for y in 0..fb.height {
            for x in 0..fb.width {
                let fb_off = 4 * (y * fb.width + x);
                let mut dark_chs = [false; 3];
                let mut any = false;
                for c in 0..3 {
                    if fb.bytes[fb_off + c] <= 1 {
                        dark_chs[c] = true;
                        any = true;
                    }
                }
                if !any {
                    continue;
                }
                let s4 = sample4_indices(enc.width, enc.height, fb.width, fb.height, x, y);
                for &ix in &s4 {
                    let entry = cs.entry(ix as u32).or_insert([None; 3]);
                    let e_off = ix * 4;
                    for c in 0..3 {
                        if dark_chs[c] {
                            entry[c] = Some(enc.bytes[e_off + c]);
                        }
                    }
                }
            }
        }
        if !cs.is_empty() {
            pair_constraints.push((p, cs));
        }
    }

    let mut best_idx = None;
    let mut best_rgb3: Vec<(u32, u32)> = Vec::new();
    for (idx, (_, cs)) in pair_constraints.iter().enumerate() {
        let mut rgb3: Vec<(u32, u32)> = cs
            .iter()
            .filter_map(|(&ix, chs)| {
                let (Some(r), Some(g), Some(b)) = (chs[0], chs[1], chs[2]) else {
                    return None;
                };
                Some((ix, (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)))
            })
            .collect();
        rgb3.sort_unstable_by_key(|x| x.0);
        if rgb3.len() > best_rgb3.len() {
            best_rgb3 = rgb3;
            best_idx = Some(idx);
        }
    }

    let Some(b_idx) = best_idx else {
        return Err("未在 64x64 备用贴图中找到足够的暗部约束像素，无法离线恢复贴图密钥".to_string());
    };
    if best_rgb3.len() < 3 {
        return Err("暗部精确约束像素不足 3 个，无法唯一锁定贴图密钥".to_string());
    }

    let best_pair = pair_constraints[b_idx].0;
    let triples = [
        best_rgb3[0],
        best_rgb3[best_rgb3.len() / 2],
        best_rgb3[best_rgb3.len() - 1],
    ];

    let (candidates, dev_name) =
        gpu_scan_full_u32(best_pair.nonce0, best_pair.nonce1, best_pair.token, triples)?;

    for cand in candidates {
        let mut total_pixels = 0usize;
        let mut matched_pixels = 0usize;
        for (p, cs) in &pair_constraints {
            let pr = hs_prefix(cand, p.nonce0, p.nonce1, p.token);
            for (&ix, chs) in cs {
                total_pixels += 1;
                let w = hs_word(pr, ix);
                let ok = (0..3).all(|c| match chs[c] {
                    Some(v) => ((w >> (8 * c)) & 0xFF) as u8 == v,
                    None => true,
                });
                if ok {
                    matched_pixels += 1;
                }
            }
        }
        if total_pixels > 0 && matched_pixels == total_pixels {
            return Ok(TkRecoveryResult {
                tk: cand,
                elapsed_ms: t0.elapsed().as_millis(),
                matched_pixels,
                total_pixels,
                device_name: dev_name,
            });
        }
    }

    Err("全空间扫描未命中满足全部暗部校验约束的贴图密钥".to_string())
}

pub fn execute_ajisai_surgical_unlock(
    bundle: &UnityFsBundle,
    asset: &SerializedAssetFile,
    model: &AvatarBundleModel,
    profile: &AjisaiProfile,
    source_path: &Path,
    output_path: &Path,
) -> Result<UnlockReceipt, String> {
    let mut all_patches: Vec<FixedBytePatch> = Vec::new();
    let mut actions: Vec<UnlockActionSummary> = Vec::new();

    let mut recovered_tk: Option<u32> = None;
    if profile.has_encrypted_textures() {
        let res = recover_tk_gpu(source_path, bundle, asset, profile)?;
        let tk = res.tk;
        recovered_tk = Some(tk);
        let b0 = (tk & 0xFF) as f32;
        let b1 = ((tk >> 8) & 0xFF) as f32;
        let b2 = ((tk >> 16) & 0xFF) as f32;
        let b3 = ((tk >> 24) & 0xFF) as f32;

        let mut mat_patched = 0usize;
        for &mpid in &profile.ar_material_pids {
            if let Ok(patches) = asset.build_surgical_patches(mpid, "写入AjisaiFlow材质TK", |tree| {
                if let Some(arr) = tree
                    .get_mut("m_SavedProperties")
                    .and_then(|s| s.get_mut("m_Floats"))
                    .and_then(|v| v.as_array_mut())
                {
                    for pair in arr.iter_mut() {
                        if let TtValue::Pair(b) = pair.unwrap_data_mut() {
                            let k = b.0.as_str().unwrap_or_default();
                            let target = match k.as_str() {
                                "_AR_TK0" => Some(b0),
                                "_AR_TK1" => Some(b1),
                                "_AR_TK2" => Some(b2),
                                "_AR_TK3" => Some(b3),
                                _ => None,
                            };
                            if let Some(val) = target {
                                b.1 = TtValue::F32(val.to_bits());
                            }
                        }
                    }
                }
                Ok(())
            }) {
                if !patches.is_empty() {
                    mat_patched += 1;
                    all_patches.extend(patches);
                }
            }
        }
        actions.push(UnlockActionSummary {
            target_kind: "AjisaiFlow 贴图密钥还原".to_string(),
            target_name: format!("{} 个材质 ({})", mat_patched, res.device_name),
            detail: format!(
                "GPU 离线恢复 32-bit TK ({}ms, 校验 {}/{}) 并静态写入材质",
                res.elapsed_ms, res.matched_pixels, res.total_pixels
            ),
        });
    }

    if !profile.locked_smrs.is_empty() {
        let mut smr_patched = 0usize;
        for smr in &profile.locked_smrs {
            let idx = smr.unlock_bs_idx;
            if let Ok(patches) =
                asset.build_surgical_patches(smr.smr_pid, "恢复AjisaiFlow网格形态", |tree| {
                    if let Some(bw) = tree.get_mut("m_BlendShapeWeights") {
                        match bw.unwrap_data_mut() {
                            TtValue::F32List(l) => {
                                if let Some(slot) = l.get_mut(idx) {
                                    *slot = 100.0f32.to_bits();
                                }
                            }
                            TtValue::Array(arr) => {
                                if let Some(slot) = arr.get_mut(idx) {
                                    *slot = TtValue::F32(100.0f32.to_bits());
                                }
                            }
                            _ => {}
                        }
                    }
                    Ok(())
                })
            {
                if !patches.is_empty() {
                    smr_patched += 1;
                    all_patches.extend(patches);
                }
            }
        }
        actions.push(UnlockActionSummary {
            target_kind: "AjisaiFlow 网格还原".to_string(),
            target_name: format!("{} 个 SkinnedMeshRenderer", smr_patched),
            detail: "已将全部锁定网格的内置还原形态键默认权重置为 100.0".to_string(),
        });
    }

    let mut ctrl_layers_to_mute: HashMap<i64, Vec<usize>> = HashMap::new();
    for &(cpid, li) in &profile.tk_fx_layers {
        ctrl_layers_to_mute.entry(cpid).or_default().push(li);
    }
    let mut ctrl_sm_unlocks: HashMap<i64, Vec<(usize, usize)>> = HashMap::new();
    for &(cpid, smi, u_st) in &profile.mesh_unlock_layers {
        ctrl_sm_unlocks.entry(cpid).or_default().push((smi, u_st));
    }

    let mut all_ctrls: HashSet<i64> = HashSet::new();
    all_ctrls.extend(ctrl_layers_to_mute.keys().copied());
    all_ctrls.extend(ctrl_sm_unlocks.keys().copied());
    let mut sorted_ctrls: Vec<i64> = all_ctrls.into_iter().collect();
    sorted_ctrls.sort_unstable();

    for cpid in sorted_ctrls {
        let mutes = ctrl_layers_to_mute.get(&cpid).cloned().unwrap_or_default();
        let unlocks = ctrl_sm_unlocks.get(&cpid).cloned().unwrap_or_default();
        let mut notes = Vec::new();
        if let Ok(patches) =
            asset.build_surgical_patches(cpid, "解除AjisaiFlow控制器覆盖", |tree| {
                let Some(inner) = tree.get_mut("m_Controller") else {
                    return Ok(());
                };
                if !mutes.is_empty() {
                    if let Some(layers) = inner.get_mut("m_LayerArray").and_then(|v| v.as_array_mut())
                    {
                        for &li in &mutes {
                            if let Some(lv) = layers.get_mut(li) {
                                let l = lv.unwrap_data_mut();
                                if let Some(dw) = l.get_mut("m_DefaultWeight") {
                                    *dw = TtValue::F32(0.0f32.to_bits());
                                    notes.push(UnlockActionSummary {
                                        target_kind: "AjisaiFlow 贴图覆写层静音".to_string(),
                                        target_name: format!("FX Layer #{li}"),
                                        detail: "m_DefaultWeight: 1.0 → 0.0（防止第0帧覆写已还原的材质TK）"
                                            .to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
                if !unlocks.is_empty() {
                    if let Some(sms) = inner
                        .get_mut("m_StateMachineArray")
                        .and_then(|v| v.as_array_mut())
                    {
                        for &(smi, u_idx) in &unlocks {
                            if smi >= sms.len() {
                                continue;
                            }
                            let sm = sms[smi].unwrap_data_mut();
                            let old_def = sm
                                .get("m_DefaultState")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0) as usize;
                            let mut pinned = 0usize;
                            if let Some(states) = sm
                                .get_mut("m_StateConstantArray")
                                .and_then(|v| v.as_array_mut())
                            {
                                if u_idx < states.len() {
                                    let u_st = states[u_idx].unwrap_data_mut();
                                    let self_full_id = u_st
                                        .get("m_FullPathID")
                                        .and_then(|v| v.as_u64())
                                        .unwrap_or((30000 + u_idx) as u64)
                                        as u32;
                                    if let Some(trs) = u_st
                                        .get_mut("m_TransitionConstantArray")
                                        .and_then(|v| v.as_array_mut())
                                    {
                                        for tr_v in trs.iter_mut() {
                                            let tr = tr_v.unwrap_data_mut();
                                            if let Some(df) = tr.get_mut("m_DestinationState") {
                                                let cur = df.as_u64().unwrap_or(0) as u32;
                                                if cur != self_full_id {
                                                    *df = TtValue::U64(self_full_id as u64);
                                                    pinned += 1;
                                                }
                                            }
                                            if let Some(sf) = tr.get_mut("m_CanTransitionToSelf") {
                                                *sf = TtValue::Bool(0);
                                            }
                                        }
                                    }
                                    if let Some(atrs) = sm
                                        .get_mut("m_AnyStateTransitionConstantArray")
                                        .and_then(|v| v.as_array_mut())
                                    {
                                        for atr_v in atrs.iter_mut() {
                                            let atr = atr_v.unwrap_data_mut();
                                            if let Some(df) = atr.get_mut("m_DestinationState") {
                                                let cur = df.as_u64().unwrap_or(0) as u32;
                                                if cur != self_full_id {
                                                    *df = TtValue::U64(self_full_id as u64);
                                                    pinned += 1;
                                                }
                                            }
                                            if let Some(sf) = atr.get_mut("m_CanTransitionToSelf") {
                                                *sf = TtValue::Bool(0);
                                            }
                                        }
                                    }
                                }
                            }
                            if let Some(def_f) = sm.get_mut("m_DefaultState") {
                                *def_f = TtValue::U64(u_idx as u64);
                            }
                            notes.push(UnlockActionSummary {
                                target_kind: "AjisaiFlow 渲染/形态解锁层".to_string(),
                                target_name: format!("FX Machine #{smi}"),
                                detail: format!(
                                    "默认状态 {old_def} → {u_idx}（阻断 {pinned} 条回锁边）"
                                ),
                            });
                        }
                    }
                }
                Ok(())
            })
        {
            if !patches.is_empty() {
                actions.extend(notes);
                all_patches.extend(patches);
            }
        }
    }

    if all_patches.is_empty() {
        return Err("AjisaiFlow 保护目标已处于解锁默认态，无需重复写回".to_string());
    }

    let total_patched_bytes: usize = all_patches.iter().map(|p| p.after.len()).sum();
    let patch_count = all_patches.len();

    bundle.repack_with_fixed_patches(source_path, output_path, &all_patches)?;

    let verify_bundle = UnityFsBundle::inspect(output_path)
        .map_err(|e| format!("复验失败（输出 UnityFS 头部校验未通过）: {e}"))?;
    let verify_nodes = verify_bundle
        .extract_serialized_nodes(output_path)
        .map_err(|e| format!("复验失败（输出序列化流解压未通过）: {e}"))?;
    let verify_cab = verify_nodes
        .into_iter()
        .find(|n| n.node.index == asset.node_index)
        .ok_or("复验失败：未找到主 CAB 节点")?;
    let verify_asset = SerializedAssetFile::parse(
        verify_cab.node.index,
        verify_cab.node.name,
        verify_cab.bytes,
    )
    .map_err(|e| format!("复验失败（SerializedFile 解析错误）: {e}"))?;

    if verify_asset.objects.len() != asset.objects.len() {
        let _ = std::fs::remove_file(output_path);
        return Err(format!(
            "复验失败：对象总数变化 ({} != {})",
            verify_asset.objects.len(),
            asset.objects.len()
        ));
    }

    let mut verified_ok = true;
    if let Some(tk) = recovered_tk {
        let want = [
            (tk & 0xFF) as f32,
            ((tk >> 8) & 0xFF) as f32,
            ((tk >> 16) & 0xFF) as f32,
            ((tk >> 24) & 0xFF) as f32,
        ];
        for &mpid in &profile.ar_material_pids {
            if let Some(obj) = verify_asset.objects.get(&mpid) {
                if let Ok(tree) = verify_asset.read_object(obj) {
                    let (fs, _) = parse_material_props(&tree);
                    let got = [
                        fs.get("_AR_TK0").copied().unwrap_or(-1.0),
                        fs.get("_AR_TK1").copied().unwrap_or(-1.0),
                        fs.get("_AR_TK2").copied().unwrap_or(-1.0),
                        fs.get("_AR_TK3").copied().unwrap_or(-1.0),
                    ];
                    if (0..4).any(|i| (got[i] - want[i]).abs() > 1e-3) {
                        verified_ok = false;
                        break;
                    }
                }
            }
        }
    }
    if verified_ok {
        for smr in &profile.locked_smrs {
            if let Some(obj) = verify_asset.objects.get(&smr.smr_pid) {
                if let Ok(tree) = verify_asset.read_object(obj) {
                    let w = tree
                        .get("m_BlendShapeWeights")
                        .and_then(|v| match v.unwrap_data() {
                            TtValue::F32List(l) => l.get(smr.unlock_bs_idx).map(|&b| f32::from_bits(b) as f64),
                            TtValue::Array(a) => a.get(smr.unlock_bs_idx).and_then(|x| x.as_f64()),
                            _ => None,
                        })
                        .unwrap_or(0.0);
                    if (w - 100.0).abs() > 1e-3 {
                        verified_ok = false;
                        break;
                    }
                }
            }
        }
    }

    let _ = model;
    if !verified_ok {
        let _ = std::fs::remove_file(output_path);
        return Err("复验失败：写回后的材质 TK 或网格形态键未全部生效，已自动撤回输出文件".to_string());
    }

    Ok(UnlockReceipt {
        output_path: output_path.display().to_string(),
        source_sha256: bundle.source_sha256.clone(),
        output_sha256: verify_bundle.source_sha256,
        patch_count,
        total_patched_bytes,
        reparsed_object_count: verify_asset.objects.len(),
        frame0_verified_unlocked: true,
        actions,
    })
}
