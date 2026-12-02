use crate::serialized_file::{ObjectInfo, SerializedAssetFile};
use crate::typetree::{BinReader, TtValue};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[inline]
pub fn unity_crc32(s: &str) -> u32 {
    crc32fast::hash(s.as_bytes())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HierarchyNode {
    pub game_object_id: i64,
    pub transform_id: i64,
    pub parent_transform_id: i64,
    pub name: String,
    pub rel_path: String,
    pub path_hash: u32,
    pub initial_active: bool,
    pub effective_initial_active: bool,
    pub local_pos: [f32; 3],
    pub local_scale: [f32; 3],
    pub effective_scale: [f32; 3],
    pub under_head_or_hips: bool,
    pub renderer: Option<RendererInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RendererInfo {
    pub component_id: i64,
    pub class_id: i32,
    pub initial_enabled: bool,
    pub mesh_id: i64,
    pub mesh_name: String,
    pub vertex_count: u32,
    pub aabb_extent: [f32; 3],
    pub material_names: Vec<String>,
    #[serde(default)]
    pub bone_count: usize,
    #[serde(default)]
    pub blendshape_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExprParamDef {
    pub name: String,
    pub value_type: i32,
    pub default_value: f32,
    pub saved: bool,
    pub synced: bool,
    pub param_index: usize,
}

pub fn ser_i64_as_str<S: serde::Serializer>(val: &i64, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&val.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuControl {
    pub name: String,
    pub control_type: i32,
    pub parameter: String,
    pub value: f32,
    pub sub_parameters: Vec<String>,
    #[serde(serialize_with = "ser_i64_as_str")]
    pub submenu_id: i64,
    #[serde(default, serialize_with = "ser_i64_as_str")]
    pub icon_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuAsset {
    #[serde(serialize_with = "ser_i64_as_str")]
    pub path_id: i64,
    pub name: String,
    pub controls: Vec<MenuControl>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContactInfo {
    pub path_id: i64,
    pub is_receiver: bool,
    pub enabled: bool,
    pub game_object_name: String,
    pub game_object_active: bool,
    pub parameter: String,
    pub receiver_type: i32,
    pub allow_self: bool,
    pub allow_others: bool,
    pub tags: Vec<String>,
    pub radius: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParamDriverOp {
    pub dest_name: String,
    pub op_type: i32,
    pub value: f32,
    pub source_name: String,
    pub convert_range: bool,
    pub source_min: f32,
    pub source_max: f32,
    pub dest_min: f32,
    pub dest_max: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocomotionEffect {
    pub behaviour_path_id: i64,
    pub disable_locomotion: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackingEffect {
    pub behaviour_path_id: i64,
    pub locked_channels: usize,
    pub tracking_channels: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerControlEffect {
    pub behaviour_path_id: i64,
    pub playable: i32,
    pub target_layer: usize,
    pub goal_weight: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimCurveWrite {
    pub clip_path_id: i64,
    pub clip_name: String,
    pub path_hash: u32,
    pub resolved_path: String,
    pub attribute_hash: u32,
    pub attribute_name: String,
    pub type_id: i32,
    pub custom_type: i32,
    pub first_value: f32,
    pub last_value: f32,
    #[serde(default)]
    pub sample_values: Vec<f32>,
    #[serde(default)]
    pub clip_start_time: f32,
    #[serde(default)]
    pub clip_stop_time: f32,
    #[serde(default)]
    pub cubic_keys: Vec<[f32; 5]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransitionCond {
    pub mode: i32,
    pub param_hash: u32,
    pub param_name: String,
    pub threshold: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateTransition {
    pub dest_state: Option<usize>,
    pub is_exit: bool,
    pub has_exit_time: bool,
    pub exit_time: f32,
    pub duration: f32,
    pub can_transition_to_self: bool,
    pub conditions: Vec<TransitionCond>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlendParamRead {
    pub param_hash: u32,
    pub param_name: String,
    pub threshold: Option<f32>,
    pub clip_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControllerState {
    pub index: usize,
    pub name: String,
    pub full_path_id: u32,
    pub write_default_values: bool,
    #[serde(default)]
    pub time_param: Option<String>,
    #[serde(default)]
    pub cycle_offset: f32,
    pub transitions: Vec<StateTransition>,
    pub clip_indices: Vec<usize>,
    pub blend_reads: Vec<BlendParamRead>,
    pub driver_ops: Vec<ParamDriverOp>,
    pub locomotion: Option<LocomotionEffect>,
    pub tracking: Option<TrackingEffect>,
    pub layer_controls: Vec<LayerControlEffect>,
    pub anim_writes: Vec<AnimCurveWrite>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControllerMachine {
    pub machine_index: usize,
    pub layer_index: Option<usize>,
    pub layer_name: String,
    pub default_weight: f32,
    pub blending_mode: i32,
    pub default_state: usize,
    pub states: Vec<ControllerState>,
    pub any_transitions: Vec<StateTransition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedController {
    pub path_id: i64,
    pub name: String,
    pub playable_slot: String,
    pub is_active_playable: bool,
    pub param_defaults: HashMap<String, (String, f32)>,
    pub machines: Vec<ControllerMachine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalCryptoIndicator {
    pub kind: String,
    pub target_name: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct AvatarBundleModel {
    pub avatar_name: String,
    pub root_game_object_id: i64,
    pub expr_params_path_id: Option<i64>,
    pub expr_params: Vec<ExprParamDef>,
    pub root_menu_ids: Vec<i64>,
    pub menus: HashMap<i64, MenuAsset>,
    pub contacts: Vec<ContactInfo>,
    pub physbone_params: HashSet<String>,
    pub crypto_indicators: Vec<ExternalCryptoIndicator>,
    pub hierarchy: HashMap<u32, Vec<HierarchyNode>>,
    pub all_nodes: Vec<HierarchyNode>,
    pub controllers: Vec<ParsedController>,
}

impl AvatarBundleModel {
    pub fn extract(asset: &SerializedAssetFile) -> Result<Self, String> {
        let scripts = extract_script_map(asset);

        let mut descriptor_root_go: Option<i64> = None;
        let mut playable_controllers: HashMap<i64, String> = HashMap::new();
        let mut root_menu_ids: Vec<i64> = Vec::new();
        let mut expr_params_path_id: Option<i64> = None;
        let mut all_expr_param_assets: HashMap<i64, Vec<ExprParamDef>> = HashMap::new();
        let mut menus: HashMap<i64, MenuAsset> = HashMap::new();
        let mut raw_contacts: Vec<(i64, String, TtValue)> = Vec::new();
        let mut physbone_params: HashSet<String> = HashSet::new();

        for &pid in &asset.object_order {
            let info = &asset.objects[&pid];
            if info.class_id != 114 {
                continue;
            }
            let Some((script_name, shift)) = detect_mono_script(asset, info, &scripts) else {
                continue;
            };
            match script_name.as_str() {
                "VRCAvatarDescriptor"
                | "VRCExpressionsMenu"
                | "VRCExpressionParameters"
                | "VRCContactReceiver"
                | "VRCContactSender"
                | "VRCPhysBone" => {}
                _ => continue,
            }
            let Some(tree) = read_mono_with_shift(asset, info, shift) else {
                continue;
            };

            match script_name.as_str() {
                "VRCAvatarDescriptor" => {
                    if let Some(gid) = tree.get("m_GameObject").and_then(|v| v.local_pptr()) {
                        descriptor_root_go = Some(gid);
                    }
                    if tree
                        .get("customizeAnimationLayers")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                    {
                        for field in ["baseAnimationLayers", "specialAnimationLayers"] {
                            if let Some(arr) = tree.get(field).and_then(|v| v.as_array()) {
                                for raw_layer in arr {
                                    let layer_type =
                                        raw_layer.get("type").and_then(|v| v.as_i64()).unwrap_or(-1);
                                    let slot_name = match layer_type {
                                        0 => "Base",
                                        2 => "Additive",
                                        3 => "Gesture",
                                        4 => "Action",
                                        5 => "FX",
                                        6 => "Sitting",
                                        _ => "Special",
                                    };
                                    if let Some(cid) = raw_layer
                                        .get("animatorController")
                                        .and_then(|v| v.local_pptr())
                                    {

                                        let entry = playable_controllers
                                            .entry(cid)
                                            .or_insert_with(|| slot_name.to_string());
                                        if slot_name == "FX" {
                                            *entry = "FX".to_string();
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if tree
                        .get("customExpressions")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                    {
                        if let Some(mid) = tree.get("expressionsMenu").and_then(|v| v.local_pptr())
                        {
                            if !root_menu_ids.contains(&mid) {
                                root_menu_ids.push(mid);
                            }
                        }
                        if let Some(epid) =
                            tree.get("expressionParameters").and_then(|v| v.local_pptr())
                        {
                            expr_params_path_id = Some(epid);
                        }
                    }
                }
                "VRCExpressionsMenu" => {
                    let name = tree.get("m_Name").and_then(|v| v.as_str()).unwrap_or_default();
                    let mut controls = Vec::new();
                    if let Some(arr) = tree.get("controls").and_then(|v| v.as_array()) {
                        for c in arr {
                            let cname = c.get("name").and_then(|v| v.as_str()).unwrap_or_default();
                            let ctype =
                                c.get("type").and_then(|v| v.as_i64()).unwrap_or(101) as i32;
                            let param = c
                                .get("parameter")
                                .and_then(|p| p.get("name"))
                                .and_then(|v| v.as_str())
                                .unwrap_or_default();
                            let val = c.get("value").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
                            let mut sub_params = Vec::new();
                            if let Some(subs) = c.get("subParameters").and_then(|v| v.as_array()) {
                                for sp in subs {
                                    if let Some(spn) = sp.get("name").and_then(|v| v.as_str()) {
                                        if !spn.is_empty() {
                                            sub_params.push(spn);
                                        }
                                    }
                                }
                            }
                            let submenu_id =
                                c.get("subMenu").and_then(|v| v.local_pptr()).unwrap_or(0);
                            let icon_id =
                                c.get("icon").and_then(|v| v.local_pptr()).unwrap_or(0);
                            controls.push(MenuControl {
                                name: cname,
                                control_type: ctype,
                                parameter: param,
                                value: val,
                                sub_parameters: sub_params,
                                submenu_id,
                                icon_id,
                            });
                        }
                    }
                    menus.insert(
                        pid,
                        MenuAsset {
                            path_id: pid,
                            name,
                            controls,
                        },
                    );
                }
                "VRCExpressionParameters" => {
                    if let Some(arr) = tree.get("parameters").and_then(|v| v.as_array()) {
                        let mut parsed_params = Vec::with_capacity(arr.len());
                        for (idx, p) in arr.iter().enumerate() {
                            let pname =
                                p.get("name").and_then(|v| v.as_str()).unwrap_or_default();
                            if pname.is_empty() {
                                continue;
                            }
                            let vtype = p
                                .get("valueType")
                                .and_then(|v| v.as_i64())
                                .unwrap_or(0) as i32;
                            let def_val = p
                                .get("defaultValue")
                                .and_then(|v| v.as_f64())
                                .unwrap_or(0.0)
                                as f32;
                            let saved =
                                p.get("saved").and_then(|v| v.as_bool()).unwrap_or(true);
                            let synced = p
                                .get("networkSynced")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(true);
                            parsed_params.push(ExprParamDef {
                                name: pname,
                                value_type: vtype,
                                default_value: def_val,
                                saved,
                                synced,
                                param_index: idx,
                            });
                        }
                        all_expr_param_assets.insert(pid, parsed_params);
                    }
                }
                "VRCContactReceiver" | "VRCContactSender" => {
                    raw_contacts.push((pid, script_name, tree));
                }
                "VRCPhysBone" => {
                    if let Some(p) = tree.get("parameter").and_then(|v| v.as_str()) {
                        if !p.is_empty() {
                            for suf in [
                                "_IsGrabbed",
                                "_IsPosed",
                                "_Angle",
                                "_Stretch",
                                "_Squish",
                            ] {
                                physbone_params.insert(format!("{p}{suf}"));
                            }
                            physbone_params.insert(p);
                        }
                    }
                }
                _ => {}
            }
        }

        let expr_params: Vec<ExprParamDef> = if let Some(epid) = expr_params_path_id {
            all_expr_param_assets.remove(&epid).unwrap_or_default()
        } else {
            let best = all_expr_param_assets
                .into_iter()
                .max_by_key(|(_, list)| list.len());
            if let Some((best_id, list)) = best {
                expr_params_path_id = Some(best_id);
                list
            } else {
                Vec::new()
            }
        };

        if root_menu_ids.is_empty() && !menus.is_empty() {
            let referenced: HashSet<i64> = menus
                .values()
                .flat_map(|m| m.controls.iter().map(|c| c.submenu_id))
                .filter(|&id| id != 0)
                .collect();
            let mut roots: Vec<&MenuAsset> = menus
                .values()
                .filter(|m| !referenced.contains(&m.path_id))
                .collect();
            roots.sort_by_key(|m| std::cmp::Reverse(m.controls.len()));
            if let Some(best) = roots.first() {
                root_menu_ids.push(best.path_id);
            }
        }

        let (
            root_go_id,
            avatar_name,
            hierarchy,
            all_nodes,
            go_map,
            blendshape_hashes,
            mat_float_hashes,
            crypto_indicators,
        ) = build_scene_hierarchy(asset, descriptor_root_go, &mut playable_controllers);

        let mut contacts = Vec::with_capacity(raw_contacts.len());
        for (pid, sname, tree) in raw_contacts {
            let go_id = tree
                .get("m_GameObject")
                .and_then(|v| v.local_pptr())
                .unwrap_or(0);
            let (go_name, go_active) = go_map
                .get(&go_id)
                .map(|(n, a)| (n.clone(), *a))
                .unwrap_or_default();
            let mut tags = Vec::new();
            if let Some(tarr) = tree.get("collisionTags").and_then(|v| v.as_array()) {
                for item in tarr {
                    if let Some(s) = item.as_str() {
                        if !s.is_empty() {
                            tags.push(s);
                        }
                    }
                }
            }
            let is_receiver = sname == "VRCContactReceiver";
            contacts.push(ContactInfo {
                path_id: pid,
                is_receiver,
                enabled: tree
                    .get("m_Enabled")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true),
                game_object_name: go_name,
                game_object_active: go_active,
                parameter: if is_receiver {
                    tree.get("parameter")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                } else {
                    String::new()
                },
                receiver_type: tree
                    .get("receiverType")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0) as i32,
                allow_self: tree
                    .get("allowSelf")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                allow_others: tree
                    .get("allowOthers")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true),
                tags,
                radius: tree.get("radius").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
            });
        }

        let mut known_param_names: HashSet<String> = HashSet::new();
        for p in &expr_params {
            known_param_names.insert(p.name.clone());
        }
        for m in menus.values() {
            for c in &m.controls {
                if !c.parameter.is_empty() {
                    known_param_names.insert(c.parameter.clone());
                }
                for sp in &c.sub_parameters {
                    known_param_names.insert(sp.clone());
                }
            }
        }
        for ct in &contacts {
            if !ct.parameter.is_empty() {
                known_param_names.insert(ct.parameter.clone());
            }
        }
        for pb in &physbone_params {
            known_param_names.insert(pb.clone());
        }

        let mut controllers = Vec::new();
        for &pid in &asset.object_order {
            let info = &asset.objects[&pid];
            if info.class_id != 91 {
                continue;
            }
            let Ok(tree) = asset.read_object(info) else {
                continue;
            };
            let is_active = if playable_controllers.is_empty() {
                true
            } else {
                playable_controllers.contains_key(&pid)
            };
            let slot = playable_controllers
                .get(&pid)
                .cloned()
                .unwrap_or_else(|| {
                    if playable_controllers.is_empty() {
                        "FX".to_string()
                    } else {
                        "Detached".to_string()
                    }
                });

            if let Some(parsed) = parse_controller(
                asset,
                pid,
                &tree,
                slot,
                is_active,
                &scripts,
                &known_param_names,
                &hierarchy,
                &blendshape_hashes,
                &mat_float_hashes,
            ) {
                controllers.push(parsed);
            }
        }

        Ok(Self {
            avatar_name,
            root_game_object_id: root_go_id,
            expr_params_path_id,
            expr_params,
            root_menu_ids,
            menus,
            contacts,
            physbone_params,
            crypto_indicators,
            hierarchy,
            all_nodes,
            controllers,
        })
    }
}

fn extract_script_map(asset: &SerializedAssetFile) -> HashMap<i64, String> {
    let mut map = HashMap::new();
    for &pid in &asset.object_order {
        let info = &asset.objects[&pid];
        if info.class_id != 115 {
            continue;
        }
        if let Ok(tree) = asset.read_object(info) {
            let cname = tree
                .get("m_ClassName")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .or_else(|| tree.get("m_Name").and_then(|v| v.as_str()))
                .unwrap_or_default();
            if !cname.is_empty() {
                map.insert(pid, cname);
            }
        }
    }
    map
}

fn detect_mono_script(
    asset: &SerializedAssetFile,
    info: &ObjectInfo,
    scripts: &HashMap<i64, String>,
) -> Option<(String, usize)> {
    let raw = asset.object_bytes(info);
    if raw.len() < 28 {
        return None;
    }

    for shift in 0..=4usize {
        let off = 20 + shift;
        if off + 8 > raw.len() {
            break;
        }
        let mut r = BinReader::new(&raw[off - 4..off + 8], asset.endian, 0);
        let Ok(file_id) = r.read_i32() else { continue };
        let Ok(path_id) = r.read_i64() else { continue };
        if file_id == 0 {
            if let Some(name) = scripts.get(&path_id) {
                return Some((name.clone(), shift));
            }
        }
    }
    None
}

fn read_mono_with_shift(
    asset: &SerializedAssetFile,
    info: &ObjectInfo,
    shift: usize,
) -> Option<TtValue> {
    let node = asset.type_tree_for(info)?;
    let raw = asset.object_bytes(info);
    let phase = info.byte_start & 3;
    if shift == 0 {
        if let Ok(v) = crate::typetree::read_typetree(node, raw, asset.endian, phase, &asset.ref_types, false) {
            return Some(v);
        }
    }

    if (1..=4).contains(&shift) && raw.len() > 28 {
        for cut in 12..=20usize {
            if cut + shift > raw.len() {
                continue;
            }
            let mut repaired = Vec::with_capacity(raw.len());
            repaired.extend_from_slice(&raw[..cut]);
            repaired.extend_from_slice(&raw[cut + shift..]);
            repaired.resize(raw.len(), 0);
            if let Ok(v) = crate::typetree::read_typetree(
                node,
                &repaired,
                asset.endian,
                phase,
                &asset.ref_types,
                false,
            ) {
                return Some(v);
            }
        }
    }
    None
}

type SceneBuildResult = (
    i64,
    String,
    HashMap<u32, Vec<HierarchyNode>>,
    Vec<HierarchyNode>,
    HashMap<i64, (String, bool)>,
    HashMap<u32, String>,
    HashMap<u32, String>,
    Vec<ExternalCryptoIndicator>,
);

fn is_whitelisted_stock_shader(shader_name: &str) -> bool {
    let sl = shader_name.to_ascii_lowercase();
    sl.contains(".poiyomi/")
        || sl.contains("poiyomi")
        || sl.contains("liltoon")
        || sl.contains("ltspass")
        || sl.contains("realsweatsystem")
        || sl.contains("spspatched")
        || sl.contains("vrcfury")
        || sl.contains("vrchat/mobile")
        || sl.starts_with("standard")
        || sl.starts_with("unlit/")
        || sl.starts_with("particles/")
        || sl.starts_with("legacy shaders/")
        || sl.starts_with("hidden/internal")
        || sl.contains("arktoon")
        || sl.contains("uts2")
        || sl.contains("sunao")
        || sl.contains("silent")
        || sl.contains("mochie")
        || sl.contains("orels1")
        || sl.contains("quest")
}

fn build_scene_hierarchy(
    asset: &SerializedAssetFile,
    descriptor_root_go: Option<i64>,
    playable_controllers: &mut HashMap<i64, String>,
) -> SceneBuildResult {
    let mut go_map: HashMap<i64, (String, bool)> = HashMap::new();
    let mut go_components: HashMap<i64, Vec<i64>> = HashMap::new();
    let mut transform_map: HashMap<i64, (i64, i64, Vec<i64>, [f32; 3], [f32; 3])> = HashMap::new();
    let mut go_to_transform: HashMap<i64, i64> = HashMap::new();
    let mut mesh_summary: HashMap<i64, (String, u32, [f32; 3], usize)> = HashMap::new();
    let mut mat_names: HashMap<i64, String> = HashMap::new();
    let mut shader_names: HashMap<i64, String> = HashMap::new();
    let mut crypto_indicators: Vec<ExternalCryptoIndicator> = Vec::new();
    let mut seen_crypto_targets: HashSet<String> = HashSet::new();
    let mut blendshape_hashes: HashMap<u32, String> = HashMap::new();
    let mut mat_float_hashes: HashMap<u32, String> = HashMap::new();
    let mut mesh_filter_mesh: HashMap<i64, i64> = HashMap::new();
    let mut builtin_primitive_mesh: HashMap<i64, (String, u32, [f32; 3])> = HashMap::new();

    for &pid in &asset.object_order {
        let info = &asset.objects[&pid];
        if info.class_id == 48 {
            if let Ok(tree) = asset.read_object_filtered(info, &["m_Name", "m_ParsedForm"]) {
                let sname = tree
                    .get("m_ParsedForm")
                    .and_then(|p| p.get("m_Name"))
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .or_else(|| tree.get("m_Name").and_then(|v| v.as_str()))
                    .unwrap_or_default();
                if !sname.is_empty() {
                    shader_names.insert(pid, sname);
                }
            }
        }
    }

    for &pid in &asset.object_order {
        let info = &asset.objects[&pid];
        match info.class_id {
            1 => {

                if let Ok(tree) = asset.read_object(info) {
                    let name = tree.get("m_Name").and_then(|v| v.as_str()).unwrap_or_default();
                    let active = tree
                        .get("m_IsActive")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true);
                    let mut comps = Vec::new();
                    if let Some(arr) = tree.get("m_Component").and_then(|v| v.as_array()) {
                        for item in arr {
                            let cid = item
                                .get("component")
                                .and_then(|v| v.local_pptr())
                                .or_else(|| item.local_pptr());
                            if let Some(c) = cid {
                                comps.push(c);
                            }
                        }
                    }
                    go_map.insert(pid, (name, active));
                    go_components.insert(pid, comps);
                }
            }
            4 | 224 => {

                if let Ok(tree) = asset.read_object(info) {
                    let go_id = tree
                        .get("m_GameObject")
                        .and_then(|v| v.local_pptr())
                        .unwrap_or(0);
                    let father = tree
                        .get("m_Father")
                        .and_then(|v| v.local_pptr())
                        .unwrap_or(0);
                    let pos = read_vec3(tree.get("m_LocalPosition"), [0.0, 0.0, 0.0]);
                    let scale = read_vec3(tree.get("m_LocalScale"), [1.0, 1.0, 1.0]);
                    let mut children = Vec::new();
                    if let Some(arr) = tree.get("m_Children").and_then(|v| v.as_array()) {
                        for ch in arr {
                            if let Some(cid) = ch.local_pptr() {
                                children.push(cid);
                            }
                        }
                    }
                    if go_id != 0 {
                        go_to_transform.insert(go_id, pid);
                    }
                    transform_map.insert(pid, (go_id, father, children, pos, scale));
                }
            }
            21 => {

                if let Ok(tree) =
                    asset.read_object_filtered(info, &["m_Name", "m_Shader", "m_SavedProperties"])
                {
                    let name = tree.get("m_Name").and_then(|v| v.as_str()).unwrap_or_default();
                    let spid = tree.get("m_Shader").and_then(|v| v.local_pptr()).unwrap_or(0);
                    let sname = shader_names.get(&spid).cloned().unwrap_or_default();
                    let stock_shader = is_whitelisted_stock_shader(&sname);
                    mat_names.insert(pid, name.clone());
                    let mut crypto_props = Vec::new();
                    if let Some(saved) = tree.get("m_SavedProperties") {
                        for arr_field in ["m_Floats", "m_Ints"] {
                            if let Some(floats) = saved.get(arr_field).and_then(|v| v.as_array()) {
                                for pair in floats {
                                    if let TtValue::Pair(b) = pair.unwrap_data() {
                                        if let Some(prop) = b.0.as_str() {
                                            if !prop.is_empty() {
                                                if arr_field == "m_Floats" {
                                                    let full = format!("material.{prop}");
                                                    mat_float_hashes
                                                        .insert(unity_crc32(&full), full.clone());
                                                    let tagged = 0x8000_0000
                                                        | (unity_crc32(&prop) & 0x0FFF_FFFF);
                                                    mat_float_hashes.insert(tagged, full);
                                                }
                                                if !stock_shader {
                                                    let pl = prop.to_ascii_lowercase();
                                                    if pl != "_ignoreencryption"
                                                        && pl != "_forgottolockmaterial"
                                                        && (pl.starts_with("_ar_")
                                                            || pl.contains("shellprotector")
                                                            || pl.contains("decrypt")
                                                            || pl.contains("vertexcipher")
                                                            || pl.contains("vertexlock")
                                                            || pl.contains("_lockkey")
                                                            || pl.contains("_osc_key")
                                                            || pl.contains("meshscramble"))
                                                    {
                                                        crypto_props.push(prop);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if !stock_shader {
                        let sl = sname.to_ascii_lowercase();
                        let crypto_shader_name = sl.contains("shellprotector")
                            || sl.contains("meshprotector")
                            || sl.contains("vertexencrypt")
                            || sl.contains("vertexdecrypt")
                            || sl.contains("avatarcipher");
                        if !crypto_props.is_empty() || crypto_shader_name {
                            let dedup_key = format!("shader:{sname}");
                            if seen_crypto_targets.insert(dedup_key) {
                                crypto_indicators.push(ExternalCryptoIndicator {
                                    kind: "ShaderVertexCrypto".to_string(),
                                    target_name: if sname.is_empty() {
                                        name
                                    } else {
                                        sname
                                    },
                                    detail: if crypto_props.is_empty() {
                                        "检出自定义顶点/材质加密着色器".to_string()
                                    } else {
                                        format!(
                                            "检出着色器密钥属性 ({})",
                                            crypto_props
                                                .into_iter()
                                                .take(4)
                                                .collect::<Vec<_>>()
                                                .join(", ")
                                        )
                                    },
                                });
                            }
                        }
                    }
                }
            }
            33 => {

                if let Ok(tree) = asset.read_object(info) {
                    let go_id = tree
                        .get("m_GameObject")
                        .and_then(|v| v.as_str().map(|_| 0))
                        .unwrap_or_else(|| {
                            tree.get("m_GameObject")
                                .and_then(|v| v.local_pptr())
                                .unwrap_or(0)
                        });
                    if go_id != 0 {
                        if let Some(m_mesh) = tree.get("m_Mesh") {
                            if let Some(mid) = m_mesh.local_pptr() {
                                mesh_filter_mesh.insert(go_id, mid);
                            } else {
                                let ext_fid = m_mesh
                                    .get("m_FileID")
                                    .and_then(|v| v.as_i64())
                                    .unwrap_or(0);
                                let ext_pid = m_mesh
                                    .get("m_PathID")
                                    .and_then(|v| v.as_i64())
                                    .unwrap_or(0);
                                if ext_fid > 0 {
                                    if let Some(prim) = unity_builtin_primitive_summary(ext_pid) {
                                        builtin_primitive_mesh.insert(go_id, prim);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            43 => {

                if let Ok(tree) = asset.read_object_filtered(
                    info,
                    &["m_Name", "m_Shapes", "m_LocalAABB", "m_VertexData"],
                ) {
                    let mname = tree.get("m_Name").and_then(|v| v.as_str()).unwrap_or_default();
                    let vcount = tree
                        .get("m_VertexData")
                        .and_then(|vd| vd.get("m_VertexCount"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as u32;
                    let extent = tree
                        .get("m_LocalAABB")
                        .map(|bb| read_vec3(bb.get("m_Extent"), [0.0, 0.0, 0.0]))
                        .unwrap_or([0.0, 0.0, 0.0]);
                    let mut bs_count = 0usize;
                    if let Some(channels) = tree
                        .get("m_Shapes")
                        .and_then(|s| s.get("channels"))
                        .and_then(|v| v.as_array())
                    {
                        bs_count = channels.len();
                        for ch in channels {
                            if let Some(sname) = ch.get("name").and_then(|v| v.as_str()) {
                                if !sname.is_empty() {
                                    let nh = ch
                                        .get("nameHash")
                                        .and_then(|v| v.as_u64())
                                        .map(|x| x as u32)
                                        .unwrap_or_else(|| unity_crc32(&sname));
                                    let full = format!("blendShape.{sname}");
                                    blendshape_hashes.insert(nh, full.clone());
                                    blendshape_hashes.insert(unity_crc32(&full), full);
                                }
                            }
                        }
                    }
                    mesh_summary.insert(pid, (mname, vcount, extent, bs_count));
                }
            }
            95 => {

                if playable_controllers.is_empty() {
                    if let Ok(tree) = asset.read_object(info) {
                        if let Some(cid) = tree.get("m_Controller").and_then(|v| v.local_pptr()) {
                            playable_controllers.insert(cid, "Animator".to_string());
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let mut go_renderer: HashMap<i64, RendererInfo> = HashMap::new();
    for &pid in &asset.object_order {
        let info = &asset.objects[&pid];
        if info.class_id != 137 && info.class_id != 23 {
            continue;
        }
        let Ok(tree) = asset.read_object(info) else {
            continue;
        };
        let Some(go_id) = tree.get("m_GameObject").and_then(|v| v.local_pptr()) else {
            continue;
        };
        let enabled = tree
            .get("m_Enabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let mesh_id = if info.class_id == 137 {
            tree.get("m_Mesh").and_then(|v| v.local_pptr()).unwrap_or(0)
        } else {
            mesh_filter_mesh.get(&go_id).copied().unwrap_or(0)
        };
        let bone_count = if info.class_id == 137 {
            tree.get("m_Bones")
                .and_then(|v| v.as_array())
                .map(|a| a.len())
                .unwrap_or(0)
        } else {
            0
        };
        let (mesh_name, vertex_count, mut aabb_extent, blendshape_count) = mesh_summary
            .get(&mesh_id)
            .cloned()
            .or_else(|| {
                if info.class_id == 23 && mesh_id == 0 {
                    builtin_primitive_mesh
                        .get(&go_id)
                        .cloned()
                        .map(|(n, v, e)| (n, v, e, 0))
                } else {
                    None
                }
            })
            .unwrap_or_else(|| (String::new(), 0, [0.0, 0.0, 0.0], 0));
        if info.class_id == 137 {
            if let Some(bb) = tree.get("m_AABB") {
                let ext = read_vec3(bb.get("m_Extent"), [0.0, 0.0, 0.0]);
                if ext[0] > 0.0 || ext[1] > 0.0 || ext[2] > 0.0 {
                    aabb_extent = ext;
                }
            }
        }
        let mut mnames = Vec::new();
        if let Some(marr) = tree.get("m_Materials").and_then(|v| v.as_array()) {
            for mptr in marr {
                if let Some(mid) = mptr.local_pptr() {
                    if let Some(mn) = mat_names.get(&mid) {
                        mnames.push(mn.clone());
                    }
                }
            }
        }
        go_renderer.insert(
            go_id,
            RendererInfo {
                component_id: pid,
                class_id: info.class_id,
                initial_enabled: enabled,
                mesh_id,
                mesh_name,
                vertex_count,
                aabb_extent,
                material_names: mnames,
                bone_count,
                blendshape_count,
            },
        );
    }

    let root_go = descriptor_root_go.unwrap_or_else(|| {

        let mut best_go = 0i64;
        let mut best_children = 0usize;
        for (&_tid, (gid, father, children, _, _)) in &transform_map {
            if *father == 0 && children.len() >= best_children {
                best_children = children.len();
                best_go = *gid;
            }
        }
        best_go
    });

    let avatar_name = go_map
        .get(&root_go)
        .map(|(n, _)| n.clone())
        .unwrap_or_else(|| "UnknownAvatar".to_string());

    let mut hierarchy: HashMap<u32, Vec<HierarchyNode>> = HashMap::new();
    let mut all_nodes = Vec::new();
    if let Some(&root_tid) = go_to_transform.get(&root_go) {
        let mut stack = vec![(root_tid, String::new(), false, true, [1.0f32, 1.0, 1.0])];
        let mut visited = HashSet::new();
        while let Some((tid, rel_path, ancestor_bone, parent_eff_active, parent_eff_scale)) =
            stack.pop()
        {
            if !visited.insert(tid) {
                continue;
            }
            let Some((gid, father, children, pos, scale)) = transform_map.get(&tid) else {
                continue;
            };
            let (name, active) = go_map
                .get(gid)
                .cloned()
                .unwrap_or_else(|| (String::new(), true));
            let effective_initial_active = parent_eff_active && active;
            let effective_scale = [
                parent_eff_scale[0] * scale[0],
                parent_eff_scale[1] * scale[1],
                parent_eff_scale[2] * scale[2],
            ];
            let lower_name = name.to_ascii_lowercase();
            let is_head_or_hips = ancestor_bone
                || lower_name == "head"
                || lower_name == "neck"
                || lower_name == "hips"
                || lower_name.contains("head")
                || lower_name.contains("chest");
            let path_hash = if rel_path.is_empty() {
                0
            } else {
                unity_crc32(&rel_path)
            };
            let renderer = go_renderer.get(gid).cloned();
            if let Some(r) = &renderer {
                if r.vertex_count >= 5000 {
                    let world_bad_aabb = (0..3).any(|ax| {
                        let we = r.aabb_extent[ax] * effective_scale[ax].abs();
                        !we.is_finite() || we > 5000.0
                    });
                    if world_bad_aabb && seen_crypto_targets.insert(format!("mesh:{}", r.mesh_name))
                    {
                        crypto_indicators.push(ExternalCryptoIndicator {
                            kind: "MeshVertexScramble".to_string(),
                            target_name: if r.mesh_name.is_empty() {
                                rel_path.clone()
                            } else {
                                r.mesh_name.clone()
                            },
                            detail: format!(
                                "核心网格世界包围盒异常发散 ({:.1}, {:.1}, {:.1})，存在离线顶点打乱特征",
                                r.aabb_extent[0] * effective_scale[0].abs(),
                                r.aabb_extent[1] * effective_scale[1].abs(),
                                r.aabb_extent[2] * effective_scale[2].abs()
                            ),
                        });
                    }
                }
            }
            let node = HierarchyNode {
                game_object_id: *gid,
                transform_id: tid,
                parent_transform_id: *father,
                name: name.clone(),
                rel_path: rel_path.clone(),
                path_hash,
                initial_active: active,
                effective_initial_active,
                local_pos: *pos,
                local_scale: *scale,
                effective_scale,
                under_head_or_hips: is_head_or_hips,
                renderer,
            };
            hierarchy.entry(path_hash).or_default().push(node.clone());
            all_nodes.push(node);

            for &child_tid in children.iter().rev() {
                let child_gid = transform_map.get(&child_tid).map(|x| x.0).unwrap_or(0);
                let child_name = go_map
                    .get(&child_gid)
                    .map(|(n, _)| n.as_str())
                    .unwrap_or("");
                let child_rel = if rel_path.is_empty() {
                    child_name.to_string()
                } else {
                    format!("{rel_path}/{child_name}")
                };
                stack.push((
                    child_tid,
                    child_rel,
                    is_head_or_hips,
                    effective_initial_active,
                    effective_scale,
                ));
            }
        }
    }

    let _ = go_components;
    (
        root_go,
        avatar_name,
        hierarchy,
        all_nodes,
        go_map,
        blendshape_hashes,
        mat_float_hashes,
        crypto_indicators,
    )
}

fn unity_builtin_primitive_summary(ext_path_id: i64) -> Option<(String, u32, [f32; 3])> {
    match ext_path_id {
        10202 => Some(("UnityBuiltin::Cube".to_string(), 24, [0.5, 0.5, 0.5])),
        10206 => Some(("UnityBuiltin::Cylinder".to_string(), 88, [0.5, 1.0, 0.5])),
        10207 => Some(("UnityBuiltin::Sphere".to_string(), 515, [0.5, 0.5, 0.5])),
        10208 => Some(("UnityBuiltin::Capsule".to_string(), 550, [0.5, 1.0, 0.5])),
        10209 => Some(("UnityBuiltin::Plane".to_string(), 121, [5.0, 0.01, 5.0])),
        10210 => Some(("UnityBuiltin::Quad".to_string(), 4, [0.5, 0.5, 0.01])),
        _ => None,
    }
}

fn read_vec3(v: Option<&TtValue>, default: [f32; 3]) -> [f32; 3] {
    let Some(v) = v else { return default };
    let x = v.get("x").and_then(|f| f.as_f64()).unwrap_or(default[0] as f64) as f32;
    let y = v.get("y").and_then(|f| f.as_f64()).unwrap_or(default[1] as f64) as f32;
    let z = v.get("z").and_then(|f| f.as_f64()).unwrap_or(default[2] as f64) as f32;
    [x, y, z]
}

#[allow(clippy::too_many_arguments)]
fn parse_controller(
    asset: &SerializedAssetFile,
    controller_id: i64,
    tree: &TtValue,
    playable_slot: String,
    is_active_playable: bool,
    scripts: &HashMap<i64, String>,
    known_param_names: &HashSet<String>,
    hierarchy: &HashMap<u32, Vec<HierarchyNode>>,
    blendshape_hashes: &HashMap<u32, String>,
    mat_float_hashes: &HashMap<u32, String>,
) -> Option<ParsedController> {
    let cname = tree.get("m_Name").and_then(|v| v.as_str()).unwrap_or_default();
    let ctrl = tree.get("m_Controller")?.unwrap_data();

    let mut tos: HashMap<u32, String> = HashMap::new();
    if let Some(tos_arr) = tree.get("m_TOS").and_then(|v| v.as_array()) {
        for item in tos_arr {
            if let TtValue::Pair(pair) = item.unwrap_data() {
                if let (Some(k), Some(s)) = (pair.0.as_u64(), pair.1.as_str()) {
                    tos.insert(k as u32, s);
                }
            }
        }
    }

    let (driver_map, loco_map, track_map, layer_ctrl_map, driver_param_names) =
        parse_controller_behaviours(asset, tree, scripts);

    for pname in known_param_names.iter().chain(driver_param_names.iter()) {
        if !pname.is_empty() {
            tos.entry(unity_crc32(pname)).or_insert_with(|| pname.clone());
        }
    }

    let param_defaults = parse_controller_param_defaults(ctrl, &tos);

    let mut clips_cache: Vec<Vec<AnimCurveWrite>> = Vec::new();
    if let Some(clip_ptrs) = tree.get("m_AnimationClips").and_then(|v| v.as_array()) {
        clips_cache.reserve(clip_ptrs.len());
        for cptr in clip_ptrs {
            if let Some(cpid) = cptr.local_pptr() {
                if let Some(cinfo) = asset.objects.get(&cpid) {
                    if cinfo.class_id == 74 {
                        if let Ok(ctree) = asset
                            .read_object_filtered(
                                cinfo,
                                &["m_Name", "m_ClipBindingConstant", "m_MuscleClip"],
                            )
                            .or_else(|_| asset.read_object(cinfo))
                        {
                            clips_cache.push(parse_animation_clip(
                                cpid,
                                &ctree,
                                &tos,
                                hierarchy,
                                blendshape_hashes,
                                mat_float_hashes,
                            ));
                            continue;
                        }
                    }
                }
            }
            clips_cache.push(Vec::new());
        }
    }

    let mut machine_layer_info: HashMap<usize, (usize, String, f32, i32)> = HashMap::new();
    if let Some(layers) = ctrl.get("m_LayerArray").and_then(|v| v.as_array()) {
        for (l_idx, raw_layer) in layers.iter().enumerate() {
            let l = raw_layer.unwrap_data();
            let sm_idx = l
                .get("m_StateMachineIndex")
                .and_then(|v| v.as_u64())
                .unwrap_or(u64::MAX) as usize;
            let binding_id = l.get("m_Binding").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let lname = tos
                .get(&binding_id)
                .cloned()
                .unwrap_or_else(|| format!("Layer_{l_idx}"));
            let weight = l
                .get("m_DefaultWeight")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0) as f32;
            let blend_mode = l
                .get("m_BlendingMode")
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32;
            machine_layer_info.entry(sm_idx).or_insert((l_idx, lname, weight, blend_mode));
        }
    }

    let mut machines = Vec::new();
    if let Some(sm_arr) = ctrl.get("m_StateMachineArray").and_then(|v| v.as_array()) {
        for (m_idx, raw_sm) in sm_arr.iter().enumerate() {
            let sm = raw_sm.unwrap_data();
            let default_state = sm
                .get("m_DefaultState")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize;
            let raw_states = sm
                .get("m_StateConstantArray")
                .and_then(|v| v.as_array())
                .unwrap_or(&[]);
            let raw_selectors = sm
                .get("m_SelectorStateConstantArray")
                .and_then(|v| v.as_array())
                .unwrap_or(&[]);
            let selector_count = raw_selectors.len();

            let mut state_idx_by_id: HashMap<u32, usize> = HashMap::new();
            for (s_idx, rs) in raw_states.iter().enumerate() {
                let s = rs.unwrap_data();
                if let Some(fid) = s.get("m_FullPathID").and_then(|v| v.as_u64()) {
                    state_idx_by_id.insert(fid as u32, s_idx);
                }
                if let Some(nid) = s.get("m_NameID").and_then(|v| v.as_u64()) {
                    state_idx_by_id.entry(nid as u32).or_insert(s_idx);
                }
            }

            let mut selector_edges: Vec<Vec<StateTransition>> = Vec::with_capacity(selector_count);
            for rsel in raw_selectors {
                let sel = rsel.unwrap_data();
                let mut edges = Vec::new();
                if let Some(starr) = sel.get("m_TransitionConstantArray").and_then(|v| v.as_array())
                {
                    for rte in starr {
                        let te = rte.unwrap_data();
                        let raw_d = te
                            .get("m_Destination")
                            .or_else(|| te.get("m_DestinationState"))
                            .and_then(|v| v.as_u64())
                            .unwrap_or(u64::MAX) as u32;
                        let dest_state = if let Some(&idx) = state_idx_by_id.get(&raw_d) {
                            Some(idx)
                        } else if raw_d >= 30000
                            && selector_count == 0
                            && ((raw_d - 30000) as usize) < raw_states.len()
                        {
                            Some((raw_d - 30000) as usize)
                        } else if (raw_d as usize) < raw_states.len() {
                            Some(raw_d as usize)
                        } else {
                            None
                        };
                        let mut conds = Vec::new();
                        if let Some(carr) =
                            te.get("m_ConditionConstantArray").and_then(|v| v.as_array())
                        {
                            for rc in carr {
                                let c = rc.unwrap_data();
                                let mode = c
                                    .get("m_ConditionMode")
                                    .and_then(|v| v.as_i64())
                                    .unwrap_or(0) as i32;
                                let pid =
                                    c.get("m_EventID").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                                let thresh = c
                                    .get("m_EventThreshold")
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0)
                                    as f32;
                                let pname = tos
                                    .get(&pid)
                                    .cloned()
                                    .unwrap_or_else(|| format!("hash_{pid}"));
                                conds.push(TransitionCond {
                                    mode,
                                    param_hash: pid,
                                    param_name: pname,
                                    threshold: thresh,
                                });
                            }
                        }
                        if dest_state.is_some() {
                            edges.push(StateTransition {
                                dest_state,
                                is_exit: false,
                                has_exit_time: false,
                                exit_time: 0.0,
                                duration: 0.0,
                                can_transition_to_self: false,
                                conditions: conds,
                            });
                        }
                    }
                }
                selector_edges.push(edges);
            }

            let (layer_index, layer_name, default_weight, blending_mode) = machine_layer_info
                .get(&m_idx)
                .cloned()
                .unwrap_or_else(|| (None.unwrap_or(m_idx), format!("Machine_{m_idx}"), 1.0, 0));
            let has_explicit_layer = machine_layer_info.contains_key(&m_idx);

            let mut states = Vec::with_capacity(raw_states.len());
            for (s_idx, rs) in raw_states.iter().enumerate() {
                let s = rs.unwrap_data();
                let name_id = s.get("m_NameID").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                let full_id = s
                    .get("m_FullPathID")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(name_id as u64) as u32;
                let sname = tos
                    .get(&name_id)
                    .or_else(|| tos.get(&full_id))
                    .cloned()
                    .unwrap_or_else(|| format!("State_{s_idx}"));
                let write_defaults = s
                    .get("m_WriteDefaultValues")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let time_param_id = s
                    .get("m_TimeParamID")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32;
                let cycle_param_id = s
                    .get("m_CycleOffsetParamID")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32;
                let time_param = if time_param_id != 0 {
                    Some(
                        tos.get(&time_param_id)
                            .cloned()
                            .unwrap_or_else(|| format!("hash_{time_param_id}")),
                    )
                } else if cycle_param_id != 0 {
                    Some(
                        tos.get(&cycle_param_id)
                            .cloned()
                            .unwrap_or_else(|| format!("hash_{cycle_param_id}")),
                    )
                } else {
                    None
                };
                let cycle_offset = s
                    .get("m_CycleOffset")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0) as f32;

                let mut transitions = Vec::new();
                if let Some(tarr) = s.get("m_TransitionConstantArray").and_then(|v| v.as_array()) {
                    for rt in tarr {
                        expand_transition_with_selectors(
                            rt,
                            &tos,
                            &state_idx_by_id,
                            raw_states.len(),
                            default_state.min(raw_states.len().saturating_sub(1)),
                            &selector_edges,
                            &mut transitions,
                        );
                    }
                }

                let (clip_indices, blend_reads) = parse_state_clips_and_blends(s, &tos);
                let mut anim_writes = Vec::new();
                for &c_idx in &clip_indices {
                    if let Some(cw) = clips_cache.get(c_idx) {
                        anim_writes.extend(cw.iter().cloned());
                    }
                }

                let bkey = (layer_index, full_id);
                let bkey_alt = (m_idx, full_id);
                let driver_ops = driver_map
                    .get(&bkey)
                    .or_else(|| driver_map.get(&bkey_alt))
                    .cloned()
                    .unwrap_or_default();
                let locomotion = loco_map
                    .get(&bkey)
                    .or_else(|| loco_map.get(&bkey_alt))
                    .cloned();
                let tracking = track_map
                    .get(&bkey)
                    .or_else(|| track_map.get(&bkey_alt))
                    .cloned();
                let layer_controls = layer_ctrl_map
                    .get(&bkey)
                    .or_else(|| layer_ctrl_map.get(&bkey_alt))
                    .cloned()
                    .unwrap_or_default();

                states.push(ControllerState {
                    index: s_idx,
                    name: sname,
                    full_path_id: full_id,
                    write_default_values: write_defaults,
                    time_param,
                    cycle_offset,
                    transitions,
                    clip_indices,
                    blend_reads,
                    driver_ops,
                    locomotion,
                    tracking,
                    layer_controls,
                    anim_writes,
                });
            }

            let mut any_transitions = Vec::new();
            if let Some(atarr) = sm
                .get("m_AnyStateTransitionConstantArray")
                .and_then(|v| v.as_array())
            {
                for rt in atarr {
                    expand_transition_with_selectors(
                        rt,
                        &tos,
                        &state_idx_by_id,
                        raw_states.len(),
                        default_state.min(raw_states.len().saturating_sub(1)),
                        &selector_edges,
                        &mut any_transitions,
                    );
                }
            }

            if let Some(entry_edges) = selector_edges.first() {
                let def_idx = default_state.min(states.len().saturating_sub(1));
                if let Some(def_st) = states.get_mut(def_idx) {
                    for ee in entry_edges {
                        if !ee.conditions.is_empty() && ee.dest_state != Some(def_idx) {
                            def_st.transitions.push(ee.clone());
                        }
                    }
                }
            }

            machines.push(ControllerMachine {
                machine_index: m_idx,
                layer_index: if has_explicit_layer {
                    Some(layer_index)
                } else {
                    None
                },
                layer_name,
                default_weight,
                blending_mode,
                default_state: default_state.min(states.len().saturating_sub(1)),
                states,
                any_transitions,
            });
        }
    }

    Some(ParsedController {
        path_id: controller_id,
        name: cname,
        playable_slot,
        is_active_playable,
        param_defaults,
        machines,
    })
}

type BehaviourMaps = (
    HashMap<(usize, u32), Vec<ParamDriverOp>>,
    HashMap<(usize, u32), LocomotionEffect>,
    HashMap<(usize, u32), TrackingEffect>,
    HashMap<(usize, u32), Vec<LayerControlEffect>>,
    HashSet<String>,
);

fn parse_controller_behaviours(
    asset: &SerializedAssetFile,
    tree: &TtValue,
    scripts: &HashMap<i64, String>,
) -> BehaviourMaps {
    let mut drivers = HashMap::new();
    let mut locos = HashMap::new();
    let mut tracks = HashMap::new();
    let mut layer_ctrls = HashMap::new();
    let mut param_names = HashSet::new();

    let Some(desc) = tree.get("m_StateMachineBehaviourVectorDescription") else {
        return (drivers, locos, tracks, layer_ctrls, param_names);
    };
    let Some(behaviours) = tree.get("m_StateMachineBehaviours").and_then(|v| v.as_array()) else {
        return (drivers, locos, tracks, layer_ctrls, param_names);
    };
    let Some(ranges) = desc
        .get("m_StateMachineBehaviourRanges")
        .and_then(|v| v.as_array())
    else {
        return (drivers, locos, tracks, layer_ctrls, param_names);
    };
    let Some(indices) = desc
        .get("m_StateMachineBehaviourIndices")
        .and_then(|v| v.as_u32_vec())
    else {
        return (drivers, locos, tracks, layer_ctrls, param_names);
    };

    for raw_pair in ranges {
        let TtValue::Pair(pair) = raw_pair.unwrap_data() else {
            continue;
        };
        let Some(layer_idx) = pair.0.get("m_LayerIndex").and_then(|v| v.as_u64()) else {
            continue;
        };
        let Some(state_id) = pair.0.get("m_StateID").and_then(|v| v.as_u64()) else {
            continue;
        };
        let Some(start) = pair.1.get("m_StartIndex").and_then(|v| v.as_u64()) else {
            continue;
        };
        let Some(count) = pair.1.get("m_Count").and_then(|v| v.as_u64()) else {
            continue;
        };
        let start = start as usize;
        let count = count as usize;
        if start.saturating_add(count) > indices.len() {
            continue;
        }
        let key = (layer_idx as usize, state_id as u32);
        for &b_idx in &indices[start..start + count] {
            let Some(b_ptr) = behaviours.get(b_idx as usize) else {
                continue;
            };
            let Some(b_pid) = b_ptr.local_pptr() else {
                continue;
            };
            let Some(b_info) = asset.objects.get(&b_pid) else {
                continue;
            };
            let Some((sname, shift)) = detect_mono_script(asset, b_info, scripts) else {
                continue;
            };
            let Some(btree) = read_mono_with_shift(asset, b_info, shift) else {
                continue;
            };

            match sname.as_str() {
                "VRCAvatarParameterDriver" => {
                    if let Some(parr) = btree.get("parameters").and_then(|v| v.as_array()) {
                        let entry: &mut Vec<ParamDriverOp> = drivers.entry(key).or_default();
                        for p in parr {
                            let dname =
                                p.get("name").and_then(|v| v.as_str()).unwrap_or_default();
                            if dname.is_empty() {
                                continue;
                            }
                            let sname_src =
                                p.get("source").and_then(|v| v.as_str()).unwrap_or_default();
                            param_names.insert(dname.clone());
                            if !sname_src.is_empty() {
                                param_names.insert(sname_src.clone());
                            }
                            entry.push(ParamDriverOp {
                                dest_name: dname,
                                op_type: p.get("type").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                                value: p.get("value").and_then(|v| v.as_f64()).unwrap_or(0.0)
                                    as f32,
                                source_name: sname_src,
                                convert_range: p
                                    .get("convertRange")
                                    .and_then(|v| v.as_bool())
                                    .unwrap_or(false),
                                source_min: p
                                    .get("sourceMin")
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0)
                                    as f32,
                                source_max: p
                                    .get("sourceMax")
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(1.0)
                                    as f32,
                                dest_min: p.get("destMin").and_then(|v| v.as_f64()).unwrap_or(0.0)
                                    as f32,
                                dest_max: p.get("destMax").and_then(|v| v.as_f64()).unwrap_or(1.0)
                                    as f32,
                            });
                        }
                    }
                }
                "VRCAnimatorLocomotionControl" => {
                    let enabled = btree
                        .get("m_Enabled")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true);
                    if enabled {
                        let disable = btree
                            .get("disableLocomotion")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        locos.insert(
                            key,
                            LocomotionEffect {
                                behaviour_path_id: b_pid,
                                disable_locomotion: disable,
                            },
                        );
                    }
                }
                "VRCAnimatorTrackingControl" => {
                    let enabled = btree
                        .get("m_Enabled")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true);
                    if enabled {
                        let fields = [
                            "trackingHead",
                            "trackingLeftHand",
                            "trackingRightHand",
                            "trackingHip",
                            "trackingLeftFoot",
                            "trackingRightFoot",
                        ];
                        let mut locked = 0usize;
                        let mut tracking = 0usize;
                        for f in fields {
                            match btree.get(f).and_then(|v| v.as_i64()).unwrap_or(0) {
                                2 => locked += 1,
                                1 => tracking += 1,
                                _ => {}
                            }
                        }
                        if locked > 0 || tracking > 0 {
                            tracks.insert(
                                key,
                                TrackingEffect {
                                    behaviour_path_id: b_pid,
                                    locked_channels: locked,
                                    tracking_channels: tracking,
                                },
                            );
                        }
                    }
                }
                "VRCAnimatorLayerControl" | "VRCPlayableLayerControl" => {
                    let enabled = btree
                        .get("m_Enabled")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true);
                    if enabled {
                        let layer =
                            btree.get("layer").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                        let gw = btree
                            .get("goalWeight")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0) as f32;
                        let playable = btree
                            .get("playable")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(-1) as i32;
                        layer_ctrls.entry(key).or_default().push(LayerControlEffect {
                            behaviour_path_id: b_pid,
                            playable,
                            target_layer: layer,
                            goal_weight: gw,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    (drivers, locos, tracks, layer_ctrls, param_names)
}

fn parse_controller_param_defaults(
    ctrl: &TtValue,
    tos: &HashMap<u32, String>,
) -> HashMap<String, (String, f32)> {
    let mut out = HashMap::new();
    let Some(values) = ctrl
        .get("m_Values")
        .and_then(|v| v.get("m_ValueArray"))
        .and_then(|v| v.as_array())
    else {
        return out;
    };
    let Some(defaults) = ctrl.get("m_DefaultValues") else {
        return out;
    };
    let floats = defaults
        .get("m_FloatValues")
        .and_then(|v| v.as_f32_vec())
        .unwrap_or_default();
    let ints: Vec<i32> = match defaults.get("m_IntValues").map(|v| v.unwrap_data()) {
        Some(TtValue::I32List(v)) => v.clone(),
        Some(TtValue::U32List(v)) => v.iter().map(|&x| x as i32).collect(),
        Some(TtValue::Array(arr)) => arr
            .iter()
            .filter_map(|x| x.as_i64().map(|n| n as i32))
            .collect(),
        _ => Vec::new(),
    };
    let bools: Vec<bool> = match defaults.get("m_BoolValues").map(|v| v.unwrap_data()) {
        Some(TtValue::Bytes(b)) => b.iter().map(|&x| x != 0).collect(),
        Some(TtValue::Array(arr)) => arr.iter().filter_map(|x| x.as_bool()).collect(),
        _ => Vec::new(),
    };

    let (mut fi, mut ii, mut bi) = (0usize, 0usize, 0usize);
    for rv in values {
        let v = rv.unwrap_data();
        let Some(vid) = v.get("m_ID").and_then(|x| x.as_u64()) else {
            continue;
        };
        let Some(vtype) = v.get("m_Type").and_then(|x| x.as_i64()) else {
            continue;
        };
        let (kind, def) = match vtype {
            1 => {
                let d = floats.get(fi).copied().unwrap_or(0.0);
                fi += 1;
                ("float", d)
            }
            3 => {
                let d = ints.get(ii).copied().unwrap_or(0) as f32;
                ii += 1;
                ("int", d)
            }
            4 | 9 => {
                let d = if bools.get(bi).copied().unwrap_or(false) {
                    1.0
                } else {
                    0.0
                };
                bi += 1;
                ("bool", d)
            }
            _ => continue,
        };
        let name = tos
            .get(&(vid as u32))
            .cloned()
            .unwrap_or_else(|| format!("hash_{vid}"));
        out.insert(name, (kind.to_string(), def));
    }
    out
}

fn expand_transition_with_selectors(
    rt: &TtValue,
    tos: &HashMap<u32, String>,
    state_idx_by_id: &HashMap<u32, usize>,
    state_count: usize,
    default_state: usize,
    selector_edges: &[Vec<StateTransition>],
    out: &mut Vec<StateTransition>,
) {
    let t = rt.unwrap_data();
    let Some(raw_dest) = t.get("m_DestinationState").and_then(|v| v.as_u64()) else {
        return;
    };
    let raw_dest = raw_dest as u32;
    let selector_count = selector_edges.len();

    let mut base_conds = Vec::new();
    if let Some(carr) = t.get("m_ConditionConstantArray").and_then(|v| v.as_array()) {
        for rc in carr {
            let c = rc.unwrap_data();
            let mode = c.get("m_ConditionMode").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let pid = c.get("m_EventID").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let thresh = c
                .get("m_EventThreshold")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0) as f32;
            let pname = tos
                .get(&pid)
                .cloned()
                .unwrap_or_else(|| format!("hash_{pid}"));
            base_conds.push(TransitionCond {
                mode,
                param_hash: pid,
                param_name: pname,
                threshold: thresh,
            });
        }
    }

    let has_exit_time = t
        .get("m_HasExitTime")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let exit_time = t.get("m_ExitTime").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let duration = t
        .get("m_TransitionDuration")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0) as f32;
    let can_self = t
        .get("m_CanTransitionToSelf")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    if let Some(&idx) = state_idx_by_id.get(&raw_dest) {
        out.push(StateTransition {
            dest_state: Some(idx),
            is_exit: false,
            has_exit_time,
            exit_time,
            duration,
            can_transition_to_self: can_self,
            conditions: base_conds,
        });
        return;
    }

    if raw_dest >= 30000 && selector_count > 0 && ((raw_dest - 30000) as usize) < selector_count {
        let sel_idx = (raw_dest - 30000) as usize;
        let forward = if !selector_edges[sel_idx].is_empty() {
            &selector_edges[sel_idx]
        } else if sel_idx == 1 && !selector_edges[0].is_empty() {

            &selector_edges[0]
        } else {
            &selector_edges[sel_idx]
        };
        if !forward.is_empty() {
            for f in forward {
                let mut merged = base_conds.clone();
                merged.extend(f.conditions.iter().cloned());
                out.push(StateTransition {
                    dest_state: f.dest_state,
                    is_exit: sel_idx <= 1,
                    has_exit_time,
                    exit_time,
                    duration,
                    can_transition_to_self: can_self,
                    conditions: merged,
                });
            }
            return;
        }

        out.push(StateTransition {
            dest_state: Some(default_state),
            is_exit: sel_idx <= 1,
            has_exit_time,
            exit_time,
            duration,
            can_transition_to_self: can_self,
            conditions: base_conds,
        });
        return;
    }

    let fallback_dest = if raw_dest >= 30000
        && selector_count == 0
        && ((raw_dest - 30000) as usize) < state_count
    {
        Some((raw_dest - 30000) as usize)
    } else if (raw_dest as usize) < state_count {
        Some(raw_dest as usize)
    } else {
        None
    };

    out.push(StateTransition {
        dest_state: fallback_dest,
        is_exit: false,
        has_exit_time,
        exit_time,
        duration,
        can_transition_to_self: can_self,
        conditions: base_conds,
    });
}

fn parse_state_clips_and_blends(
    state: &TtValue,
    tos: &HashMap<u32, String>,
) -> (Vec<usize>, Vec<BlendParamRead>) {
    let mut clips = Vec::new();
    let mut blend_reads = Vec::new();
    let Some(trees) = state
        .get("m_BlendTreeConstantArray")
        .and_then(|v| v.as_array())
    else {
        return (clips, blend_reads);
    };

    for rt in trees {
        let Some(nodes) = rt.get("m_NodeArray").and_then(|v| v.as_array()) else {
            continue;
        };
        for node_val in nodes {
            let node = node_val.unwrap_data();
            if let Some(cid) = node.get("m_ClipID").and_then(|v| v.as_i64()) {
                if cid >= 0 && (cid as u64) < u32::MAX as u64 {
                    let idx = cid as usize;
                    if !clips.contains(&idx) {
                        clips.push(idx);
                    }
                }
            }
            let btype = node.get("m_BlendType").and_then(|v| v.as_i64()).unwrap_or(-1);
            if btype == 4 {

                let child_indices = node
                    .get("m_ChildIndices")
                    .and_then(|v| v.as_u32_vec())
                    .unwrap_or_default();
                let event_ids = node
                    .get("m_BlendDirectData")
                    .and_then(|d| d.get("m_ChildBlendEventIDArray"))
                    .and_then(|v| v.as_u32_vec())
                    .unwrap_or_default();
                for (&ch_idx, &ev_id) in child_indices.iter().zip(event_ids.iter()) {
                    if ev_id == 0 || ev_id == u32::MAX {
                        continue;
                    }
                    let cid = nodes
                        .get(ch_idx as usize)
                        .and_then(|cn| cn.get("m_ClipID"))
                        .and_then(|v| v.as_i64())
                        .filter(|&c| c >= 0 && (c as u64) < u32::MAX as u64)
                        .unwrap_or(0) as usize;
                    let pname = tos
                        .get(&ev_id)
                        .cloned()
                        .unwrap_or_else(|| format!("hash_{ev_id}"));
                    blend_reads.push(BlendParamRead {
                        param_hash: ev_id,
                        param_name: pname,
                        threshold: None,
                        clip_index: cid,
                    });
                }
            } else {

                for field in ["m_BlendEventID", "m_BlendEventYID"] {
                    let ev_id = node
                        .get(field)
                        .and_then(|v| v.as_u64())
                        .unwrap_or(u64::MAX) as u32;
                    if ev_id != 0 && ev_id != u32::MAX {
                        let pname = tos
                            .get(&ev_id)
                            .cloned()
                            .unwrap_or_else(|| format!("hash_{ev_id}"));
                        if btype == 0 && field == "m_BlendEventID" {
                            let child_indices = node
                                .get("m_ChildIndices")
                                .and_then(|v| v.as_u32_vec())
                                .unwrap_or_default();
                            let thresholds = node
                                .get("m_Blend1dData")
                                .and_then(|d| d.get("m_ChildThresholdArray"))
                                .and_then(|v| v.as_f32_vec())
                                .unwrap_or_default();
                            if !thresholds.is_empty() && child_indices.len() == thresholds.len() {
                                for (&ch_idx, &th) in child_indices.iter().zip(thresholds.iter()) {
                                    let cid = nodes
                                        .get(ch_idx as usize)
                                        .and_then(|cn| cn.get("m_ClipID"))
                                        .and_then(|v| v.as_i64())
                                        .filter(|&c| c >= 0 && (c as u64) < u32::MAX as u64)
                                        .unwrap_or(0) as usize;
                                    blend_reads.push(BlendParamRead {
                                        param_hash: ev_id,
                                        param_name: pname.clone(),
                                        threshold: Some(th),
                                        clip_index: cid,
                                    });
                                }
                                continue;
                            }
                        }
                        blend_reads.push(BlendParamRead {
                            param_hash: ev_id,
                            param_name: pname,
                            threshold: None,
                            clip_index: 0,
                        });
                    }
                }
            }
        }
    }
    (clips, blend_reads)
}

fn parse_animation_clip(
    clip_path_id: i64,
    tree: &TtValue,
    tos: &HashMap<u32, String>,
    hierarchy: &HashMap<u32, Vec<HierarchyNode>>,
    blendshape_hashes: &HashMap<u32, String>,
    mat_float_hashes: &HashMap<u32, String>,
) -> Vec<AnimCurveWrite> {
    let mut out = Vec::new();
    let clip_name = tree.get("m_Name").and_then(|v| v.as_str()).unwrap_or_default();
    let Some(bc) = tree.get("m_ClipBindingConstant") else {
        return out;
    };
    let Some(bindings) = bc.get("genericBindings").and_then(|v| v.as_array()) else {
        return out;
    };
    if bindings.is_empty() {
        return out;
    }

    let Some(muscle) = tree.get("m_MuscleClip") else {
        return out;
    };
    let clip_start_time = muscle
        .get("m_StartTime")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0) as f32;
    let clip_stop_time = muscle
        .get("m_StopTime")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0) as f32;
    let Some(mut clip) = muscle.get("m_Clip") else {
        return out;
    };
    if clip.get("m_ConstantClip").is_none() {
        if let Some(nested) = clip.get("data") {
            clip = nested;
        }
    }

    let streamed = clip.get("m_StreamedClip");
    let dense = clip.get("m_DenseClip");
    let constant = clip.get("m_ConstantClip");

    let streamed_count = streamed
        .and_then(|s| s.get("curveCount"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    let dense_count = dense
        .and_then(|d| d.get("m_CurveCount"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;

    let mut curve_values: HashMap<usize, (f32, f32)> = HashMap::new();
    let mut curve_samples: HashMap<usize, Vec<f32>> = HashMap::new();
    let mut curve_cubics: HashMap<usize, Vec<[f32; 5]>> = HashMap::new();
    if streamed_count > 0 {
        if let Some(words) = streamed
            .and_then(|s| s.get("data"))
            .and_then(|v| v.as_u32_vec())
        {
            let mut pos = 0usize;
            while pos + 2 <= words.len() {
                let time = f32::from_bits(words[pos]);
                let key_count = words[pos + 1] as usize;
                pos += 2;
                if !time.is_finite() {
                    break;
                }
                if pos + key_count * 5 > words.len() {
                    break;
                }
                for _ in 0..key_count {
                    let c_idx = words[pos] as usize;
                    let a = f32::from_bits(words[pos + 1]);
                    let b_coef = f32::from_bits(words[pos + 2]);
                    let c_coef = f32::from_bits(words[pos + 3]);
                    let val = f32::from_bits(words[pos + 4]);
                    pos += 5;
                    if c_idx < streamed_count && val.is_finite() {
                        curve_values
                            .entry(c_idx)
                            .and_modify(|(_, last)| *last = val)
                            .or_insert((val, val));
                        let svec = curve_samples.entry(c_idx).or_default();
                        if svec.len() < 64
                            && svec.last().map(|p| (p - val).abs() > 1e-4).unwrap_or(true)
                        {
                            svec.push(val);
                        }
                        if time.abs() <= 1e6 {
                            let kvec = curve_cubics.entry(c_idx).or_default();
                            if kvec.len() < 512 {
                                kvec.push([
                                    time,
                                    if a.is_finite() { a } else { 0.0 },
                                    if b_coef.is_finite() { b_coef } else { 0.0 },
                                    if c_coef.is_finite() { c_coef } else { 0.0 },
                                    val,
                                ]);
                            }
                        }
                    }
                }
            }
        }
    }

    if dense_count > 0 {
        if let Some(d) = dense {
            let frame_count = d
                .get("m_FrameCount")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize;
            if let Some(samples) = d.get("m_SampleArray").and_then(|v| v.as_f32_vec()) {
                if frame_count > 0 && samples.len() >= frame_count * dense_count {
                    for c in 0..dense_count {
                        let v0 = samples[c];
                        let v1 = samples[(frame_count - 1) * dense_count + c];
                        if v0.is_finite() && v1.is_finite() {
                            let idx = streamed_count + c;
                            curve_values.insert(idx, (v0, v1));
                            let mut svec = Vec::with_capacity(8);
                            let step = (frame_count / 7).max(1);
                            let mut f = 0usize;
                            while f < frame_count && svec.len() < 8 {
                                let sv = samples[f * dense_count + c];
                                if sv.is_finite()
                                    && svec.last().map(|p| (p - sv).abs() > 1e-4).unwrap_or(true)
                                {
                                    svec.push(sv);
                                }
                                f += step;
                            }
                            if svec.last().map(|p| (p - v1).abs() > 1e-4).unwrap_or(true) {
                                svec.push(v1);
                            }
                            curve_samples.insert(idx, svec);
                        }
                    }
                }
            }
        }
    }

    if let Some(cvals) = constant
        .and_then(|c| c.get("data"))
        .and_then(|v| v.as_f32_vec())
    {
        let base = streamed_count + dense_count;
        for (i, &val) in cvals.iter().enumerate() {
            if val.is_finite() {
                curve_values.insert(base + i, (val, val));
            }
        }
    }

    let hash_is_active = unity_crc32("m_IsActive");
    let hash_enabled = unity_crc32("m_Enabled");
    let hash_scale = unity_crc32("m_LocalScale");

    let mut curve_cursor = 0usize;
    for rb in bindings {
        let b = rb.unwrap_data();
        let path_hash = b.get("path").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let attr_hash = b.get("attribute").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let type_id = b.get("typeID").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let custom_type = b.get("customType").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let is_pptr = b.get("isPPtrCurve").and_then(|v| v.as_u64()).unwrap_or(0) != 0;

        let width = if is_pptr {
            1
        } else if type_id == 4 {

            match attr_hash {
                2 => 4,
                1 | 3 | 4 => 3,
                _ if attr_hash == hash_scale => 3,
                _ => 1,
            }
        } else {
            1
        };

        if !is_pptr {
            if let Some(&(v_first, v_last)) = curve_values.get(&curve_cursor) {
                let resolved_path = hierarchy
                    .get(&path_hash)
                    .and_then(|nodes| nodes.first())
                    .map(|n| n.rel_path.clone())
                    .or_else(|| tos.get(&path_hash).cloned())
                    .unwrap_or_default();

                let attr_name = if attr_hash == hash_is_active {
                    "m_IsActive".to_string()
                } else if attr_hash == hash_enabled {
                    "m_Enabled".to_string()
                } else if type_id == 4 && (attr_hash == 3 || attr_hash == hash_scale) {
                    "m_LocalScale".to_string()
                } else if custom_type == 20 {
                    blendshape_hashes
                        .get(&attr_hash)
                        .cloned()
                        .unwrap_or_else(|| format!("blendShape#{attr_hash:08X}"))
                } else if custom_type == 22 {
                    mat_float_hashes
                        .get(&attr_hash)
                        .cloned()
                        .unwrap_or_else(|| format!("material#{attr_hash:08X}"))
                } else {
                    tos.get(&attr_hash)
                        .cloned()
                        .unwrap_or_else(|| format!("attr#{attr_hash:08X}"))
                };

                let (sample_values, cubic_keys) = if path_hash == 0 && type_id == 95 {
                    let sv = curve_samples
                        .get(&curve_cursor)
                        .cloned()
                        .unwrap_or_else(|| {
                            if (v_first - v_last).abs() > 1e-4 {
                                vec![v_first, 0.5 * (v_first + v_last), v_last]
                            } else {
                                vec![v_first]
                            }
                        });
                    let ck = curve_cubics.get(&curve_cursor).cloned().unwrap_or_default();
                    (sv, ck)
                } else {
                    (Vec::new(), Vec::new())
                };

                out.push(AnimCurveWrite {
                    clip_path_id,
                    clip_name: clip_name.clone(),
                    path_hash,
                    resolved_path,
                    attribute_hash: attr_hash,
                    attribute_name: attr_name,
                    type_id,
                    custom_type,
                    first_value: v_first,
                    last_value: v_last,
                    sample_values,
                    clip_start_time,
                    clip_stop_time,
                    cubic_keys,
                });
            }
        }
        curve_cursor += width;
    }

    out
}
