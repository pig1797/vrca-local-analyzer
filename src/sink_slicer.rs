use crate::vrca_model::{
    AvatarBundleModel, ControllerMachine, ControllerState, HierarchyNode, ParamDriverOp,
    ParsedController,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SinkKind {
    LocomotionLock,
    TrackingLock,
    BlockerCage,
    HiddenBodyOrOutfit,
    GateLatchMachine,
}

impl SinkKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            SinkKind::LocomotionLock => "锁定移动 (LocomotionControl)",
            SinkKind::TrackingLock => "姿态/追踪锁死 (TrackingControl)",
            SinkKind::BlockerCage => "视野遮挡罩 / 警告盒 (Blocker Mesh)",
            SinkKind::HiddenBodyOrOutfit => "隐藏素体 / 核心服装 (Hidden Mesh)",
            SinkKind::GateLatchMachine => "密码门禁总闸状态机 (Gate Latch)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockSink {
    pub sink_id: String,
    pub kind: SinkKind,
    pub kind_label: String,
    pub controller_path_id: i64,
    pub controller_name: String,
    pub playable_slot: String,
    pub machine_index: usize,
    pub layer_name: String,
    pub locked_state: usize,
    pub locked_state_name: String,
    pub unlock_state: usize,
    pub unlock_state_name: String,
    pub affected_objects: Vec<String>,
    pub affected_game_object_ids: Vec<i64>,
    pub total_vertices: u32,
    pub gate_summary: String,
    pub confidence: String,
    pub default_selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuButtonBinding {
    pub menu_path_id: i64,
    pub menu_name: String,
    pub breadcrumb: Vec<String>,
    pub control_index: usize,
    pub label: String,
    pub control_type: i32,
    pub parameter: String,
    pub value: f32,
}

#[derive(Debug, Clone)]
pub struct BackwardSlice {
    pub selected_sinks: Vec<LockSink>,

    pub sliced_machines: Vec<(usize, usize)>,
    pub relevant_params: HashSet<String>,
    pub menu_bindings: Vec<MenuButtonBinding>,
    pub contact_guards: Vec<ContactGuardNote>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContactGuardNote {
    pub parameter: String,
    pub game_object_name: String,
    pub receiver_type: i32,
    pub allow_self: bool,
    pub allow_others: bool,
    pub tags: Vec<String>,
    pub note: String,
}

pub fn collect_menu_bindings(model: &AvatarBundleModel) -> Vec<MenuButtonBinding> {
    let mut bindings = Vec::new();
    let mut visited_menus = HashSet::new();
    let mut queue: VecDeque<(i64, Vec<String>)> = VecDeque::new();

    if !model.root_menu_ids.is_empty() {
        for &rid in &model.root_menu_ids {
            if model.menus.contains_key(&rid) {
                queue.push_back((rid, Vec::new()));
            }
        }
    }
    if queue.is_empty() {
        let mut ids: Vec<i64> = model.menus.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            queue.push_back((id, Vec::new()));
        }
    }

    while let Some((mid, crumb)) = queue.pop_front() {
        if !visited_menus.insert(mid) {
            continue;
        }
        let Some(menu) = model.menus.get(&mid) else {
            continue;
        };
        for (c_idx, ctl) in menu.controls.iter().enumerate() {
            let clean_label = strip_rich_text(&ctl.name);
            if ctl.submenu_id != 0 {
                let step_name = if !clean_label.is_empty() {
                    clean_label.clone()
                } else {
                    model
                        .menus
                        .get(&ctl.submenu_id)
                        .map(|m| strip_rich_text(&m.name))
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| format!("子菜单#{}", c_idx + 1))
                };
                let mut next_crumb = crumb.clone();
                next_crumb.push(step_name);
                queue.push_back((ctl.submenu_id, next_crumb));
            }
            if !ctl.parameter.is_empty() && ctl.control_type != 103 {
                bindings.push(MenuButtonBinding {
                    menu_path_id: mid,
                    menu_name: menu.name.clone(),
                    breadcrumb: crumb.clone(),
                    control_index: c_idx,
                    label: clean_label,
                    control_type: ctl.control_type,
                    parameter: ctl.parameter.clone(),
                    value: ctl.value,
                });
            }
            for sp in &ctl.sub_parameters {
                if !sp.is_empty() {
                    bindings.push(MenuButtonBinding {
                        menu_path_id: mid,
                        menu_name: menu.name.clone(),
                        breadcrumb: crumb.clone(),
                        control_index: c_idx,
                        label: strip_rich_text(&ctl.name),
                        control_type: ctl.control_type,
                        parameter: sp.clone(),
                        value: 0.5,
                    });
                }
            }
        }
    }
    bindings
}

pub fn strip_rich_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        if ch == '<' {
            in_tag = true;
            continue;
        }
        if in_tag {
            if ch == '>' {
                in_tag = false;
            }
            continue;
        }
        if !ch.is_control() {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

pub fn sanitize_ui_label(raw: &str, fallback: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    let mut prev_sep = false;
    for ch in raw.chars() {
        let code = ch as u32;
        let is_junk = ch.is_control()
            || ch.is_whitespace() && ch != ' '
            || (0x2000..=0x200F).contains(&code)
            || (0x202A..=0x202F).contains(&code)
            || (0x205F..=0x206F).contains(&code)
            || code == 0xFEFF
            || (0xE000..=0xF8FF).contains(&code)
            || code >= 0xF0000
            || (0x0300..=0x036F).contains(&code)
            || (0x0483..=0x0489).contains(&code)
            || (0x1DC0..=0x1DFF).contains(&code)
            || (0x20D0..=0x20FF).contains(&code)
            || (0xFE20..=0xFE2F).contains(&code);
        if is_junk {
            continue;
        }
        if ch == '.' || ch == ' ' || ch == '_' {
            if !prev_sep && !cleaned.is_empty() {
                cleaned.push(ch);
                prev_sep = true;
            }
        } else {
            cleaned.push(ch);
            prev_sep = false;
        }
    }
    let trimmed = cleaned.trim_matches(|c: char| c == '.' || c == ' ' || c == '_');
    if trimmed.is_empty() {
        return fallback.to_string();
    }
    if trimmed.chars().count() > 42 {
        let head: String = trimmed.chars().take(40).collect();
        format!("{head}…")
    } else {
        trimmed.to_string()
    }
}

pub fn builtin_vrc_runtime_default(name: &str) -> Option<f32> {
    match name {
        "IsLocal" => Some(1.0),
        "AvatarVersion" => Some(3.0),
        "Grounded" => Some(1.0),
        "Upright" => Some(1.0),
        "TrackingType" => Some(3.0),
        "IsAnimatorEnabled" => Some(1.0),
        "ScaleFactor" => Some(1.0),
        "ScaleFactorInverse" => Some(1.0),
        _ => None,
    }
}

pub fn is_builtin_vrc_param(name: &str) -> bool {
    if name.starts_with("Go/") || name.starts_with("GGL/") {
        return true;
    }
    matches!(
        name,
        "IsLocal"
            | "Viseme"
            | "Voice"
            | "GestureLeft"
            | "GestureRight"
            | "GestureLeftWeight"
            | "GestureRightWeight"
            | "AngularY"
            | "VelocityX"
            | "VelocityY"
            | "VelocityZ"
            | "VelocityMagnitude"
            | "Upright"
            | "Grounded"
            | "Seated"
            | "AFK"
            | "TrackingType"
            | "VRMode"
            | "MuteSelf"
            | "InStation"
            | "Earmuffs"
            | "IsOnFriendsList"
            | "AvatarVersion"
            | "IsAnimatorEnabled"
            | "ScaleModified"
            | "ScaleFactor"
            | "ScaleFactorInverse"
            | "EyeHeightAsMeters"
            | "EyeHeightAsPercent"
            | "VRCEmote"
            | "VRCFaceBlendH"
            | "VRCFaceBlendV"
    )
}

pub fn eval_condition_scalar(mode: i32, val: f32, threshold: f32) -> bool {
    match mode {
        1 => val > 0.5,
        2 => val <= 0.5,
        3 => val > threshold,
        4 => val < threshold,
        6 => (val - threshold).abs() < 1e-4,
        7 => (val - threshold).abs() >= 1e-4,
        _ => false,
    }
}

fn is_bulk_preset_copier_state(st: &ControllerState) -> bool {
    if st.driver_ops.len() <= 24 {
        return false;
    }
    let copy_count = st.driver_ops.iter().filter(|op| op.op_type == 3).count();
    copy_count > 20 && copy_count * 5 >= st.driver_ops.len() * 4
}

fn is_interaction_sensor_param(
    name: &str,
    contact_params: &HashSet<String>,
    physbone_params: &HashSet<String>,
) -> bool {
    if contact_params.contains(name) || physbone_params.contains(name) {
        return true;
    }
    if name.ends_with("_IsGrabbed")
        || name.ends_with("_IsPosed")
        || name.ends_with("_Angle")
        || name.ends_with("_Stretch")
        || name.ends_with("_Squish")
    {
        return true;
    }
    let nl = name.to_ascii_lowercase();
    nl.starts_with("ft/")
        || nl.starts_with("vrcft/")
        || nl.starts_with("oscm/")
        || nl.starts_with("pcs/contact/")
        || nl.starts_with("pcs/output/")
        || nl.starts_with("sps/")
}

#[derive(Debug, Clone)]
pub struct MachineStartupTrace {
    pub final_state: usize,
    pub visited_states: Vec<usize>,
    pub latched_loco_disable: Option<(usize, bool)>,
    pub latched_track_lock: Option<(usize, usize, usize)>,
    pub effective_weight: f32,
    pub executed_random_ops: usize,
}

#[derive(Debug, Clone)]
pub struct AvatarStartupState {
    pub params: HashMap<String, f32>,
    pub machines: HashMap<(usize, usize), MachineStartupTrace>,
}

fn apply_startup_driver_ops(ops: &[ParamDriverOp], params: &mut HashMap<String, f32>) -> usize {
    let mut rand_cnt = 0usize;
    for op in ops {
        if op.dest_name.is_empty() {
            continue;
        }
        match op.op_type {
            0 => {
                params.insert(op.dest_name.clone(), op.value);
            }
            1 => {
                let cur = params.get(&op.dest_name).copied().unwrap_or(0.0);
                params.insert(op.dest_name.clone(), cur + op.value);
            }
            2 => {
                rand_cnt += 1;

                let h = crate::vrca_model::unity_crc32(&op.dest_name);
                let frac = (h & 0xFFFF) as f32 / 65535.0;
                let lo = if op.dest_max > op.dest_min {
                    op.dest_min
                } else {
                    0.0
                };
                let hi = if op.dest_max > op.dest_min {
                    op.dest_max
                } else if op.value > 0.0 {
                    op.value
                } else {
                    1.0
                };
                let sample = if (hi - 1.0).abs() < 1e-4 && lo.abs() < 1e-4 {
                    if (h & 1) != 0 { 1.0 } else { 0.0 }
                } else {
                    lo + frac * (hi - lo)
                };
                params.insert(op.dest_name.clone(), sample);
            }
            3 => {
                let src = params.get(&op.source_name).copied().unwrap_or(0.0);
                let mapped = if op.convert_range && (op.source_max - op.source_min).abs() > 1e-6 {
                    let t = (src - op.source_min) / (op.source_max - op.source_min);
                    op.dest_min + t * (op.dest_max - op.dest_min)
                } else {
                    src
                };
                params.insert(op.dest_name.clone(), mapped);
            }
            _ => {}
        }
    }
    rand_cnt
}

fn apply_startup_aap_writes(st: &ControllerState, weight: f32, params: &mut HashMap<String, f32>) {
    if weight <= 0.01 {
        return;
    }
    for w in &st.anim_writes {
        if w.path_hash == 0 && w.type_id == 95 && !w.attribute_name.starts_with("attr#") {
            params.insert(w.attribute_name.clone(), w.last_value);
        }
    }
}

fn playable_code_matches_slot(playable: i32, slot: &str) -> bool {
    match playable {
        0 => slot == "Base",
        1 => slot == "Additive",
        2 => slot == "Gesture",
        3 => slot == "Action",
        4 => slot == "FX",
        _ => true,
    }
}

pub fn simulate_avatar_startup(model: &AvatarBundleModel) -> AvatarStartupState {
    let mut params: HashMap<String, f32> = HashMap::new();

    for ctrl in &model.controllers {
        if !ctrl.is_active_playable {
            continue;
        }
        for (k, (_, v)) in &ctrl.param_defaults {
            params.entry(k.clone()).or_insert(*v);
        }
    }

    for ep in &model.expr_params {
        params.insert(ep.name.clone(), ep.default_value);
    }

    for (k, v) in [
        ("IsLocal", 1.0f32),
        ("AvatarVersion", 3.0),
        ("Grounded", 1.0),
        ("Upright", 1.0),
        ("TrackingType", 3.0),
        ("IsAnimatorEnabled", 1.0),
        ("ScaleFactor", 1.0),
        ("ScaleFactorInverse", 1.0),
        ("VRMode", 0.0),
        ("Seated", 0.0),
        ("InStation", 0.0),
        ("AFK", 0.0),
        ("GestureLeft", 0.0),
        ("GestureRight", 0.0),
    ] {
        params.insert(k.to_string(), v);
    }

    let mut traces: HashMap<(usize, usize), MachineStartupTrace> = HashMap::new();
    let mut active_coords: Vec<(usize, usize)> = Vec::new();

    for (c_idx, ctrl) in model.controllers.iter().enumerate() {
        if !ctrl.is_active_playable {
            continue;
        }
        for m in &ctrl.machines {
            if m.states.is_empty() {
                continue;
            }
            let init_s = m.default_state.min(m.states.len() - 1);
            let mut tr = MachineStartupTrace {
                final_state: init_s,
                visited_states: vec![init_s],
                latched_loco_disable: None,
                latched_track_lock: None,
                effective_weight: if m.layer_index == Some(0) && m.default_weight == 0.0 {
                    1.0
                } else {
                    m.default_weight
                },
                executed_random_ops: 0,
            };
            let st0 = &m.states[init_s];
            if let Some(loco) = &st0.locomotion {
                tr.latched_loco_disable = Some((init_s, loco.disable_locomotion));
            }
            if let Some(trk) = &st0.tracking {
                tr.latched_track_lock = Some((init_s, trk.locked_channels, trk.tracking_channels));
            }
            tr.executed_random_ops += apply_startup_driver_ops(&st0.driver_ops, &mut params);
            apply_startup_aap_writes(st0, tr.effective_weight, &mut params);
            traces.insert((c_idx, m.machine_index), tr);
            active_coords.push((c_idx, m.machine_index));
        }
    }

    let apply_layer_ctrls =
        |c_idx: usize, st: &ControllerState, traces: &mut HashMap<(usize, usize), MachineStartupTrace>| {
            for lc in &st.layer_controls {
                for (tc_idx, tctrl) in model.controllers.iter().enumerate() {
                    if !tctrl.is_active_playable {
                        continue;
                    }
                    let match_ctrl = if lc.playable < 0 {
                        tc_idx == c_idx
                    } else {
                        playable_code_matches_slot(lc.playable, &tctrl.playable_slot)
                    };
                    if match_ctrl {
                        for tm in &tctrl.machines {
                            if tm.layer_index == Some(lc.target_layer) {
                                if let Some(ttr) = traces.get_mut(&(tc_idx, tm.machine_index)) {
                                    ttr.effective_weight = lc.goal_weight;
                                }
                            }
                        }
                    }
                }
            }
        };

    for &(c_idx, m_idx) in &active_coords {
        let cur_s = traces[&(c_idx, m_idx)].final_state;
        let st = &model.controllers[c_idx].machines[m_idx].states[cur_s];
        apply_layer_ctrls(c_idx, st, &mut traces);
    }

    for tick in 0..24usize {
        let mut any_changed = false;
        let allow_exit_time = tick >= 1;
        for &(c_idx, m_idx) in &active_coords {
            let m = &model.controllers[c_idx].machines[m_idx];
            let cur_s = traces[&(c_idx, m_idx)].final_state;
            let st = &m.states[cur_s];

            let mut next_state: Option<usize> = None;

            for atr in &m.any_transitions {
                let Some(dst) = atr.dest_state else { continue };
                if dst >= m.states.len() || (dst == cur_s && !atr.can_transition_to_self) {
                    continue;
                }
                if dst == cur_s {
                    continue;
                }
                if !atr.conditions.is_empty()
                    && atr.conditions.iter().all(|c| {
                        c.mode == 5
                            || eval_condition_scalar(
                                c.mode,
                                params.get(&c.param_name).copied().unwrap_or(0.0),
                                c.threshold,
                            )
                    })
                {
                    next_state = Some(dst);
                    break;
                }
            }

            if next_state.is_none() {
                for tr in &st.transitions {
                    let Some(dst) = tr.dest_state else { continue };
                    if dst >= m.states.len() || dst == cur_s {
                        continue;
                    }
                    if tr.has_exit_time && !allow_exit_time {
                        continue;
                    }

                    if tr.has_exit_time && tr.exit_time > 2.5 {
                        continue;
                    }
                    let conds_ok = tr.conditions.iter().all(|c| {
                        c.mode == 5
                            || eval_condition_scalar(
                                c.mode,
                                params.get(&c.param_name).copied().unwrap_or(0.0),
                                c.threshold,
                            )
                    });
                    if conds_ok {
                        next_state = Some(dst);
                        break;
                    }
                }
            }

            if let Some(dst) = next_state {
                any_changed = true;
                let dst_st = &m.states[dst];
                let w = {
                    let tr_entry = traces.get_mut(&(c_idx, m_idx)).unwrap();
                    tr_entry.final_state = dst;
                    if !tr_entry.visited_states.contains(&dst) {
                        tr_entry.visited_states.push(dst);
                    }
                    if let Some(loco) = &dst_st.locomotion {
                        tr_entry.latched_loco_disable = Some((dst, loco.disable_locomotion));
                    }
                    if let Some(trk) = &dst_st.tracking {
                        tr_entry.latched_track_lock =
                            Some((dst, trk.locked_channels, trk.tracking_channels));
                    }
                    tr_entry.executed_random_ops +=
                        apply_startup_driver_ops(&dst_st.driver_ops, &mut params);
                    tr_entry.effective_weight
                };
                apply_startup_aap_writes(dst_st, w, &mut params);
                apply_layer_ctrls(c_idx, dst_st, &mut traces);
            }
        }
        if !any_changed && allow_exit_time {
            break;
        }
    }

    AvatarStartupState {
        params,
        machines: traces,
    }
}

fn is_sync_multiplexer_or_ma_proxy(m: &ControllerMachine) -> bool {
    let lname = m.layer_name.to_ascii_lowercase();
    if lname.starts_with("ma responsive")
        || lname.contains("activeselfproxy")
        || lname.contains("5bit")
    {
        return true;
    }

    let mut has_obj_write = false;
    let mut all_proxy = true;
    for st in &m.states {
        for w in &st.anim_writes {
            if w.path_hash != 0 {
                has_obj_write = true;
                let rp = w.resolved_path.to_ascii_lowercase();
                if !rp.contains("__ma/activeselfproxy")
                    && !rp.contains("5bit_")
                    && !rp.contains("5bit ")
                {
                    all_proxy = false;
                    break;
                }
            }
        }
    }
    if has_obj_write && all_proxy {
        return true;
    }

    if m.states
        .iter()
        .all(|s| s.locomotion.is_none() && s.tracking.is_none())
    {
        for hub_trs in [
            m.any_transitions.as_slice(),
            m.states
                .first()
                .map(|s| s.transitions.as_slice())
                .unwrap_or(&[]),
        ] {
            if hub_trs.len() >= 8 {
                let mut cond_params: HashSet<&str> = HashSet::new();
                let mut all_bool_decode = true;
                for tr in hub_trs {
                    if tr.conditions.len() < 3 {
                        all_bool_decode = false;
                        break;
                    }
                    for c in &tr.conditions {
                        if c.mode != 1 && c.mode != 2 {
                            all_bool_decode = false;
                            break;
                        }
                        cond_params.insert(c.param_name.as_str());
                    }
                }
                if all_bool_decode && (3..=6).contains(&cond_params.len()) {
                    return true;
                }
            }
        }
    }
    false
}

fn detect_random_otp_clone_lock(
    ctrl: &ParsedController,
    m: &ControllerMachine,
    trace: &MachineStartupTrace,
    model: &AvatarBundleModel,
    subtree_verts: &HashMap<u32, u32>,
) -> Option<LockSink> {
    if trace.executed_random_ops < 8 && !m.layer_name.to_ascii_lowercase().contains("limited clone")
    {
        return None;
    }

    let cur_st = &m.states[trace.final_state];
    let cur_pols = index_state_object_polarities(cur_st);
    let cur_enables_body = cur_pols.iter().any(|(&ph, &vis)| {
        vis && subtree_verts.get(&ph).copied().unwrap_or(0) >= 5_000
    });
    if cur_enables_body && cur_st.transitions.is_empty() {
        return None;
    }

    let mut best_unlock: Option<(usize, u32, Vec<String>, Vec<i64>)> = None;
    for u_st in &m.states {
        if u_st.index == trace.final_state {
            continue;
        }
        let pols = index_state_object_polarities(u_st);
        let mut v_sum = 0u32;
        let mut names = Vec::new();
        let mut gids = Vec::new();
        for (&ph, &vis) in &pols {
            if vis && !cur_pols.get(&ph).copied().unwrap_or(true) {
                let v = subtree_verts.get(&ph).copied().unwrap_or(0);
                v_sum = v_sum.saturating_add(v);
                if let Some(node) = model.hierarchy.get(&ph).and_then(|ns| ns.first()) {
                    if names.len() < 8 {
                        names.push(node.rel_path.clone());
                    }
                    if node.game_object_id != 0 {
                        gids.push(node.game_object_id);
                    }
                }
            }
        }
        if v_sum < 4_000 {
            continue;
        }
        let zero_out_bonus = if u_st.transitions.is_empty() {
            100_000_000u32
        } else {
            0
        };
        let score = v_sum.saturating_add(zero_out_bonus);
        if best_unlock
            .as_ref()
            .map(|prev| score > prev.1)
            .unwrap_or(true)
        {
            best_unlock = Some((u_st.index, score, names, gids));
        }
    }

    let (u_idx, raw_score, names, gids) = best_unlock?;
    let real_verts = raw_score % 100_000_000;
    let lock_st = m.default_state.min(m.states.len() - 1);
    Some(LockSink {
        sink_id: format!("otp_{}_{}_{}", ctrl.path_id, m.machine_index, u_idx),
        kind: SinkKind::HiddenBodyOrOutfit,
        kind_label: SinkKind::HiddenBodyOrOutfit.label_zh().to_string(),
        controller_path_id: ctrl.path_id,
        controller_name: ctrl.name.clone(),
        playable_slot: ctrl.playable_slot.clone(),
        machine_index: m.machine_index,
        layer_name: m.layer_name.clone(),
        locked_state: lock_st,
        locked_state_name: m.states[lock_st].name.clone(),
        unlock_state: u_idx,
        unlock_state_name: m.states[u_idx].name.clone(),
        affected_objects: names,
        affected_game_object_ids: gids,
        total_vertices: real_verts,
        gate_summary: format!(
            "外部 OSC 随机挑战防克隆锁 ({} 项随机密钥位，支持一键外科去锁)",
            trace.executed_random_ops.max(1)
        ),
        confidence: "high".to_string(),
        default_selected: true,
    })
}

struct GateComplexity {
    is_lock_gated: bool,
    is_high_confidence: bool,
    is_cogated_outfit: bool,
    keypad_params_used: usize,
    menu_toggles_used: usize,
    summary: String,
}

#[allow(clippy::too_many_arguments)]
fn evaluate_gate_complexity(
    model: &AvatarBundleModel,
    machine: &ControllerMachine,
    locked_state: usize,
    unlock_state: usize,
    direct_toggle_params: &HashSet<String>,
    param_button_counts: &HashMap<String, usize>,
    driver_written_params: &HashMap<String, usize>,
    aap_written_params: &HashSet<String>,
    contact_params: &HashSet<String>,
) -> GateComplexity {
    let mut dist: HashMap<usize, (usize, HashSet<String>, bool)> = HashMap::new();
    let mut q = VecDeque::new();

    dist.insert(locked_state, (0, HashSet::new(), false));
    q.push_back(locked_state);
    let locked_is_deadend = machine
        .states
        .get(locked_state)
        .map(|st| st.transitions.is_empty())
        .unwrap_or(false);
    if locked_is_deadend && machine.default_state < machine.states.len() && machine.default_state != locked_state {
        dist.insert(machine.default_state, (0, HashSet::new(), false));
        q.push_back(machine.default_state);
    }

    for tr in &machine.any_transitions {
        if let Some(dst) = tr.dest_state {
            let mut params = HashSet::new();
            let mut narrow = false;
            collect_cond_features(&tr.conditions, &mut params, &mut narrow);
            if !params.is_empty() {
                dist.entry(dst).or_insert((1, params, narrow));
                q.push_back(dst);
            }
        }
    }

    while let Some(cur) = q.pop_front() {
        if cur == unlock_state {
            break;
        }
        let (d, cur_params, cur_narrow) = dist[&cur].clone();
        if d >= 32 {
            continue;
        }
        if let Some(st) = machine.states.get(cur) {
            for tr in &st.transitions {
                let Some(dst) = tr.dest_state else { continue };
                if dst == cur || dist.contains_key(&dst) {
                    continue;
                }
                let mut next_params = cur_params.clone();
                let mut next_narrow = cur_narrow;
                collect_cond_features(&tr.conditions, &mut next_params, &mut next_narrow);
                dist.insert(dst, (d + 1, next_params, next_narrow));
                q.push_back(dst);
            }
        }
    }

    let Some((steps, guard_params, has_narrow_float)) = dist.get(&unlock_state) else {
        return GateComplexity {
            is_lock_gated: false,
            is_high_confidence: false,
            is_cogated_outfit: false,
            keypad_params_used: 0,
            menu_toggles_used: 0,
            summary: "无可达条件边".to_string(),
        };
    };

    if guard_params.is_empty() {
        return GateComplexity {
            is_lock_gated: false,
            is_high_confidence: false,
            is_cogated_outfit: false,
            keypad_params_used: 0,
            menu_toggles_used: 0,
            summary: "无用户参数门禁自动过渡".to_string(),
        };
    }

    let all_sensor_or_gesture = guard_params.iter().all(|p| {
        is_interaction_sensor_param(p, contact_params, &model.physbone_params)
            || p == "GestureLeft"
            || p == "GestureRight"
    });
    if all_sensor_or_gesture {
        return GateComplexity {
            is_lock_gated: false,
            is_high_confidence: false,
            is_cogated_outfit: false,
            keypad_params_used: 0,
            menu_toggles_used: 0,
            summary: "手势/接触/物理交互玩具".to_string(),
        };
    }

    let internal_latches: Vec<String> = guard_params
        .iter()
        .filter(|p| {
            let w = driver_written_params.get(*p).copied().unwrap_or(0);
            let aap = aap_written_params.contains(*p);
            (w > 0 || aap)
                && !direct_toggle_params.contains(*p)
                && !is_interaction_sensor_param(p, contact_params, &model.physbone_params)
        })
        .cloned()
        .collect();
    let menu_toggles_used: usize = guard_params
        .iter()
        .filter(|p| direct_toggle_params.contains(*p))
        .count();
    let keypad_params_used: usize = guard_params
        .iter()
        .filter(|p| param_button_counts.get(*p).copied().unwrap_or(0) >= 4)
        .count();

    if *has_narrow_float {
        let non_sensor = guard_params
            .iter()
            .any(|p| !is_interaction_sensor_param(p, contact_params, &model.physbone_params));
        if non_sensor {
            return GateComplexity {
                is_lock_gated: true,
                is_high_confidence: true,
                is_cogated_outfit: false,
                keypad_params_used,
                menu_toggles_used,
                summary: format!("窄区间浮点阈值门禁 ({} 个参数)", guard_params.len()),
            };
        }
    }

    if *steps >= 4 || (keypad_params_used >= 1 && *steps >= 2) {
        let sensor_count = guard_params
            .iter()
            .filter(|p| is_interaction_sensor_param(p, contact_params, &model.physbone_params))
            .count();
        let has_non_sensor_lock_input = guard_params.iter().any(|p| {
            !is_interaction_sensor_param(p, contact_params, &model.physbone_params)
                && (!direct_toggle_params.contains(p) || keypad_params_used >= 1)
        });
        if sensor_count < 2 && has_non_sensor_lock_input {
            return GateComplexity {
                is_lock_gated: true,
                is_high_confidence: true,
                is_cogated_outfit: false,
                keypad_params_used,
                menu_toggles_used,
                summary: format!("{steps} 步密码状态机门禁 ({} 个参数)", guard_params.len()),
            };
        }
    }

    if !internal_latches.is_empty() {
        let non_latch_guards: usize = guard_params
            .iter()
            .filter(|p| !internal_latches.contains(p) && param_button_counts.get(*p).copied().unwrap_or(0) <= 3)
            .count();
        let is_cogated = menu_toggles_used > 0 || non_latch_guards > 0;
        let clean_latches: Vec<String> = internal_latches
            .iter()
            .map(|s| sanitize_ui_label(s, "latch"))
            .collect();
        return GateComplexity {
            is_lock_gated: true,
            is_high_confidence: !is_cogated,
            is_cogated_outfit: is_cogated,
            keypad_params_used,
            menu_toggles_used,
            summary: format!("内部总闸门锁存参数驱动 ({})", clean_latches.join(", ")),
        };
    }

    if guard_params.len() >= 4 && menu_toggles_used == 0 {
        return GateComplexity {
            is_lock_gated: true,
            is_high_confidence: true,
            is_cogated_outfit: false,
            keypad_params_used,
            menu_toggles_used,
            summary: format!("{} 路复合参数联合门禁", guard_params.len()),
        };
    }

    let all_absent_from_menu = !guard_params
        .iter()
        .all(|p| is_interaction_sensor_param(p, contact_params, &model.physbone_params))
        && guard_params.iter().all(|p| {
            !direct_toggle_params.contains(p)
                && !is_builtin_vrc_param(p)
                && !is_interaction_sensor_param(p, contact_params, &model.physbone_params)
                && !model
                    .menus
                    .values()
                    .any(|m| m.controls.iter().any(|c| &c.parameter == p))
        });
    if all_absent_from_menu {
        let clean_names: Vec<String> = guard_params
            .iter()
            .take(4)
            .map(|s| sanitize_ui_label(s, "osc_param"))
            .collect();
        return GateComplexity {
            is_lock_gated: true,
            is_high_confidence: true,
            is_cogated_outfit: false,
            keypad_params_used,
            menu_toggles_used,
            summary: format!(
                "非菜单隐藏门禁参数 ({})，外部 OSC / 联动锁",
                clean_names.join(", ")
            ),
        };
    }

    if guard_params.len() >= 2
        && guard_params
            .iter()
            .all(|p| !is_interaction_sensor_param(p, contact_params, &model.physbone_params))
    {
        let lock_is_deadend_trap = machine
            .states
            .get(locked_state)
            .map(|st| st.transitions.is_empty() && machine.any_transitions.is_empty())
            .unwrap_or(false);
        let unlock_is_irreversible = machine
            .states
            .get(unlock_state)
            .map(|st| st.transitions.is_empty() && machine.any_transitions.is_empty())
            .unwrap_or(false);
        let has_conjunction_edge = machine
            .states
            .iter()
            .flat_map(|s| s.transitions.iter())
            .chain(machine.any_transitions.iter())
            .any(|tr| {
                tr.dest_state == Some(unlock_state)
                    && tr
                        .conditions
                        .iter()
                        .filter(|c| c.mode != 5 && !is_builtin_vrc_param(&c.param_name))
                        .map(|c| c.param_name.as_str())
                        .collect::<HashSet<_>>()
                        .len()
                        >= 2
            });
        if has_conjunction_edge && (lock_is_deadend_trap || unlock_is_irreversible || guard_params.len() >= 4) {
            return GateComplexity {
                is_lock_gated: true,
                is_high_confidence: true,
                is_cogated_outfit: false,
                keypad_params_used,
                menu_toggles_used,
                summary: if lock_is_deadend_trap {
                    format!(
                        "延时不可逆自锁陷阱 + {} 项组合开关合取门禁",
                        guard_params.len()
                    )
                } else {
                    format!(
                        "多参数合取密码门禁 ({} 项条件)",
                        guard_params.len()
                    )
                },
            };
        }
    }

    GateComplexity {
        is_lock_gated: false,
        is_high_confidence: false,
        is_cogated_outfit: false,
        keypad_params_used,
        menu_toggles_used,
        summary: "常规换装或组合开关".to_string(),
    }
}

fn collect_cond_features(
    conds: &[crate::vrca_model::TransitionCond],
    params: &mut HashSet<String>,
    narrow_float: &mut bool,
) {
    let mut gt_map: HashMap<&str, f32> = HashMap::new();
    let mut lt_map: HashMap<&str, f32> = HashMap::new();
    for c in conds {
        if c.mode == 5 || c.param_name.is_empty() || is_builtin_vrc_param(&c.param_name) {
            continue;
        }
        params.insert(c.param_name.clone());
        if c.mode == 3 {
            gt_map.insert(&c.param_name, c.threshold);
        } else if c.mode == 4 {
            lt_map.insert(&c.param_name, c.threshold);
        }
    }
    for (p, &lo) in &gt_map {
        if let Some(&hi) = lt_map.get(p) {
            if hi > lo && (hi - lo) < 0.02 {
                *narrow_float = true;
            }
        }
    }
}

fn compute_subtree_vertices(model: &AvatarBundleModel) -> HashMap<u32, u32> {
    let mut path_verts: HashMap<String, u32> = HashMap::new();
    for node in &model.all_nodes {
        let v = node.renderer.as_ref().map(|r| r.vertex_count).unwrap_or(0);
        if v == 0 {
            continue;
        }
        let mut cur = node.rel_path.as_str();
        loop {
            *path_verts.entry(cur.to_string()).or_insert(0) += v;
            if let Some(slash) = cur.rfind('/') {
                cur = &cur[..slash];
            } else {
                break;
            }
        }
    }
    let mut by_hash = HashMap::new();
    for (path, total) in path_verts {
        if !path.is_empty() {
            by_hash.insert(crate::vrca_model::unity_crc32(&path), total);
        }
    }
    by_hash
}

pub fn detect_lock_sinks(model: &AvatarBundleModel) -> Vec<LockSink> {
    let startup = simulate_avatar_startup(model);

    let menu_bindings = collect_menu_bindings(model);
    let mut param_button_counts: HashMap<String, usize> = HashMap::new();
    for b in &menu_bindings {
        *param_button_counts.entry(b.parameter.clone()).or_insert(0) += 1;
    }
    let mut direct_toggle_params: HashSet<String> = HashSet::new();
    for b in &menu_bindings {
        if param_button_counts.get(&b.parameter).copied().unwrap_or(0) <= 2 {
            direct_toggle_params.insert(b.parameter.clone());
        }
    }

    let contact_params: HashSet<String> = model
        .contacts
        .iter()
        .filter(|c| !c.parameter.is_empty())
        .map(|c| c.parameter.clone())
        .collect();

    let mut driver_written_params: HashMap<String, usize> = HashMap::new();
    let mut aap_written_params: HashSet<String> = HashSet::new();
    for ctrl in &model.controllers {
        if !ctrl.is_active_playable {
            continue;
        }
        for m in &ctrl.machines {
            for st in &m.states {
                for w in &st.anim_writes {
                    if w.path_hash == 0 && w.type_id == 95 && !w.attribute_name.starts_with("attr#")
                    {
                        aap_written_params.insert(w.attribute_name.clone());
                    }
                }
                if is_bulk_preset_copier_state(st) {
                    continue;
                }
                for op in &st.driver_ops {
                    if !op.dest_name.is_empty() {
                        *driver_written_params.entry(op.dest_name.clone()).or_insert(0) += 1;
                    }
                }
            }
        }
    }

    let subtree_verts = compute_subtree_vertices(model);

    let mut startup_obj_vis: HashMap<u32, bool> = HashMap::new();
    let mut unpaired_startup_loco_lock = false;
    for (c_idx, ctrl) in model.controllers.iter().enumerate() {
        if !ctrl.is_active_playable {
            continue;
        }
        for m in &ctrl.machines {
            let Some(tr) = startup.machines.get(&(c_idx, m.machine_index)) else {
                continue;
            };
            if matches!(tr.latched_loco_disable, Some((_, true))) {
                let has_own_free = m.states.iter().any(|s| {
                    s.locomotion
                        .as_ref()
                        .map(|l| !l.disable_locomotion)
                        .unwrap_or(false)
                });
                if !has_own_free {
                    unpaired_startup_loco_lock = true;
                }
            }
            if tr.effective_weight > 0.01 || m.default_weight > 0.01 {
                let eff_s = find_effective_locked_state_from_trace(m, tr);
                if let Some(st) = m.states.get(eff_s) {
                    for (ph, vis) in index_state_object_polarities(st) {
                        startup_obj_vis.insert(ph, vis);
                    }
                }
            }
        }
    }
    let has_visible_core_body = model.all_nodes.iter().any(|node| {
        let Some(r) = &node.renderer else {
            return false;
        };
        if r.class_id != 137 || r.blendshape_count < 4 || r.vertex_count < 8_000 {
            return false;
        }
        startup_obj_vis
            .get(&node.path_hash)
            .copied()
            .unwrap_or_else(|| is_node_initially_visible(node))
    });

    let mut sinks = Vec::new();
    let mut seen_machine_pairs: HashSet<(i64, usize, usize, usize)> = HashSet::new();

    for (c_idx, ctrl) in model.controllers.iter().enumerate() {
        if !ctrl.is_active_playable {
            continue;
        }
        for m in &ctrl.machines {
            if m.states.len() < 2 {
                continue;
            }
            if is_sync_multiplexer_or_ma_proxy(m) {
                continue;
            }
            let Some(trace) = startup.machines.get(&(c_idx, m.machine_index)) else {
                continue;
            };

            if let Some(otp_sink) =
                detect_random_otp_clone_lock(ctrl, m, trace, model, &subtree_verts)
            {
                seen_machine_pairs.insert((
                    ctrl.path_id,
                    m.machine_index,
                    otp_sink.locked_state,
                    otp_sink.unlock_state,
                ));
                sinks.push(otp_sink);
                continue;
            }

            let effective_locked = find_effective_locked_state_from_trace(m, trace);

            let check_loco_unlock = matches!(trace.latched_loco_disable, Some((_, true)))
                || (unpaired_startup_loco_lock && ctrl.playable_slot == "FX");
            if check_loco_unlock {
                let lock_anchor = if let Some((loco_src_state, true)) = trace.latched_loco_disable {
                    if m.states[effective_locked]
                        .locomotion
                        .as_ref()
                        .map(|l| l.disable_locomotion)
                        .unwrap_or(false)
                    {
                        effective_locked
                    } else {
                        loco_src_state
                    }
                } else {
                    effective_locked
                };

                let mut best_loco_sink: Option<(usize, LockSink)> = None;
                for u_st in &m.states {
                    if u_st.index == lock_anchor || trace.visited_states.contains(&u_st.index) {
                        continue;
                    }

                    let frees_loco = u_st
                        .locomotion
                        .as_ref()
                        .map(|l| !l.disable_locomotion)
                        .unwrap_or(false);
                    if frees_loco {
                        let gate = evaluate_gate_complexity(
                            model,
                            m,
                            lock_anchor,
                            u_st.index,
                            &direct_toggle_params,
                            &param_button_counts,
                            &driver_written_params,
                            &aap_written_params,
                            &contact_params,
                        );
                        if gate.is_lock_gated
                            && (matches!(trace.latched_loco_disable, Some((_, true)))
                                || gate.is_high_confidence)
                        {

                            let rank = (if gate.is_high_confidence { 0 } else { 1000 })
                                + (if u_st.index == 0 { 0 } else { u_st.index + 1 });
                            let cand = LockSink {
                                sink_id: format!(
                                    "loco_{}_{}_{}",
                                    ctrl.path_id, m.machine_index, u_st.index
                                ),
                                kind: SinkKind::LocomotionLock,
                                kind_label: SinkKind::LocomotionLock.label_zh().to_string(),
                                controller_path_id: ctrl.path_id,
                                controller_name: ctrl.name.clone(),
                                playable_slot: ctrl.playable_slot.clone(),
                                machine_index: m.machine_index,
                                layer_name: m.layer_name.clone(),
                                locked_state: lock_anchor,
                                locked_state_name: m.states[lock_anchor].name.clone(),
                                unlock_state: u_st.index,
                                unlock_state_name: u_st.name.clone(),
                                affected_objects: vec!["玩家移动控制 (Locomotion)".to_string()],
                                affected_game_object_ids: Vec::new(),
                                total_vertices: 0,
                                gate_summary: gate.summary,
                                confidence: "high".to_string(),
                                default_selected: true,
                            };
                            if best_loco_sink
                                .as_ref()
                                .map(|(prev_r, _)| rank < *prev_r)
                                .unwrap_or(true)
                            {
                                best_loco_sink = Some((rank, cand));
                            }
                        }
                    }
                }
                if let Some((_, ls)) = best_loco_sink {
                    if seen_machine_pairs.insert((
                        ctrl.path_id,
                        m.machine_index,
                        ls.locked_state,
                        ls.unlock_state,
                    )) {
                        sinks.push(ls);
                    }
                }
            }

            if let Some((trk_src_state, locked_ch, _)) = trace.latched_track_lock {
                if locked_ch >= 3 {
                    let lock_anchor = trk_src_state;
                    for u_st in &m.states {
                        if u_st.index == lock_anchor || trace.visited_states.contains(&u_st.index) {
                            continue;
                        }
                        let restores_track = u_st
                            .tracking
                            .as_ref()
                            .map(|t| t.tracking_channels >= 3 && t.locked_channels == 0)
                            .unwrap_or(false);
                        if restores_track {
                            let gate = evaluate_gate_complexity(
                                model,
                                m,
                                lock_anchor,
                                u_st.index,
                                &direct_toggle_params,
                                &param_button_counts,
                                &driver_written_params,
                                &aap_written_params,
                                &contact_params,
                            );
                            if gate.is_lock_gated
                                && seen_machine_pairs.insert((
                                    ctrl.path_id,
                                    m.machine_index,
                                    lock_anchor,
                                    u_st.index,
                                ))
                            {
                                sinks.push(LockSink {
                                    sink_id: format!(
                                        "track_{}_{}_{}",
                                        ctrl.path_id, m.machine_index, u_st.index
                                    ),
                                    kind: SinkKind::TrackingLock,
                                    kind_label: SinkKind::TrackingLock.label_zh().to_string(),
                                    controller_path_id: ctrl.path_id,
                                    controller_name: ctrl.name.clone(),
                                    playable_slot: ctrl.playable_slot.clone(),
                                    machine_index: m.machine_index,
                                    layer_name: m.layer_name.clone(),
                                    locked_state: lock_anchor,
                                    locked_state_name: m.states[lock_anchor].name.clone(),
                                    unlock_state: u_st.index,
                                    unlock_state_name: u_st.name.clone(),
                                    affected_objects: vec!["全身骨骼追踪 (Tracking)".to_string()],
                                    affected_game_object_ids: Vec::new(),
                                    total_vertices: 0,
                                    gate_summary: gate.summary,
                                    confidence: "high".to_string(),
                                    default_selected: true,
                                });
                            }
                        }
                    }
                }
            }

            let can_be_weighted = trace.effective_weight > 0.01
                || m.default_weight > 0.01
                || model.controllers.iter().any(|oc| {
                    oc.is_active_playable
                        && oc.machines.iter().any(|om| {
                            om.states.iter().any(|os| {
                                os.layer_controls.iter().any(|lc| {
                                    Some(lc.target_layer) == m.layer_index && lc.goal_weight > 0.5
                                })
                            })
                        })
                });

            if can_be_weighted && !is_multiway_variant_selector(m) {
                let st_lock = &m.states[effective_locked];
                let lock_writes = index_state_object_polarities(st_lock);
                let mut machine_best_cage: Option<LockSink> = None;
                let mut machine_best_hide: Option<LockSink> = None;
                let mut candidate_unlock_state_count = 0usize;

                for u_st in &m.states {
                    if u_st.index == effective_locked {
                        continue;
                    }
                    let unlock_writes = index_state_object_polarities(u_st);
                    if unlock_writes.is_empty() && lock_writes.is_empty() {
                        continue;
                    }

                    let mut restored_meshes: Vec<(String, i64, u32)> = Vec::new();
                    let mut disabled_blockers: Vec<(String, i64, u32)> = Vec::new();

                    let mut all_hashes: HashSet<u32> = lock_writes.keys().copied().collect();
                    all_hashes.extend(unlock_writes.keys().copied());

                    for ph in all_hashes {
                        let nodes = model.hierarchy.get(&ph).map(|v| v.as_slice()).unwrap_or(&[]);
                        let first_node = nodes.first();
                        let obj_label = first_node
                            .map(|n| n.rel_path.clone())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| format!("PathHash#{ph:08X}"));
                        let go_id = first_node.map(|n| n.game_object_id).unwrap_or(0);
                        let verts = subtree_verts.get(&ph).copied().unwrap_or(0);

                        let init_vis = first_node.map(is_node_initially_visible).unwrap_or(true);
                        let vis_in_lock = lock_writes.get(&ph).copied().unwrap_or(init_vis);
                        let vis_in_unlock = unlock_writes.get(&ph).copied().unwrap_or(init_vis);

                        if !vis_in_lock && vis_in_unlock {

                            if !is_non_lock_prop_path(&obj_label) {
                                restored_meshes.push((obj_label, go_id, verts));
                            }
                        } else if vis_in_lock && !vis_in_unlock {
                            let looks_like_cage =
                                first_node.map(is_candidate_blocker_node).unwrap_or(false);
                            if looks_like_cage && !is_non_lock_prop_path(&obj_label) {
                                disabled_blockers.push((obj_label, go_id, verts));
                            }
                        }
                    }

                    if restored_meshes.is_empty() && disabled_blockers.is_empty() {
                        continue;
                    }

                    let gate = evaluate_gate_complexity(
                        model,
                        m,
                        effective_locked,
                        u_st.index,
                        &direct_toggle_params,
                        &param_button_counts,
                        &driver_written_params,
                        &aap_written_params,
                        &contact_params,
                    );
                    if !gate.is_lock_gated || gate.is_cogated_outfit {
                        continue;
                    }
                    candidate_unlock_state_count += 1;

                    if !disabled_blockers.is_empty()
                        && !is_optional_gimmick_layer(&m.layer_name)
                    {
                        let total_v: u32 = disabled_blockers.iter().map(|x| x.2).sum();
                        let names: Vec<String> =
                            disabled_blockers.iter().take(6).map(|x| x.0.clone()).collect();
                        let gids: Vec<i64> = disabled_blockers
                            .iter()
                            .map(|x| x.1)
                            .filter(|&id| id != 0)
                            .collect();
                        let cand = LockSink {
                            sink_id: format!(
                                "cage_{}_{}_{}",
                                ctrl.path_id, m.machine_index, u_st.index
                            ),
                            kind: SinkKind::BlockerCage,
                            kind_label: SinkKind::BlockerCage.label_zh().to_string(),
                            controller_path_id: ctrl.path_id,
                            controller_name: ctrl.name.clone(),
                            playable_slot: ctrl.playable_slot.clone(),
                            machine_index: m.machine_index,
                            layer_name: m.layer_name.clone(),
                            locked_state: effective_locked,
                            locked_state_name: st_lock.name.clone(),
                            unlock_state: u_st.index,
                            unlock_state_name: u_st.name.clone(),
                            affected_objects: names,
                            affected_game_object_ids: gids,
                            total_vertices: total_v,
                            gate_summary: gate.summary.clone(),
                            confidence: if gate.is_high_confidence {
                                "high".to_string()
                            } else {
                                "medium".to_string()
                            },
                            default_selected: gate.is_high_confidence,
                        };
                        if machine_best_cage
                            .as_ref()
                            .map(|prev| total_v >= prev.total_vertices)
                            .unwrap_or(true)
                        {
                            machine_best_cage = Some(cand);
                        }
                    }

                    if !restored_meshes.is_empty() {
                        let total_v: u32 = restored_meshes.iter().map(|x| x.2).sum();
                        let optional_prop_when_body_visible = has_visible_core_body
                            && (is_optional_gimmick_layer(&m.layer_name)
                                || restored_meshes
                                    .iter()
                                    .all(|(p, _, _)| is_optional_gimmick_object_path(p))
                                || (gate.keypad_params_used == 0 && gate.menu_toggles_used >= 1)
                                || (gate.keypad_params_used == 0
                                    && total_v < 8_000
                                    && gate.summary.starts_with("非菜单隐藏门禁参数")));

                        let any_explicit_unlock_restore = restored_meshes.iter().any(|(lbl, _, v)| {
                            *v >= 1_000
                                && unlock_writes
                                    .get(&crate::vrca_model::unity_crc32(lbl))
                                    .copied()
                                    .unwrap_or(false)
                        });
                        if total_v >= 4_000
                            && !optional_prop_when_body_visible
                            && (any_explicit_unlock_restore || disabled_blockers.is_empty())
                        {
                            let names: Vec<String> =
                                restored_meshes.iter().take(8).map(|x| x.0.clone()).collect();
                            let gids: Vec<i64> = restored_meshes
                                .iter()
                                .map(|x| x.1)
                                .filter(|&id| id != 0)
                                .collect();
                            let cand = LockSink {
                                sink_id: format!(
                                    "hide_{}_{}_{}",
                                    ctrl.path_id, m.machine_index, u_st.index
                                ),
                                kind: SinkKind::HiddenBodyOrOutfit,
                                kind_label: SinkKind::HiddenBodyOrOutfit.label_zh().to_string(),
                                controller_path_id: ctrl.path_id,
                                controller_name: ctrl.name.clone(),
                                playable_slot: ctrl.playable_slot.clone(),
                                machine_index: m.machine_index,
                                layer_name: m.layer_name.clone(),
                                locked_state: effective_locked,
                                locked_state_name: st_lock.name.clone(),
                                unlock_state: u_st.index,
                                unlock_state_name: u_st.name.clone(),
                                affected_objects: names,
                                affected_game_object_ids: gids,
                                total_vertices: total_v,
                                gate_summary: gate.summary,
                                confidence: if gate.is_high_confidence {
                                    "high".to_string()
                                } else {
                                    "medium".to_string()
                                },
                                default_selected: gate.is_high_confidence,
                            };
                            if machine_best_hide
                                .as_ref()
                                .map(|prev| total_v >= prev.total_vertices)
                                .unwrap_or(true)
                            {
                                machine_best_hide = Some(cand);
                            }
                        }
                    }
                }

                if candidate_unlock_state_count <= 2 {
                    if let Some(cs) = machine_best_cage {
                        seen_machine_pairs.insert((
                            ctrl.path_id,
                            m.machine_index,
                            cs.locked_state,
                            cs.unlock_state,
                        ));
                        sinks.push(cs);
                    }
                    if let Some(hs) = machine_best_hide {
                        if seen_machine_pairs.insert((
                            ctrl.path_id,
                            m.machine_index,
                            hs.locked_state,
                            hs.unlock_state,
                        )) {
                            sinks.push(hs);
                        }
                    }
                }
            }

            if let Some(latch_sink) = detect_terminal_latch_sink(
                model,
                &startup,
                c_idx,
                ctrl,
                m,
                trace,
                effective_locked,
                &param_button_counts,
                &driver_written_params,
                &contact_params,
                &seen_machine_pairs,
            ) {
                seen_machine_pairs.insert((
                    ctrl.path_id,
                    m.machine_index,
                    latch_sink.locked_state,
                    latch_sink.unlock_state,
                ));
                sinks.push(latch_sink);
            }
        }
    }

    let mut pure_single_latches: HashSet<String> = HashSet::new();
    let prefix = "内部总闸门锁存参数驱动 (";
    for s in &sinks {
        if let Some(rest) = s.gate_summary.strip_prefix(prefix) {
            if let Some(inner) = rest.strip_suffix(')') {
                if !inner.contains(", ") && !inner.is_empty() {
                    pure_single_latches.insert(inner.to_string());
                }
            }
        }
    }
    if !pure_single_latches.is_empty() {
        for s in &mut sinks {
            if s.kind != SinkKind::HiddenBodyOrOutfit {
                continue;
            }
            if let Some(rest) = s.gate_summary.strip_prefix(prefix) {
                if let Some(inner) = rest.strip_suffix(')') {
                    if inner.contains(", ") {
                        let parts: Vec<&str> = inner.split(", ").collect();
                        if parts.iter().any(|p| pure_single_latches.contains(*p)) {
                            s.default_selected = false;
                            s.confidence = "medium".to_string();
                        }
                    }
                }
            }
        }
    }

    let physical_sinks: Vec<LockSink> = sinks
        .iter()
        .filter(|s| s.default_selected && s.kind != SinkKind::GateLatchMachine)
        .cloned()
        .collect();
    if !physical_sinks.is_empty() {
        let phys_slice = build_backward_slice(model, &physical_sinks);
        let upstream_coords: HashSet<(i64, usize)> = phys_slice
            .sliced_machines
            .iter()
            .map(|&(ci, mi)| (model.controllers[ci].path_id, mi))
            .collect();
        for s in &mut sinks {
            if s.kind == SinkKind::GateLatchMachine
                && !upstream_coords.contains(&(s.controller_path_id, s.machine_index))
            {
                s.default_selected = false;
            }
        }
    }

    let has_authoritative_sink = sinks.iter().any(|s| {
        s.default_selected
            && (matches!(
                s.kind,
                SinkKind::LocomotionLock | SinkKind::BlockerCage | SinkKind::TrackingLock
            ) || (s.kind == SinkKind::HiddenBodyOrOutfit && s.total_vertices >= 10_000))
    });
    if has_authoritative_sink {
        for s in &mut sinks {
            if s.kind == SinkKind::HiddenBodyOrOutfit && s.total_vertices < 5_000 {
                s.default_selected = false;
            }
        }
    }

    sinks.sort_by_key(|s| {
        let sel_rank = if s.default_selected { 0 } else { 1 };
        let conf_rank = if s.confidence == "high" { 0 } else { 1 };
        let kind_rank = match s.kind {
            SinkKind::LocomotionLock => 0,
            SinkKind::BlockerCage => 1,
            SinkKind::HiddenBodyOrOutfit => 2,
            SinkKind::TrackingLock => 3,
            SinkKind::GateLatchMachine => 4,
        };
        (sel_rank, conf_rank, kind_rank, std::cmp::Reverse(s.total_vertices))
    });

    sinks
}

fn find_effective_locked_state_from_trace(
    m: &ControllerMachine,
    trace: &MachineStartupTrace,
) -> usize {
    let cur = trace.final_state;

    let mut probe = cur;
    for _ in 0..3 {
        let Some(st) = m.states.get(probe) else { break };
        let is_empty_relay =
            st.anim_writes.is_empty() && st.locomotion.is_none() && st.tracking.is_none();
        if let Some(tr) = st.transitions.iter().find(|tr| {
            tr.conditions.is_empty()
                && tr.dest_state.is_some()
                && tr.dest_state != Some(probe)
                && (is_empty_relay
                    || m.states
                        .get(tr.dest_state.unwrap())
                        .map(|ds| ds.transitions.is_empty() && m.any_transitions.is_empty())
                        .unwrap_or(false))
        }) {
            probe = tr.dest_state.unwrap();
        } else {
            break;
        }
    }
    probe
}

fn is_multiway_variant_selector(m: &ControllerMachine) -> bool {
    let polarity_state_count = m
        .states
        .iter()
        .filter(|st| !index_state_object_polarities(st).is_empty())
        .count();
    if polarity_state_count >= 4 {
        return true;
    }
    if polarity_state_count >= 3 && m.any_transitions.len() >= 3 {
        let mut any_dests = HashSet::new();
        for atr in &m.any_transitions {
            if let Some(d) = atr.dest_state {
                if m.states
                    .get(d)
                    .map(|st| !index_state_object_polarities(st).is_empty())
                    .unwrap_or(false)
                {
                    any_dests.insert(d);
                }
            }
        }
        if any_dests.len() >= 3 {
            return true;
        }
    }
    false
}

fn is_optional_gimmick_layer(layer_name: &str) -> bool {
    let ll = layer_name.to_ascii_lowercase();
    ll.contains("weapon")
        || ll.contains("gun")
        || ll.contains("glock")
        || ll.contains("magcount")
        || ll.contains("magset")
        || ll.contains("magaizne")
        || ll.contains("magazine")
        || ll.contains("hangsys")
        || ll.contains("hang_")
        || ll.contains("syringe")
        || ll.contains("katana")
        || ll.contains("blade")
        || ll.contains("qsna")
        || ll.contains("qstk")
        || ll.contains("spwn")
        || ll.contains("avatarpen")
        || ll.contains("closet")
        || ll.contains("衣柜")
        || ll.contains("pcs:")
        || ll.contains("sps")
        || ll.contains("magicrune")
        || ll.contains("tomeofelements")
        || ll.contains("houkei")
        || ll.contains("nchin")
}

fn is_optional_gimmick_object_path(path: &str) -> bool {
    let pl = path.to_ascii_lowercase();
    pl.contains("weapon")
        || pl.contains("gun")
        || pl.contains("glock")
        || pl.contains("magazin")
        || pl.contains("magaizne")
        || pl.contains("hangsystem")
        || pl.contains("syringe")
        || pl.contains("katana")
        || pl.contains("scabbard")
        || pl.contains("blade")
        || pl.contains("qsna")
        || pl.contains("qstk")
        || pl.contains("rotor")
        || pl.contains("hand.r/")
        || pl.contains("hand_r/")
        || pl.contains("hand.l/")
        || pl.contains("hand_l/")
        || pl.contains("n_dick")
        || pl.contains("houkei")
        || pl.contains("nchin")
        || pl.contains("tomeofelements")
        || pl.contains("magicrune")
        || pl.contains("magicset")
}

fn is_non_lock_prop_path(path: &str) -> bool {
    let pl = path.to_ascii_lowercase();
    pl.contains("penetration contact system")
        || pl.contains("<pcs target>")
        || pl.contains("sps")
        || pl.contains("dps")
        || pl.contains("realkiss")
        || pl.contains("lolipopcandy")
        || pl.contains(" desktopmonitor")
        || pl.starts_with("abt/")
        || pl.contains("__ma/activeselfproxy")
        || pl.contains("kochotessen")
        || pl.contains("kiseru")
        || pl.contains("ex_lancebit")
        || pl.contains("浮游")
}

fn is_node_initially_visible(node: &HierarchyNode) -> bool {
    let scale_ok = node.effective_scale.iter().all(|&s| s.abs() > 0.01);
    let rend_ok = node
        .renderer
        .as_ref()
        .map(|r| r.initial_enabled)
        .unwrap_or(true);
    node.effective_initial_active && rend_ok && scale_ok
}

fn is_candidate_blocker_node(node: &HierarchyNode) -> bool {
    let lower = format!("{} {}", node.name, node.rel_path).to_ascii_lowercase();
    let explicit_lock_marker = lower.contains("lock")
        || lower.contains("cage")
        || lower.contains("blind")
        || lower.contains("password")
        || lower.contains("pass_")
        || lower.contains("_pass")
        || (lower.contains("mask") && lower.contains("private"))
        || node.name.contains("锁")
        || node.name.contains("罩")
        || node.name.contains("遮")
        || node.name.contains("密码");
    if explicit_lock_marker {
        return true;
    }

    if lower.contains("hair")
        || lower.contains("shirt")
        || lower.contains("skirt")
        || lower.contains("cloth")
        || lower.contains("dress")
        || lower.contains("pants")
        || lower.contains("shoe")
        || lower.contains("body")
        || lower.contains("nchin")
        || lower.contains("houkei")
        || lower.contains("cat")
        || lower.contains("weapon")
        || lower.contains("mag")
        || lower.contains("glock")
        || lower.contains("gun")
        || lower.contains("katana")
        || lower.contains("blade")
        || lower.contains("bullet")
        || node.name.contains("发")
        || node.name.contains("衣")
        || node.name.contains("裙")
        || node.name.contains("体")
    {
        return false;
    }

    if let Some(r) = &node.renderer {

        if r.class_id == 137
            && (r.bone_count >= 4
                || r.blendshape_count >= 2
                || (r.bone_count >= 2 && r.blendshape_count > 0))
        {
            return false;
        }
        let max_ext = r
            .aabb_extent
            .iter()
            .copied()
            .fold(0.0f32, f32::max)
            * node
                .effective_scale
                .iter()
                .copied()
                .fold(0.0f32, |a, b| a.max(b.abs()));
        if (max_ext >= 0.45 && r.vertex_count <= 15_000)
            || (node.under_head_or_hips && max_ext >= 0.12 && r.vertex_count <= 8_000)
        {
            return true;
        }
    }
    false
}

fn index_state_object_polarities(st: &ControllerState) -> HashMap<u32, bool> {
    let mut map = HashMap::new();
    for w in &st.anim_writes {
        if w.path_hash == 0 {
            continue;
        }
        match w.attribute_name.as_str() {
            "m_IsActive" | "m_Enabled" => {
                map.insert(w.path_hash, w.last_value > 0.5);
            }
            "m_LocalScale" => {
                map.insert(w.path_hash, w.last_value.abs() > 0.01);
            }
            s if s.contains("Dissolve") || s.contains("Shrink") => {
                map.insert(w.path_hash, w.last_value < 0.5);
            }
            s if s.contains("_Alpha") || s.contains("_Opacity") => {
                map.insert(w.path_hash, w.last_value > 0.5);
            }
            _ => {}
        }
    }
    map
}

#[allow(clippy::too_many_arguments)]
fn detect_terminal_latch_sink(
    model: &AvatarBundleModel,
    startup: &AvatarStartupState,
    ctrl_idx: usize,
    ctrl: &ParsedController,
    m: &ControllerMachine,
    trace: &MachineStartupTrace,
    locked_state: usize,
    param_button_counts: &HashMap<String, usize>,
    driver_written_params: &HashMap<String, usize>,
    contact_params: &HashSet<String>,
    seen: &HashSet<(i64, usize, usize, usize)>,
) -> Option<LockSink> {

    if ctrl.playable_slot != "FX" || m.states.len() < 4 || m.states.len() > 256 {
        return None;
    }
    if is_optional_gimmick_layer(&m.layer_name) {
        return None;
    }
    let lname_lower = m.layer_name.to_ascii_lowercase();
    if lname_lower.contains("shot")
        || lname_lower.contains("teleporter")
        || lname_lower.contains("station")
        || lname_lower.contains("pcs")
        || lname_lower.contains("clvr")
        || lname_lower.starts_with("go/")
        || m.layer_name.contains("衣柜")
    {
        return None;
    }

    let cur_st = &m.states[trace.final_state];
    if cur_st.transitions.is_empty()
        || cur_st
            .locomotion
            .as_ref()
            .map(|l| !l.disable_locomotion)
            .unwrap_or(false)
    {
        return None;
    }

    for u_st in &m.states {
        if u_st.index == locked_state
            || trace.visited_states.contains(&u_st.index)
            || seen.contains(&(ctrl.path_id, m.machine_index, locked_state, u_st.index))
        {
            continue;
        }
        if u_st.transitions.len() > 3 {
            continue;
        }
        let valid_out = u_st.transitions.is_empty()
            || u_st.transitions.iter().all(|tr| {
                tr.dest_state == Some(locked_state)
                    || tr.dest_state == Some(m.default_state)
                    || (!tr.conditions.is_empty() && u_st.driver_ops.iter().any(|op| op.op_type == 0))
            });
        if !valid_out {
            continue;
        }
        let has_meaningful_output = !u_st.driver_ops.is_empty() || !u_st.anim_writes.is_empty();
        if !has_meaningful_output {
            continue;
        }

        let latch_ops: Vec<&ParamDriverOp> = u_st
            .driver_ops
            .iter()
            .filter(|op| {
                op.op_type == 0
                    && !op.dest_name.is_empty()
                    && param_button_counts.get(&op.dest_name).copied().unwrap_or(0) < 4
            })
            .collect();

        if u_st.anim_writes.is_empty() && latch_ops.is_empty() {
            continue;
        }

        if latch_ops.is_empty()
            && u_st
                .transitions
                .iter()
                .any(|tr| tr.has_exit_time && tr.conditions.is_empty())
        {
            continue;
        }

        if u_st
            .anim_writes
            .iter()
            .any(|w| w.type_id == 95 && w.path_hash != 0)
            || u_st.anim_writes.iter().any(|w| is_non_lock_prop_path(&w.resolved_path) || is_optional_gimmick_object_path(&w.resolved_path))
        {
            continue;
        }

        let lock_pols = index_state_object_polarities(&m.states[locked_state]);
        let u_pols = index_state_object_polarities(u_st);
        let has_distinct_visual_write = u_pols.iter().any(|(ph, &v)| {
            lock_pols.get(ph).copied() != Some(v)
                && model
                    .hierarchy
                    .get(ph)
                    .and_then(|ns| ns.first())
                    .and_then(|n| n.renderer.as_ref())
                    .is_some()
        });

        if latch_ops.iter().any(|op| {
            let dl = op.dest_name.to_ascii_lowercase();
            dl.starts_with("go/")
                || dl.starts_with("pcs/")
                || dl.starts_with("abt/")
                || dl.starts_with("clvr")
                || dl.starts_with("magicset")
                || dl.contains("closet")
                || dl.contains("blade")
                || dl.contains("shot")
                || op.dest_name.contains("衣柜")
                || op.dest_name.contains("存储")
                || op.dest_name.contains("合体")
                || op.dest_name.contains("分体")
        }) {
            continue;
        }

        let self_latch_names: HashSet<&str> =
            latch_ops.iter().map(|op| op.dest_name.as_str()).collect();
        if !has_distinct_visual_write {
            if self_latch_names.is_empty() {
                continue;
            }
            let all_already_equal = latch_ops.iter().all(|op| {
                startup
                    .params
                    .get(&op.dest_name)
                    .map(|&v| (v - op.value).abs() < 1e-4)
                    .unwrap_or(op.value.abs() < 1e-4)
            });
            if all_already_equal {
                continue;
            }

            let mut external_consumers: Vec<(usize, usize)> = Vec::new();
            for (oc_idx, octrl) in model.controllers.iter().enumerate() {
                if !octrl.is_active_playable {
                    continue;
                }
                for om in &octrl.machines {
                    if oc_idx == ctrl_idx && om.machine_index == m.machine_index {
                        continue;
                    }
                    let reads_latch = om
                        .any_transitions
                        .iter()
                        .chain(om.states.iter().flat_map(|s| s.transitions.iter()))
                        .any(|tr| {
                            tr.conditions
                                .iter()
                                .any(|c| self_latch_names.contains(c.param_name.as_str()))
                        })
                        || om.states.iter().any(|s| {
                            s.blend_reads
                                .iter()
                                .any(|br| self_latch_names.contains(br.param_name.as_str()))
                                || s.time_param
                                    .as_deref()
                                    .map(|tp| self_latch_names.contains(tp))
                                    .unwrap_or(false)
                                || (!is_bulk_preset_copier_state(s)
                                    && s.driver_ops.iter().any(|op| {
                                        op.op_type == 3
                                            && self_latch_names.contains(op.source_name.as_str())
                                    }))
                        });
                    if reads_latch {
                        external_consumers.push((oc_idx, om.machine_index));
                    }
                }
            }

            if external_consumers.is_empty() {
                continue;
            }

            let any_consumer_still_active = external_consumers.iter().any(|&(oc_idx, om_idx)| {
                let om = &model.controllers[oc_idx].machines[om_idx];
                let Some(otr) = startup.machines.get(&(oc_idx, om_idx)) else {
                    return false;
                };
                let fst = &om.states[otr.final_state];
                let patched_deadend = fst.transitions.is_empty() && om.any_transitions.is_empty();
                let patched_freemove = fst
                    .locomotion
                    .as_ref()
                    .map(|l| !l.disable_locomotion)
                    .unwrap_or(false)
                    && fst.transitions.is_empty();
                if patched_deadend || patched_freemove {
                    return false;
                }

                let has_lock_payload = om.states.iter().any(|s| {
                    s.locomotion.is_some()
                        || s.tracking.is_some()
                        || !s.blend_reads.is_empty()
                        || s.time_param.is_some()
                        || s.anim_writes.iter().any(|w| {
                            w.path_hash != 0
                                && !is_non_lock_prop_path(&w.resolved_path)
                                && !is_optional_gimmick_object_path(&w.resolved_path)
                        })
                });
                has_lock_payload
            });
            if !any_consumer_still_active {
                continue;
            }
        }

        let mut multi_slot_in = 0usize;
        for st in &m.states {
            for tr in &st.transitions {
                let reaches_u = tr.dest_state == Some(u_st.index)
                    || tr
                        .dest_state
                        .and_then(|mid| m.states.get(mid))
                        .map(|ms| {
                            ms.transitions.len() == 1
                                && ms.transitions[0].dest_state == Some(u_st.index)
                                && ms.transitions[0].conditions.is_empty()
                        })
                        .unwrap_or(false);
                if reaches_u && tr.conditions.len() >= 4 {
                    let valid_slots = tr
                        .conditions
                        .iter()
                        .filter(|c| {
                            c.mode != 5
                                && !c.param_name.is_empty()
                                && !self_latch_names.contains(c.param_name.as_str())
                                && !is_builtin_vrc_param(&c.param_name)
                                && !is_interaction_sensor_param(
                                    &c.param_name,
                                    contact_params,
                                    &model.physbone_params,
                                )
                                && (driver_written_params.contains_key(&c.param_name)
                                    || param_button_counts
                                        .get(&c.param_name)
                                        .copied()
                                        .unwrap_or(0)
                                        >= 2)
                        })
                        .count();
                    multi_slot_in = multi_slot_in.max(valid_slots);
                }
            }
        }
        let chain_depth = shortest_conditional_steps(
            m,
            locked_state,
            u_st.index,
            &self_latch_names,
            param_button_counts,
            contact_params,
            &model.physbone_params,
        );
        if multi_slot_in >= 4 || chain_depth >= 4 {
            let desc = if multi_slot_in >= 4 {
                format!("{multi_slot_in} 槽位寄存器比较终态")
            } else {
                format!("{chain_depth} 步按键序列终态")
            };
            let affected: Vec<String> = u_st
                .driver_ops
                .iter()
                .map(|op| {
                    format!(
                        "参数锁存: {} = {}",
                        sanitize_ui_label(&op.dest_name, "latch"),
                        op.value
                    )
                })
                .chain(
                    u_st.anim_writes
                        .iter()
                        .take(4)
                        .map(|w| format!("{}.{}", w.resolved_path, w.attribute_name)),
                )
                .take(5)
                .collect();
            return Some(LockSink {
                sink_id: format!("gate_{}_{}_{}", ctrl.path_id, m.machine_index, u_st.index),
                kind: SinkKind::GateLatchMachine,
                kind_label: SinkKind::GateLatchMachine.label_zh().to_string(),
                controller_path_id: ctrl.path_id,
                controller_name: ctrl.name.clone(),
                playable_slot: ctrl.playable_slot.clone(),
                machine_index: m.machine_index,
                layer_name: m.layer_name.clone(),
                locked_state,
                locked_state_name: m.states[locked_state].name.clone(),
                unlock_state: u_st.index,
                unlock_state_name: u_st.name.clone(),
                affected_objects: if affected.is_empty() {
                    vec![format!("终态 `{}`", sanitize_ui_label(&u_st.name, "Unlocked"))]
                } else {
                    affected
                },
                affected_game_object_ids: Vec::new(),
                total_vertices: 0,
                gate_summary: desc,
                confidence: "high".to_string(),
                default_selected: true,
            });
        }
    }
    None
}

fn shortest_conditional_steps(
    m: &ControllerMachine,
    start: usize,
    goal: usize,
    self_latch_names: &HashSet<&str>,
    param_button_counts: &HashMap<String, usize>,
    contact_params: &HashSet<String>,
    physbone_params: &HashSet<String>,
) -> usize {
    let mut dist = vec![usize::MAX; m.states.len()];
    let mut keypad_hits = vec![0usize; m.states.len()];
    let mut q = VecDeque::new();
    dist[start] = 0;
    q.push_back(start);
    while let Some(u) = q.pop_front() {
        if u == goal {
            return if keypad_hits[u] >= 3 { dist[u] } else { 0 };
        }
        if dist[u] >= 36 {
            continue;
        }
        for tr in &m.states[u].transitions {
            let Some(v) = tr.dest_state else { continue };
            if v >= m.states.len() || dist[v] != usize::MAX {
                continue;
            }

            if !self_latch_names.is_empty()
                && tr
                    .conditions
                    .iter()
                    .any(|c| self_latch_names.contains(c.param_name.as_str()))
            {
                continue;
            }
            if tr.conditions.is_empty() {
                dist[v] = dist[u];
                keypad_hits[v] = keypad_hits[u];
                q.push_front(v);
                continue;
            }
            let hits_keypad = tr.conditions.iter().any(|c| {
                !is_builtin_vrc_param(&c.param_name)
                    && !is_interaction_sensor_param(&c.param_name, contact_params, physbone_params)
                    && (param_button_counts.get(&c.param_name).copied().unwrap_or(0) >= 3
                        || c.mode == 6)
            });
            dist[v] = dist[u] + 1;
            keypad_hits[v] = keypad_hits[u] + usize::from(hits_keypad);
            q.push_back(v);
        }
    }
    0
}

pub fn build_backward_slice(
    model: &AvatarBundleModel,
    selected_sinks: &[LockSink],
) -> BackwardSlice {
    let all_menu_bindings = collect_menu_bindings(model);
    let mut sliced_set: HashSet<(usize, usize)> = HashSet::new();
    let mut relevant_params: HashSet<String> = HashSet::new();
    let mut param_queue: VecDeque<String> = VecDeque::new();

    let mut param_writers: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
    let mut copy_sources: HashMap<String, Vec<(String, usize, usize)>> = HashMap::new();

    for (c_idx, ctrl) in model.controllers.iter().enumerate() {
        if !ctrl.is_active_playable {
            continue;
        }
        for m in &ctrl.machines {
            for st in &m.states {
                let bulk = is_bulk_preset_copier_state(st);
                for op in &st.driver_ops {
                    if op.dest_name.is_empty() {
                        continue;
                    }
                    if op.op_type == 3 && !op.source_name.is_empty() {
                        copy_sources
                            .entry(op.dest_name.clone())
                            .or_default()
                            .push((op.source_name.clone(), c_idx, m.machine_index));
                    }
                    if !bulk {
                        param_writers
                            .entry(op.dest_name.clone())
                            .or_default()
                            .push((c_idx, m.machine_index));
                    }
                }
                for w in &st.anim_writes {
                    if w.path_hash == 0 && !w.attribute_name.starts_with("attr#") {
                        param_writers
                            .entry(w.attribute_name.clone())
                            .or_default()
                            .push((c_idx, m.machine_index));
                    }
                }
            }
        }
    }

    for sink in selected_sinks {
        if let Some(c_idx) = model
            .controllers
            .iter()
            .position(|c| c.path_id == sink.controller_path_id)
        {
            if sink.machine_index < model.controllers[c_idx].machines.len() {
                add_machine_to_slice(
                    &model.controllers[c_idx].machines[sink.machine_index],
                    (c_idx, sink.machine_index),
                    &mut sliced_set,
                    &mut relevant_params,
                    &mut param_queue,
                );
            }
        }
    }

    while let Some(param) = param_queue.pop_front() {
        if is_builtin_vrc_param(&param) {
            continue;
        }

        if let Some(copies) = copy_sources.get(&param) {
            if copies.len() <= 16 {
                for &(ref src_param, c_idx, m_idx) in copies {
                    if relevant_params.insert(src_param.clone()) {
                        param_queue.push_back(src_param.clone());
                    }
                    let cm = &model.controllers[c_idx].machines[m_idx];
                    if is_sync_multiplexer_or_ma_proxy(cm) {
                        sliced_set.insert((c_idx, m_idx));
                    } else {
                        add_machine_to_slice(
                            cm,
                            (c_idx, m_idx),
                            &mut sliced_set,
                            &mut relevant_params,
                            &mut param_queue,
                        );
                    }
                }
            }
        }
        if let Some(writers) = param_writers.get(&param) {
            if writers.len() <= 32 {
                for &(c_idx, m_idx) in writers {
                    add_machine_to_slice(
                        &model.controllers[c_idx].machines[m_idx],
                        (c_idx, m_idx),
                        &mut sliced_set,
                        &mut relevant_params,
                        &mut param_queue,
                    );
                }
            }
        }
    }

    let mut sliced_machines: Vec<(usize, usize)> = sliced_set.into_iter().collect();
    sliced_machines.sort_unstable();

    let menu_bindings: Vec<MenuButtonBinding> = all_menu_bindings
        .into_iter()
        .filter(|b| relevant_params.contains(&b.parameter))
        .collect();

    let mut contact_guards = Vec::new();
    for ct in &model.contacts {
        if ct.is_receiver && !ct.parameter.is_empty() && relevant_params.contains(&ct.parameter) {
            let who = match (ct.allow_self, ct.allow_others) {
                (true, true) => "允许自身与他人触发",
                (true, false) => "仅自身肢体触发 (Self Contact)",
                (false, true) => "需他人触碰触发",
                (false, false) => "接触器未开放触发主体",
            };
            let tags_str = if ct.tags.is_empty() {
                "无标签限制".to_string()
            } else {
                ct.tags.join("/")
            };
            contact_guards.push(ContactGuardNote {
                parameter: ct.parameter.clone(),
                game_object_name: ct.game_object_name.clone(),
                receiver_type: ct.receiver_type,
                allow_self: ct.allow_self,
                allow_others: ct.allow_others,
                tags: ct.tags.clone(),
                note: format!(
                    "锁状态机依赖接触器 `{}` (参数 `{}` · {} · 标签: {})",
                    ct.game_object_name, ct.parameter, who, tags_str
                ),
            });
        }
    }

    BackwardSlice {
        selected_sinks: selected_sinks.to_vec(),
        sliced_machines,
        relevant_params,
        menu_bindings,
        contact_guards,
    }
}

fn add_machine_to_slice(
    m: &ControllerMachine,
    coord: (usize, usize),
    sliced_set: &mut HashSet<(usize, usize)>,
    relevant_params: &mut HashSet<String>,
    param_queue: &mut VecDeque<String>,
) {
    if !sliced_set.insert(coord) {
        return;
    }
    for tr in &m.any_transitions {
        for c in &tr.conditions {
            if c.mode != 5 && !c.param_name.is_empty() && relevant_params.insert(c.param_name.clone())
            {
                param_queue.push_back(c.param_name.clone());
            }
        }
    }
    for st in &m.states {
        for tr in &st.transitions {
            for c in &tr.conditions {
                if c.mode != 5
                    && !c.param_name.is_empty()
                    && relevant_params.insert(c.param_name.clone())
                {
                    param_queue.push_back(c.param_name.clone());
                }
            }
        }
        for br in &st.blend_reads {
            if !br.param_name.is_empty() && relevant_params.insert(br.param_name.clone()) {
                param_queue.push_back(br.param_name.clone());
            }
        }
        if let Some(tp) = &st.time_param {
            if !tp.is_empty() && relevant_params.insert(tp.clone()) {
                param_queue.push_back(tp.clone());
            }
        }
        if !is_bulk_preset_copier_state(st) {
            for op in &st.driver_ops {
                if op.op_type == 3
                    && !op.source_name.is_empty()
                    && relevant_params.insert(op.source_name.clone())
                {
                    param_queue.push_back(op.source_name.clone());
                }
            }
        }
    }
}
