use crate::sink_slicer::{
    builtin_vrc_runtime_default, eval_condition_scalar, is_builtin_vrc_param, sanitize_ui_label,
    LockSink, SinkKind,
};
use crate::solver_unlock::{PasswordStep, SolvedCandidate};
use crate::vrca_model::{AvatarBundleModel, ControllerMachine, MenuControl};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct V3Finding {
    pub kind: String,
    pub controller_path_id: i64,
    pub controller_slot: String,
    pub machine_index: usize,
    pub layer_name: String,
    pub locked_state: usize,
    pub unlock_state: usize,
    pub code_display: String,
    pub step_count: usize,
    pub neg_rejections: usize,
    pub route: String,
    pub menu_name: String,
    pub method: String,
    pub requires_contact: Option<String>,
    pub steps: Vec<PasswordStep>,
}

pub fn analyze_v3_as_sinks_and_candidates(
    model: &AvatarBundleModel,
) -> (Vec<LockSink>, Vec<SolvedCandidate>) {
    let findings = analyze_v3(model);
    let mut sinks = Vec::new();
    let mut cands = Vec::new();
    for (idx, f) in findings.into_iter().enumerate() {
        if f.kind != "SubMenuMaze" {
            let kind = match f.kind.as_str() {
                "LocomotionLock" => SinkKind::LocomotionLock,
                "VisualLock" => SinkKind::HiddenBodyOrOutfit,
                _ => SinkKind::GateLatchMachine,
            };
            let (ctrl_name, locked_name, unlock_name) = model
                .controllers
                .iter()
                .find(|c| c.path_id == f.controller_path_id)
                .map(|c| {
                    let m = c.machines.get(f.machine_index);
                    let ln = m
                        .and_then(|m| m.states.get(f.locked_state))
                        .map(|s| s.name.clone())
                        .unwrap_or_default();
                    let un = m
                        .and_then(|m| m.states.get(f.unlock_state))
                        .map(|s| s.name.clone())
                        .unwrap_or_default();
                    (c.name.clone(), ln, un)
                })
                .unwrap_or_default();
            sinks.push(LockSink {
                sink_id: format!("v3_{}_{}_{}", f.controller_slot, f.machine_index, idx),
                kind,
                kind_label: kind.label_zh().to_string(),
                controller_path_id: f.controller_path_id,
                controller_name: ctrl_name,
                playable_slot: f.controller_slot.clone(),
                machine_index: f.machine_index,
                layer_name: f.layer_name.clone(),
                locked_state: f.locked_state,
                locked_state_name: locked_name,
                unlock_state: f.unlock_state,
                unlock_state_name: unlock_name,
                affected_objects: Vec::new(),
                affected_game_object_ids: Vec::new(),
                total_vertices: 0,
                gate_summary: format!(
                    "v3 零黑名单通用窄通道验证 ({} 步 / {} 组错码拦截)",
                    f.step_count, f.neg_rejections
                ),
                confidence: "high".to_string(),
                default_selected: true,
            });
        }
        cands.push(SolvedCandidate {
            display_code: f.code_display,
            menu_route: f.route,
            menu_name: f.menu_name,
            steps: f.steps,
            confidence: if f.requires_contact.is_some() {
                "reference".to_string()
            } else {
                "high".to_string()
            },
            method: f.method,
            requires_contact_prepulse: f.requires_contact,
            verified_negative_rejections: f.neg_rejections,
        });
    }
    (sinks, cands)
}

#[derive(Debug, Clone)]
struct MenuAction {
    menu_id: i64,
    menu_name: String,
    ctl_index: usize,
    label: String,
    parameter: String,
    value: f32,
    control_type: i32,
    breadcrumb: Vec<String>,
}

#[derive(Debug, Clone)]
enum TargetPlan {

    SequentialEdges {
        m_pos: usize,
        steps: Vec<(usize, Vec<(usize, i32, f32)>)>,
    },

    Conjunction(Vec<(usize, i32, f32)>),
}

pub fn analyze_v3(model: &AvatarBundleModel) -> Vec<V3Finding> {
    let deadline = Instant::now() + Duration::from_secs(6);
    let mut findings = Vec::new();
    let mut seen_keys: HashSet<(String, usize, usize)> = HashSet::new();

    let all_actions = collect_all_menu_actions(model);

    for mf in detect_and_solve_menu_mazes(model) {
        findings.push(mf);
    }

    let mut param_writers: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
    let mut param_readers: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
    for (c_idx, ctrl) in model.controllers.iter().enumerate() {
        if !ctrl.is_active_playable {
            continue;
        }
        for m in &ctrl.machines {
            for tr in m
                .any_transitions
                .iter()
                .chain(m.states.iter().flat_map(|s| s.transitions.iter()))
            {
                for c in &tr.conditions {
                    if c.mode != 5 && !c.param_name.is_empty() && !is_builtin_vrc_param(&c.param_name) {
                        let e = param_readers.entry(c.param_name.clone()).or_default();
                        if !e.contains(&(c_idx, m.machine_index)) {
                            e.push((c_idx, m.machine_index));
                        }
                    }
                }
            }
            for st in &m.states {
                if let Some(ref tp) = st.time_param {
                    if !tp.is_empty() && !is_builtin_vrc_param(tp) {
                        let e = param_readers.entry(tp.clone()).or_default();
                        if !e.contains(&(c_idx, m.machine_index)) {
                            e.push((c_idx, m.machine_index));
                        }
                    }
                }
                for w in &st.anim_writes {
                    if w.path_hash == 0
                        && !w.attribute_name.is_empty()
                        && !is_builtin_vrc_param(&w.attribute_name)
                    {
                        let e = param_writers.entry(w.attribute_name.clone()).or_default();
                        if !e.contains(&(c_idx, m.machine_index)) {
                            e.push((c_idx, m.machine_index));
                        }
                    }
                }
                if st.driver_ops.len() > 24 {
                    continue;
                }
                for op in &st.driver_ops {
                    if !op.dest_name.is_empty() && !is_builtin_vrc_param(&op.dest_name) {
                        let e = param_writers.entry(op.dest_name.clone()).or_default();
                        if !e.contains(&(c_idx, m.machine_index)) {
                            e.push((c_idx, m.machine_index));
                        }
                    }
                }
            }
        }
    }

    let (total_avatar_verts, subtree_verts) = compute_subtree_vertex_counts(model);

    let mut candidate_goals: Vec<(usize, usize, usize, usize, String, usize)> = Vec::new();

    for (c_idx, ctrl) in model.controllers.iter().enumerate() {
        if !ctrl.is_active_playable {
            continue;
        }
        for m in &ctrl.machines {
            if m.states.len() < 2 {
                continue;
            }
            let (mut start_st, mut start_loco_locked, start_track_locked) =
                settle_single_machine_startup(model, c_idx, m);

            if !start_loco_locked && start_track_locked < 2 {
                if let Some(lock_st) = m.states.iter().find(|s| {
                    s.locomotion
                        .as_ref()
                        .map(|l| l.disable_locomotion)
                        .unwrap_or(false)
                }) {
                    start_st = lock_st.index;
                    start_loco_locked = true;
                }
            }

            let (mut dist, mut has_rejection_on_path) = compute_guarded_distances(m, start_st);
            if start_st != m.default_state {
                let (d_def, r_def) = compute_guarded_distances(m, m.default_state);
                for i in 0..m.states.len() {
                    if dist[i] == u16::MAX && d_def[i] != u16::MAX {
                        dist[i] = d_def[i];
                        has_rejection_on_path[i] = r_def[i];
                    }
                }
            }

            let start_pols = state_visual_polarities(m, start_st);

            for st in &m.states {
                if st.index == start_st {
                    continue;
                }
                let d = dist[st.index];
                if d == u16::MAX {
                    continue;
                }

                let unlocks_loco = start_loco_locked
                    && st
                        .locomotion
                        .as_ref()
                        .map(|l| !l.disable_locomotion)
                        .unwrap_or(false);
                let unlocks_tracking = start_track_locked >= 2
                    && st
                        .tracking
                        .as_ref()
                        .map(|t| t.tracking_channels > 0 && t.locked_channels < start_track_locked)
                        .unwrap_or(false);
                let changes_layer_ctrl = !st.layer_controls.is_empty()
                    && st.layer_controls.iter().any(|lc| {
                        m.states[start_st].layer_controls.iter().any(|slc| {
                            slc.playable == lc.playable
                                && slc.target_layer == lc.target_layer
                                && (slc.goal_weight - lc.goal_weight).abs() > 0.25
                        })
                    });
                let changes_visual = state_has_visual_lock_diff(
                    model,
                    total_avatar_verts,
                    &subtree_verts,
                    &start_pols,
                    st,
                );
                let writes_consumed_latch = (st.driver_ops.len() <= 16
                    && st.driver_ops.iter().any(|op| {
                        op.op_type == 0
                            && !op.dest_name.is_empty()
                            && !is_builtin_vrc_param(&op.dest_name)
                            && param_readers
                                .get(&op.dest_name)
                                .map(|rs| rs.iter().any(|&(rc, rm)| !(rc == c_idx && rm == m.machine_index)))
                                .unwrap_or(false)
                    }))
                    || st.anim_writes.iter().any(|w| {
                        w.path_hash == 0
                            && !w.attribute_name.is_empty()
                            && !is_builtin_vrc_param(&w.attribute_name)
                            && param_readers
                                .get(&w.attribute_name)
                                .map(|rs| rs.iter().any(|&(rc, rm)| !(rc == c_idx && rm == m.machine_index)))
                                .unwrap_or(false)
                    });

                let has_physical = unlocks_loco || unlocks_tracking || changes_visual || changes_layer_ctrl;
                if !has_physical && !writes_consumed_latch {
                    continue;
                }

                let is_seq_chain = (d >= 3 && has_rejection_on_path[st.index])
                    || ((unlocks_loco || unlocks_tracking) && d >= 2);

                let max_in_params = max_incoming_distinct_params(m, st.index);
                let is_deadend_start = m.states[start_st].transitions.is_empty()
                    && m.any_transitions.is_empty();
                let is_oneway_target = st.transitions.is_empty()
                    || st
                        .transitions
                        .iter()
                        .all(|t| t.dest_state == Some(st.index));
                let has_timed_trap = m.states.iter().any(|s| {
                    s.transitions.iter().any(|t| {
                        t.has_exit_time
                            && t.conditions.is_empty()
                            && (t.duration >= 0.5 || t.exit_time > 2.5)
                            && t.dest_state == Some(start_st)
                    })
                });
                let is_conj_gate = max_in_params >= 4
                    || (max_in_params >= 2 && (is_oneway_target || is_deadend_start || has_timed_trap));

                let incoming_driven_by_upstream = m
                    .any_transitions
                    .iter()
                    .chain(m.states.iter().flat_map(|s| s.transitions.iter()))
                    .any(|t| {
                        t.dest_state == Some(st.index)
                            && t.conditions.iter().any(|c| {
                                c.mode != 5
                                    && !is_builtin_vrc_param(&c.param_name)
                                    && param_writers
                                        .get(&c.param_name)
                                        .map(|ws| {
                                            ws.iter().any(|&(wc, wm)| {
                                                !(wc == c_idx && wm == m.machine_index)
                                            })
                                        })
                                        .unwrap_or(false)
                            })
                    });

                let effect_kind = if unlocks_loco || unlocks_tracking {
                    "LocomotionLock"
                } else if changes_visual || changes_layer_ctrl {
                    "VisualLock"
                } else {
                    "LatchMachine"
                };

                if is_seq_chain || is_conj_gate || (has_physical && incoming_driven_by_upstream) {
                    let prio = if unlocks_loco || unlocks_tracking {
                        300
                    } else if changes_visual || changes_layer_ctrl {
                        200
                    } else {
                        100
                    } + (d.min(20) as usize) * 10
                        + max_in_params * 15;
                    candidate_goals.push((
                        c_idx,
                        m.machine_index,
                        start_st,
                        st.index,
                        effect_kind.to_string(),
                        prio,
                    ));
                }
            }
        }
    }

    candidate_goals.sort_by(|a, b| b.5.cmp(&a.5));
    let mut per_machine_cnt: HashMap<(usize, usize), usize> = HashMap::new();
    candidate_goals.retain(|g| {
        let e = per_machine_cnt.entry((g.0, g.1)).or_insert(0);
        *e += 1;
        *e <= 6
    });
    let mut tested_goals: HashSet<(usize, usize, usize)> = HashSet::new();
    let mut solved_machines: HashSet<(usize, usize)> = HashSet::new();

    for (c_idx, m_idx, start_st, target_st, effect_kind, _) in candidate_goals {
        if Instant::now() >= deadline {
            break;
        }
        if solved_machines.contains(&(c_idx, m_idx)) || !tested_goals.insert((c_idx, m_idx, target_st)) {
            continue;
        }

        let (sliced_machines, relevant_params) =
            build_clean_backward_slice(model, c_idx, m_idx, &param_writers);
        let actions: Vec<&MenuAction> = all_actions
            .iter()
            .filter(|a| relevant_params.contains(&a.parameter))
            .collect();
        if actions.is_empty() {
            continue;
        }

        let vm = V3Vm::new(model, &sliced_machines, &relevant_params, (c_idx, m_idx), target_st);
        let goal_deadline = deadline.min(Instant::now() + Duration::from_millis(450));
        let solved_opt = solve_with_unified_plans(
            model,
            &vm,
            &sliced_machines,
            (c_idx, m_idx),
            target_st,
            &actions,
            &all_actions,
            &relevant_params,
            &effect_kind,
            goal_deadline,
        );
        if let Some(solved) = solved_opt {
            let ctrl = &model.controllers[c_idx];
            let m = &ctrl.machines[m_idx];
            if seen_keys.insert((ctrl.playable_slot.clone(), m_idx, target_st)) {
                solved_machines.insert((c_idx, m_idx));
                findings.push(V3Finding {
                    kind: effect_kind,
                    controller_path_id: ctrl.path_id,
                    controller_slot: ctrl.playable_slot.clone(),
                    machine_index: m_idx,
                    layer_name: sanitize_ui_label(&m.layer_name, "layer"),
                    locked_state: start_st,
                    unlock_state: target_st,
                    code_display: solved.code_display,
                    step_count: solved.step_count,
                    neg_rejections: solved.neg_rejections,
                    route: solved.route,
                    menu_name: solved.menu_name,
                    method: solved.method,
                    requires_contact: solved.requires_contact,
                    steps: solved.steps,
                });

                if findings.iter().any(|f| f.neg_rejections >= 4) {
                    break;
                }
            }
        }
    }

    findings
}

fn collect_all_menu_actions(model: &AvatarBundleModel) -> Vec<MenuAction> {
    let mut out = Vec::new();
    let mut visited = HashSet::new();
    let mut q: VecDeque<(i64, Vec<String>)> = VecDeque::new();
    for &rid in &model.root_menu_ids {
        if model.menus.contains_key(&rid) && visited.insert(rid) {
            q.push_back((rid, Vec::new()));
        }
    }
    while let Some((mid, crumb)) = q.pop_front() {
        let Some(menu) = model.menus.get(&mid) else {
            continue;
        };
        let mut label_counts: HashMap<String, usize> = HashMap::new();
        for (idx, ctl) in menu.controls.iter().enumerate() {
            if ctl.control_type != 103 && !ctl.parameter.is_empty() {
                *label_counts.entry(format_ctl_label(ctl, idx)).or_insert(0) += 1;
            }
        }
        let clean_menu_name = sanitize_ui_label(&strip_rich_text_tags(&menu.name), "菜单");
        for (idx, ctl) in menu.controls.iter().enumerate() {
            if ctl.control_type == 103 && ctl.submenu_id != 0 {
                if visited.insert(ctl.submenu_id) {
                    let mut nc = crumb.clone();
                    nc.push(sanitize_ui_label(&strip_rich_text_tags(&ctl.name), "子菜单"));
                    q.push_back((ctl.submenu_id, nc));
                }
            } else if !ctl.parameter.is_empty() {
                let base_lbl = format_ctl_label(ctl, idx);
                let lbl = if label_counts.get(&base_lbl).copied().unwrap_or(0) > 1 {
                    format!("{}(第{}项)", base_lbl, idx + 1)
                } else {
                    base_lbl
                };
                out.push(MenuAction {
                    menu_id: mid,
                    menu_name: clean_menu_name.clone(),
                    ctl_index: idx,
                    label: lbl,
                    parameter: ctl.parameter.clone(),
                    value: if ctl.control_type == 102 && ctl.value.abs() < 1e-6 {
                        1.0
                    } else {
                        ctl.value
                    },
                    control_type: ctl.control_type,
                    breadcrumb: crumb.clone(),
                });
            } else if ctl.control_type == 202 && !ctl.sub_parameters.is_empty() {
                let sub_p = &ctl.sub_parameters[0];
                if !sub_p.is_empty() {
                    let base_lbl = format_ctl_label(ctl, idx);
                    for k in 0..=10 {
                        let v = (k as f32) * 0.1;
                        out.push(MenuAction {
                            menu_id: mid,
                            menu_name: clean_menu_name.clone(),
                            ctl_index: idx,
                            label: format!("{}({}%)", base_lbl, k * 10),
                            parameter: sub_p.clone(),
                            value: v,
                            control_type: ctl.control_type,
                            breadcrumb: crumb.clone(),
                        });
                    }
                }
            }
        }
    }
    out
}

fn strip_rich_text_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        if ch == '<' {
            in_tag = true;
        } else if ch == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

fn format_ctl_label(ctl: &MenuControl, idx: usize) -> String {
    let stripped = strip_rich_text_tags(&ctl.name);
    let clean = sanitize_ui_label(&stripped, "");
    if !clean.is_empty() {
        return clean;
    }
    if let Some(digit) = ctl.parameter.split_whitespace().last() {
        if digit.len() == 1 && digit.chars().all(|c| c.is_ascii_digit()) {
            return digit.to_string();
        }
    }
    format!("第{}项", idx + 1)
}

fn detect_and_solve_menu_mazes(model: &AvatarBundleModel) -> Vec<V3Finding> {
    let cands = crate::solver_unlock::solve_submenu_maze_passwords(model);
    cands
        .into_iter()
        .map(|c| V3Finding {
            kind: "SubMenuMaze".to_string(),
            controller_path_id: 0,
            controller_slot: "Menu".to_string(),
            machine_index: 0,
            layer_name: c.menu_name.clone(),
            locked_state: 0,
            unlock_state: c.steps.len(),
            code_display: c.display_code,
            step_count: c.steps.len(),
            neg_rejections: c.verified_negative_rejections,
            route: c.menu_route,
            menu_name: c.menu_name,
            method: c.method,
            requires_contact: None,
            steps: c.steps,
        })
        .collect()
}

fn settle_single_machine_startup(
    model: &AvatarBundleModel,
    c_idx: usize,
    m: &ControllerMachine,
) -> (usize, bool, usize) {
    let mut params: HashMap<&str, f32> = HashMap::new();
    for (k, (_, v)) in &model.controllers[c_idx].param_defaults {
        params.insert(k.as_str(), *v);
    }
    for ep in &model.expr_params {
        params.insert(ep.name.as_str(), ep.default_value);
    }
    params.insert("IsLocal", 1.0);
    params.insert("AvatarVersion", 3.0);

    let mut cur = m.default_state;
    let mut loco_locked = false;
    let mut track_locked = 0usize;
    let mut visited = HashSet::new();
    visited.insert(cur);
    for _ in 0..12 {
        if let Some(st) = m.states.get(cur) {
            if let Some(ref l) = st.locomotion {
                loco_locked = l.disable_locomotion;
            }
            if let Some(ref t) = st.tracking {
                track_locked = t.locked_channels;
            }
            for op in &st.driver_ops {
                if op.op_type == 0 {
                    params.insert(op.dest_name.as_str(), op.value);
                }
            }
            let mut moved = false;
            for tr in &m.any_transitions {
                let Some(dst) = tr.dest_state else { continue };
                if dst == cur || tr.has_exit_time || tr.conditions.is_empty() {
                    continue;
                }
                let ok = tr.conditions.iter().all(|c| {
                    if c.mode == 5 {
                        return true;
                    }
                    let v = params
                        .get(c.param_name.as_str())
                        .copied()
                        .or_else(|| builtin_vrc_runtime_default(&c.param_name))
                        .unwrap_or(0.0);
                    eval_condition_scalar(c.mode, v, c.threshold)
                });
                if ok && visited.insert(dst) {
                    cur = dst;
                    moved = true;
                    break;
                }
            }
            if !moved {
                for tr in &st.transitions {
                    let Some(dst) = tr.dest_state else { continue };
                    if dst == cur {
                        continue;
                    }
                    let ok = tr.conditions.iter().all(|c| {
                        if c.mode == 5 {
                            return true;
                        }
                        let v = params
                            .get(c.param_name.as_str())
                            .copied()
                            .or_else(|| builtin_vrc_runtime_default(&c.param_name))
                            .unwrap_or(0.0);
                        eval_condition_scalar(c.mode, v, c.threshold)
                    });
                    if ok && visited.insert(dst) {
                        cur = dst;
                        moved = true;
                        break;
                    }
                }
            }
            if !moved {
                break;
            }
        } else {
            break;
        }
    }
    (cur, loco_locked, track_locked)
}

fn compute_guarded_distances(m: &ControllerMachine, start: usize) -> (Vec<u16>, Vec<bool>) {
    let n = m.states.len();
    let mut dist = vec![u16::MAX; n];
    let mut rej = vec![false; n];
    let mut q = VecDeque::new();
    if start < n {
        dist[start] = 0;
        q.push_back(start);
    }
    while let Some(u) = q.pop_front() {
        let du = dist[u];
        if du >= 20 {
            continue;
        }
        let st = &m.states[u];
        let u_has_reject = st.transitions.iter().any(|t| {
            t.dest_state != Some(u)
                && t.conditions
                    .iter()
                    .any(|c| c.mode == 7 || (c.mode != 5 && !is_builtin_vrc_param(&c.param_name)))
        }) && st.transitions.len() >= 2;
        for tr in &st.transitions {
            let Some(v) = tr.dest_state else { continue };
            if v >= n || v == u {
                continue;
            }
            let has_guard = tr
                .conditions
                .iter()
                .any(|c| c.mode != 5 && !is_builtin_vrc_param(&c.param_name));
            let nd = du + if has_guard { 1 } else { 0 };
            if nd < dist[v] {
                dist[v] = nd;
                rej[v] = rej[u] || u_has_reject;
                if has_guard {
                    q.push_back(v);
                } else {
                    q.push_front(v);
                }
            }
        }
    }
    (dist, rej)
}

fn max_incoming_distinct_params(m: &ControllerMachine, target: usize) -> usize {
    let mut best = 0usize;
    for tr in m
        .any_transitions
        .iter()
        .chain(m.states.iter().flat_map(|s| s.transitions.iter()))
    {
        if tr.dest_state == Some(target) {
            let cnt = tr
                .conditions
                .iter()
                .filter(|c| c.mode != 5 && !is_builtin_vrc_param(&c.param_name))
                .map(|c| c.param_name.as_str())
                .collect::<HashSet<_>>()
                .len();
            best = best.max(cnt);
        }
    }
    best
}

fn compute_subtree_vertex_counts(model: &AvatarBundleModel) -> (u64, HashMap<u32, (u64, usize)>) {
    let mut tf_to_parent: HashMap<i64, i64> = HashMap::new();
    let mut tf_to_hash: HashMap<i64, u32> = HashMap::new();
    let mut renderer_tfs: Vec<(i64, u64, usize)> = Vec::new();
    let mut total_verts = 0u64;
    for nodes in model.hierarchy.values() {
        for n in nodes {
            tf_to_parent.insert(n.transform_id, n.parent_transform_id);
            tf_to_hash.insert(n.transform_id, n.path_hash);
            if let Some(ref r) = n.renderer {
                if r.vertex_count > 0 {
                    let vc = r.vertex_count as u64;
                    total_verts = total_verts.saturating_add(vc);
                    renderer_tfs.push((n.transform_id, vc, r.bone_count));
                }
            }
        }
    }
    let mut out: HashMap<u32, (u64, usize)> = HashMap::new();
    for (mut tf, vc, bc) in renderer_tfs {
        let mut hops = 0usize;
        while hops < 32 {
            if let Some(&h) = tf_to_hash.get(&tf) {
                let e = out.entry(h).or_insert((0, 0));
                e.0 = e.0.saturating_add(vc);
                e.1 = e.1.max(bc);
            }
            match tf_to_parent.get(&tf).copied() {
                Some(p) if p != 0 && p != tf => {
                    tf = p;
                    hops += 1;
                }
                _ => break,
            }
        }
    }
    (total_verts, out)
}

fn state_visual_polarities(m: &ControllerMachine, st_idx: usize) -> HashMap<(u32, bool), bool> {
    let mut map = HashMap::new();
    if let Some(st) = m.states.get(st_idx) {
        for w in &st.anim_writes {
            if w.path_hash == 0 {
                continue;
            }
            if w.attribute_name == "m_IsActive" || w.attribute_name == "m_Enabled" {
                map.insert((w.path_hash, false), w.last_value > 0.5);
            } else if w.attribute_name == "m_LocalScale" {
                map.insert((w.path_hash, false), w.last_value.abs() > 0.01);
            } else if w.attribute_name.starts_with("blendShape.") {
                map.insert((w.path_hash, true), w.last_value > 50.0);
            }
        }
    }
    map
}

fn state_has_visual_lock_diff(
    model: &AvatarBundleModel,
    total_avatar_verts: u64,
    subtree_verts: &HashMap<u32, (u64, usize)>,
    start_pols: &HashMap<(u32, bool), bool>,
    st: &crate::vrca_model::ControllerState,
) -> bool {
    let major_thresh = (total_avatar_verts / 5).max(5_000);
    let mut target_written: HashSet<(u32, bool)> = HashSet::new();
    let mut restored_verts = 0u64;

    for w in &st.anim_writes {
        if w.path_hash == 0 {
            continue;
        }
        let Some(&(sv, _)) = subtree_verts.get(&w.path_hash) else {
            continue;
        };
        if sv == 0 {
            continue;
        }
        let (is_bs, pol) = if w.attribute_name == "m_IsActive" || w.attribute_name == "m_Enabled" {
            (false, w.last_value > 0.5)
        } else if w.attribute_name == "m_LocalScale" {
            (false, w.last_value.abs() > 0.01)
        } else if w.attribute_name.starts_with("blendShape.") {
            (true, w.last_value > 50.0)
        } else {
            continue;
        };
        target_written.insert((w.path_hash, is_bs));
        let start_pol = start_pols.get(&(w.path_hash, is_bs)).copied().unwrap_or_else(|| {
            if is_bs {
                false
            } else {
                model
                    .hierarchy
                    .get(&w.path_hash)
                    .map(|ns| {
                        ns.iter().any(|n| {
                            n.effective_initial_active
                                && (n.effective_scale[0].abs() > 0.01
                                    || n.effective_scale[1].abs() > 0.01
                                    || n.effective_scale[2].abs() > 0.01)
                        })
                    })
                    .unwrap_or(true)
            }
        });
        if start_pol == pol {
            continue;
        }
        if !is_bs && start_pol && !pol {

            return true;
        }
        if !is_bs && !start_pol && pol {

            restored_verts = restored_verts.saturating_add(sv);
        }
        if is_bs && start_pol && !pol && sv >= 24 {

            return true;
        }
    }

    if st.write_default_values {
        for (&(ph, is_bs), &spol) in start_pols {
            if is_bs || target_written.contains(&(ph, false)) {
                continue;
            }
            let Some(&(sv, _)) = subtree_verts.get(&ph) else {
                continue;
            };
            if sv == 0 {
                continue;
            }
            let init_vis = model
                .hierarchy
                .get(&ph)
                .map(|ns| {
                    ns.iter().any(|n| {
                        n.initial_active
                            && (n.local_scale[0].abs() > 0.01
                                || n.local_scale[1].abs() > 0.01
                                || n.local_scale[2].abs() > 0.01)
                    })
                })
                .unwrap_or(true);
            if init_vis != spol {
                if spol && !init_vis {
                    return true;
                }
                if !spol && init_vis {
                    restored_verts = restored_verts.saturating_add(sv);
                }
            }
        }
    }
    restored_verts >= major_thresh
}

fn build_clean_backward_slice(
    model: &AvatarBundleModel,
    goal_c: usize,
    goal_m: usize,
    param_writers: &HashMap<String, Vec<(usize, usize)>>,
) -> (Vec<(usize, usize)>, HashSet<String>) {
    let mut sliced: HashSet<(usize, usize)> = HashSet::new();
    let mut params: HashSet<String> = HashSet::new();
    let mut q: VecDeque<String> = VecDeque::new();

    let push_machine = |m: &ControllerMachine,
                        coord: (usize, usize),
                        sliced: &mut HashSet<(usize, usize)>,
                        params: &mut HashSet<String>,
                        q: &mut VecDeque<String>| {
        if !sliced.insert(coord) {
            return;
        }
        for tr in m
            .any_transitions
            .iter()
            .chain(m.states.iter().flat_map(|s| s.transitions.iter()))
        {
            for c in &tr.conditions {
                if c.mode != 5 && !c.param_name.is_empty() && params.insert(c.param_name.clone()) {
                    q.push_back(c.param_name.clone());
                }
            }
        }
        for st in &m.states {
            if let Some(ref tp) = st.time_param {
                if !tp.is_empty() && params.insert(tp.clone()) {
                    q.push_back(tp.clone());
                }
            }
            for br in &st.blend_reads {
                if !br.param_name.is_empty() && params.insert(br.param_name.clone()) {
                    q.push_back(br.param_name.clone());
                }
            }
            for w in &st.anim_writes {
                if w.path_hash == 0 && !w.attribute_name.is_empty() {
                    params.insert(w.attribute_name.clone());
                }
            }
            if st.driver_ops.len() <= 24 {
                for op in &st.driver_ops {
                    if !op.dest_name.is_empty() {
                        params.insert(op.dest_name.clone());
                    }
                    if op.op_type == 3
                        && !op.source_name.is_empty()
                        && params.insert(op.source_name.clone())
                    {
                        q.push_back(op.source_name.clone());
                    }
                }
            }
        }
    };

    push_machine(
        &model.controllers[goal_c].machines[goal_m],
        (goal_c, goal_m),
        &mut sliced,
        &mut params,
        &mut q,
    );

    while let Some(p) = q.pop_front() {
        if is_builtin_vrc_param(&p) || sliced.len() >= 24 {
            continue;
        }
        if let Some(ws) = param_writers.get(&p) {
            if ws.len() <= 12 {
                for &(wc, wm) in ws {
                    push_machine(
                        &model.controllers[wc].machines[wm],
                        (wc, wm),
                        &mut sliced,
                        &mut params,
                        &mut q,
                    );
                }
            }
        }
    }

    let mut ms: Vec<(usize, usize)> = sliced.into_iter().collect();
    ms.sort_unstable();
    (ms, params)
}

#[derive(Clone)]
struct V3Cond {
    mode: i32,
    p_idx: Option<usize>,
    th: f32,
}

#[derive(Clone)]
struct V3Trans {
    dst: usize,
    has_exit_time: bool,
    exit_time: f32,
    duration: f32,
    can_self: bool,
    conds: Vec<V3Cond>,
}

#[derive(Clone)]
struct V3Drv {
    op_type: i32,
    dst: usize,
    src: Option<usize>,
    val: f32,
    convert_range: bool,
    smin: f32,
    smax: f32,
    dmin: f32,
    dmax: f32,
}

#[derive(Clone)]
struct V3Aap {
    dst: usize,
    first_val: f32,
    last_val: f32,
    start_time: f32,
    stop_time: f32,
    cubic_keys: Vec<[f32; 5]>,
}

#[derive(Clone)]
struct V3State {
    trs: Vec<V3Trans>,
    drvs: Vec<V3Drv>,
    aaps: Vec<V3Aap>,
    time_param: Option<usize>,
    cycle_offset: f32,
}

#[derive(Clone)]
struct V3Machine {
    any_trs: Vec<V3Trans>,
    states: Vec<V3State>,
    default_state: usize,
}

#[derive(Clone)]
struct V3Snap {
    states: Vec<usize>,
    params: Vec<f32>,
}

struct V3Vm {
    machines: Vec<V3Machine>,
    param_idx: HashMap<String, usize>,
    initial_params: Vec<f32>,
    goal_pos: usize,
    goal_state: usize,
}

impl V3Vm {
    fn new(
        model: &AvatarBundleModel,
        sliced: &[(usize, usize)],
        relevant_params: &HashSet<String>,
        goal_coord: (usize, usize),
        goal_state: usize,
    ) -> Self {
        let mut pnames: Vec<String> = relevant_params.iter().cloned().collect();
        for b in ["IsLocal", "AvatarVersion", "Grounded", "Upright"] {
            if !pnames.iter().any(|x| x == b) {
                pnames.push(b.to_string());
            }
        }
        pnames.sort();
        let param_idx: HashMap<String, usize> = pnames
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), i))
            .collect();

        let mut expr_defs: HashMap<&str, f32> = HashMap::new();
        for ep in &model.expr_params {
            expr_defs.insert(&ep.name, ep.default_value);
        }
        let mut initial_params = vec![0.0f32; pnames.len()];
        for (i, pn) in pnames.iter().enumerate() {
            if let Some(bv) = builtin_vrc_runtime_default(pn) {
                initial_params[i] = bv;
                continue;
            }
            let mut cdef = None;
            for &(c_idx, _) in sliced {
                if let Some((_, v)) = model.controllers[c_idx].param_defaults.get(pn) {
                    cdef = Some(*v);
                    break;
                }
            }
            initial_params[i] = expr_defs.get(pn.as_str()).copied().or(cdef).unwrap_or(0.0);
        }

        let compile_tr = |t: &crate::vrca_model::StateTransition| -> Option<V3Trans> {
            let dst = t.dest_state?;
            Some(V3Trans {
                dst,
                has_exit_time: t.has_exit_time,
                exit_time: t.exit_time,
                duration: t.duration,
                can_self: t.can_transition_to_self,
                conds: t
                    .conditions
                    .iter()
                    .filter(|c| c.mode != 5)
                    .map(|c| V3Cond {
                        mode: c.mode,
                        p_idx: param_idx.get(&c.param_name).copied(),
                        th: c.threshold,
                    })
                    .collect(),
            })
        };

        let mut machines = Vec::with_capacity(sliced.len());
        let mut goal_pos = 0usize;
        for (pos, &(c_idx, m_idx)) in sliced.iter().enumerate() {
            if (c_idx, m_idx) == goal_coord {
                goal_pos = pos;
            }
            let m = &model.controllers[c_idx].machines[m_idx];
            let any_trs = m.any_transitions.iter().filter_map(compile_tr).collect();
            let states = m
                .states
                .iter()
                .map(|st| V3State {
                    trs: st.transitions.iter().filter_map(compile_tr).collect(),
                    drvs: st
                        .driver_ops
                        .iter()
                        .filter_map(|op| {
                            let dst = *param_idx.get(&op.dest_name)?;
                            let src = if op.op_type == 3 {
                                param_idx.get(&op.source_name).copied()
                            } else {
                                None
                            };
                            Some(V3Drv {
                                op_type: op.op_type,
                                dst,
                                src,
                                val: op.value,
                                convert_range: op.convert_range,
                                smin: op.source_min,
                                smax: op.source_max,
                                dmin: op.dest_min,
                                dmax: op.dest_max,
                            })
                        })
                        .collect(),
                    aaps: st
                        .anim_writes
                        .iter()
                        .filter(|w| w.path_hash == 0)
                        .filter_map(|w| {
                            let dst = *param_idx.get(&w.attribute_name)?;
                            Some(V3Aap {
                                dst,
                                first_val: w.first_value,
                                last_val: w.last_value,
                                start_time: w.clip_start_time,
                                stop_time: w.clip_stop_time,
                                cubic_keys: w.cubic_keys.clone(),
                            })
                        })
                        .collect(),
                    time_param: st
                        .time_param
                        .as_ref()
                        .and_then(|tp| param_idx.get(tp).copied()),
                    cycle_offset: st.cycle_offset,
                })
                .collect();
            machines.push(V3Machine {
                any_trs,
                states,
                default_state: m.default_state,
            });
        }

        Self {
            machines,
            param_idx,
            initial_params,
            goal_pos,
            goal_state,
        }
    }

    #[inline]
    fn conds_hold(conds: &[V3Cond], params: &[f32]) -> bool {
        conds.iter().all(|c| {
            let v = c.p_idx.map(|i| params[i]).unwrap_or(0.0);
            eval_condition_scalar(c.mode, v, c.th)
        })
    }

    fn eval_aap_val(aap: &V3Aap, norm_t: Option<f32>) -> f32 {
        let Some(nt) = norm_t else {
            return aap.last_val;
        };
        if aap.cubic_keys.is_empty() {
            return aap.last_val;
        }
        let span = (aap.stop_time - aap.start_time).max(1e-6);
        let t = aap.start_time + nt.clamp(0.0, 1.0) * span;
        let mut chosen = aap.cubic_keys[0];
        for &k in &aap.cubic_keys {
            if k[0] <= t + 1e-6 {
                chosen = k;
            } else {
                break;
            }
        }
        let dt = (t - chosen[0]).max(0.0);
        chosen[1] * dt * dt * dt + chosen[2] * dt * dt + chosen[3] * dt + chosen[4]
    }

    fn apply_all_state_aaps(&self, snap: &mut V3Snap) -> bool {
        let mut changed = false;
        for (pos, m) in self.machines.iter().enumerate() {
            let Some(st) = m.states.get(snap.states[pos]) else {
                continue;
            };
            if st.aaps.is_empty() {
                continue;
            }
            let norm_t = st.time_param.map(|tp| snap.params[tp] + st.cycle_offset);
            for aap in &st.aaps {
                let v = Self::eval_aap_val(aap, norm_t);
                if (snap.params[aap.dst] - v).abs() > 1e-5 {
                    snap.params[aap.dst] = v;
                    changed = true;
                }
            }
        }
        changed
    }

    fn exec_entry(&self, pos: usize, st_idx: usize, params: &mut [f32]) {
        let Some(st) = self.machines[pos].states.get(st_idx) else {
            return;
        };
        for op in &st.drvs {
            match op.op_type {
                0 => params[op.dst] = op.val,
                1 => params[op.dst] += op.val,
                3 => {
                    if let Some(si) = op.src {
                        let mut v = params[si];
                        if op.convert_range && (op.smax - op.smin).abs() > 1e-9 {
                            let t = (v - op.smin) / (op.smax - op.smin);
                            v = op.dmin + t * (op.dmax - op.dmin);
                        }
                        params[op.dst] = v;
                    }
                }
                _ => {}
            }
        }
        let norm_t = st.time_param.map(|tp| params[tp] + st.cycle_offset);
        for aap in &st.aaps {
            params[aap.dst] = Self::eval_aap_val(aap, norm_t);
        }
    }

    fn settle_instant(&self, snap: &mut V3Snap, max_ticks: usize) {
        let n = self.machines.len();
        let mut fired_any: Vec<HashSet<usize>> = vec![HashSet::new(); n];
        let mut fired_unc: Vec<HashSet<(usize, usize)>> = vec![HashSet::new(); n];
        for _ in 0..max_ticks {
            let mut changed = self.apply_all_state_aaps(snap);
            for (pos, m) in self.machines.iter().enumerate() {
                let cur = snap.states[pos];
                let mut nxt = None;
                for tr in &m.any_trs {
                    if tr.dst == cur && !tr.can_self {
                        continue;
                    }
                    if !tr.has_exit_time
                        && !tr.conds.is_empty()
                        && !fired_any[pos].contains(&tr.dst)
                        && Self::conds_hold(&tr.conds, &snap.params)
                    {
                        fired_any[pos].insert(tr.dst);
                        nxt = Some(tr.dst);
                        break;
                    }
                }
                if nxt.is_none() {
                    if let Some(st) = m.states.get(cur) {
                        for tr in &st.trs {
                            if tr.dst == cur || tr.has_exit_time {
                                continue;
                            }
                            if tr.conds.is_empty() {
                                if fired_unc[pos].insert((cur, tr.dst)) {
                                    nxt = Some(tr.dst);
                                    break;
                                }
                                continue;
                            }
                            if Self::conds_hold(&tr.conds, &snap.params) {
                                nxt = Some(tr.dst);
                                break;
                            }
                        }
                    }
                }
                if let Some(dst) = nxt {
                    snap.states[pos] = dst;
                    self.exec_entry(pos, dst, &mut snap.params);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }

    fn settle_cycle(&self, snap: &mut V3Snap, hold_timed_traps: bool) {
        self.settle_instant(snap, 24);
        let mut moved = false;
        for (pos, m) in self.machines.iter().enumerate() {
            let cur = snap.states[pos];
            if let Some(st) = m.states.get(cur) {
                for tr in &st.trs {
                    if tr.dst == cur || !tr.has_exit_time {
                        continue;
                    }
                    if hold_timed_traps
                        && tr.conds.is_empty()
                        && (tr.duration >= 0.5 || tr.exit_time > 2.5)
                    {
                        continue;
                    }
                    if tr.conds.is_empty() || Self::conds_hold(&tr.conds, &snap.params) {
                        snap.states[pos] = tr.dst;
                        self.exec_entry(pos, tr.dst, &mut snap.params);
                        moved = true;
                        break;
                    }
                }
            }
        }
        if moved {
            self.settle_instant(snap, 24);
        }
    }

    fn boot(&self, hold_timed_traps: bool) -> V3Snap {
        let mut snap = V3Snap {
            states: self.machines.iter().map(|m| m.default_state).collect(),
            params: self.initial_params.clone(),
        };
        for pos in 0..self.machines.len() {
            self.exec_entry(pos, snap.states[pos], &mut snap.params);
        }
        for _ in 0..4 {
            let before = snap.states.clone();
            self.settle_cycle(&mut snap, hold_timed_traps);
            if snap.states == before {
                break;
            }
        }
        snap
    }

    fn apply_action(
        &self,
        base: &V3Snap,
        act: &MenuAction,
        release_btn: bool,
        hold_timed_traps: bool,
    ) -> V3Snap {
        let mut snap = base.clone();
        if let Some(&pi) = self.param_idx.get(&act.parameter) {
            if act.control_type == 101 {
                snap.params[pi] = act.value;
                self.settle_instant(&mut snap, 24);
                if release_btn {
                    snap.params[pi] = 0.0;
                }
                self.settle_cycle(&mut snap, hold_timed_traps);
            } else if act.control_type == 102 {
                if (snap.params[pi] - act.value).abs() < 1e-4 {
                    snap.params[pi] = 0.0;
                } else {
                    snap.params[pi] = act.value;
                }
                self.settle_cycle(&mut snap, hold_timed_traps);
            } else {
                snap.params[pi] = act.value;
                self.settle_cycle(&mut snap, hold_timed_traps);
            }
        }
        snap
    }

    #[inline]
    fn is_goal(&self, snap: &V3Snap) -> bool {
        snap.states[self.goal_pos] == self.goal_state
    }
}

fn extract_unified_target_plans(
    model: &AvatarBundleModel,
    vm: &V3Vm,
    boot: &V3Snap,
    sliced: &[(usize, usize)],
    goal_coord: (usize, usize),
    goal_state: usize,
) -> Vec<TargetPlan> {
    let mut plans = Vec::new();

    let gm = &model.controllers[goal_coord.0].machines[goal_coord.1];
    let start_st = boot.states[vm.goal_pos];
    for tr in gm
        .any_transitions
        .iter()
        .chain(gm.states.iter().flat_map(|s| s.transitions.iter()))
    {
        if tr.dest_state == Some(goal_state) {
            let conj: Vec<(usize, i32, f32)> = tr
                .conditions
                .iter()
                .filter(|c| c.mode != 5 && !is_builtin_vrc_param(&c.param_name))
                .filter_map(|c| Some((*vm.param_idx.get(&c.param_name)?, c.mode, c.threshold)))
                .collect();
            if conj.len() >= 2 {
                plans.push(TargetPlan::Conjunction(conj));
            }
        }
    }

    if gm.states.len() <= 64 {
        let mut gm_targets = HashSet::new();
        gm_targets.insert(goal_state);
        for conj in symbolic_simple_path_conjunctions(
            gm,
            start_st,
            &gm_targets,
            &vm.param_idx,
            &vm.initial_params,
        ) {
            plans.push(TargetPlan::Conjunction(conj));
        }
    }

    let menu_param_idxs: HashSet<usize> = vm
        .param_idx
        .iter()
        .filter(|(pn, _)| {
            model.menus.values().any(|menu| {
                menu.controls.iter().any(|c| {
                    c.parameter == **pn || c.sub_parameters.iter().any(|sp| sp == *pn)
                })
            })
        })
        .map(|(_, &i)| i)
        .collect();
    if let Some(steps) = find_shortest_guarded_edge_sequence(
        gm,
        start_st,
        goal_state,
        &vm.param_idx,
        Some((&menu_param_idxs, &boot.params)),
    ) {
        if steps.len() >= 2 {
            plans.push(TargetPlan::SequentialEdges {
                m_pos: vm.goal_pos,
                steps,
            });
        }
    }
    if let Some(steps) =
        find_shortest_guarded_edge_sequence(gm, start_st, goal_state, &vm.param_idx, None)
    {
        if steps.len() >= 2 {
            plans.push(TargetPlan::SequentialEdges {
                m_pos: vm.goal_pos,
                steps,
            });
        }
    }

    let mut ext_wanted_pols: HashSet<(&str, i32)> = HashSet::new();
    for tr in gm
        .any_transitions
        .iter()
        .chain(gm.states.iter().flat_map(|s| s.transitions.iter()))
    {
        if tr.dest_state == Some(goal_state) {
            for c in &tr.conditions {
                if c.mode != 5 && !is_builtin_vrc_param(&c.param_name) {
                    let pol = if c.mode == 1
                        || (c.mode == 6 && c.threshold > 0.5)
                        || (c.mode == 3 && c.threshold >= 0.0)
                    {
                        1
                    } else {
                        0
                    };
                    ext_wanted_pols.insert((&c.param_name, pol));
                }
            }
        }
    }

    let mut param_read_in_slice: HashSet<&str> = HashSet::new();
    for &(c_idx, m_idx) in sliced {
        let m = &model.controllers[c_idx].machines[m_idx];
        for tr in m
            .any_transitions
            .iter()
            .chain(m.states.iter().flat_map(|s| s.transitions.iter()))
        {
            for c in &tr.conditions {
                if c.mode != 5 && !is_builtin_vrc_param(&c.param_name) {
                    param_read_in_slice.insert(c.param_name.as_str());
                }
            }
        }
        for st in &m.states {
            if let Some(ref tp) = st.time_param {
                if !tp.is_empty() && !is_builtin_vrc_param(tp) {
                    param_read_in_slice.insert(tp.as_str());
                }
            }
        }
    }

    for (pos, &(c_idx, m_idx)) in sliced.iter().enumerate() {
        if (c_idx, m_idx) == goal_coord {
            continue;
        }
        let um = &model.controllers[c_idx].machines[m_idx];
        let u_start = boot.states[pos];
        let (u_dist, u_rej) = compute_guarded_distances(um, u_start);
        let mut direct_targets = HashSet::new();
        let mut other_targets = HashSet::new();
        for st in &um.states {
            if st.index == u_start || st.driver_ops.len() > 24 {
                continue;
            }
            let writes_to_goal = st.driver_ops.iter().any(|op| {
                (op.op_type == 0 || op.op_type == 1)
                    && ((ext_wanted_pols.contains(&(op.dest_name.as_str(), 1)) && op.value > 0.5)
                        || (ext_wanted_pols.contains(&(op.dest_name.as_str(), 0))
                            && op.value <= 0.5))
            }) || st.anim_writes.iter().any(|w| {
                w.path_hash == 0
                    && ((ext_wanted_pols.contains(&(w.attribute_name.as_str(), 1))
                        && w.last_value > 0.5)
                        || (ext_wanted_pols.contains(&(w.attribute_name.as_str(), 0))
                            && w.last_value <= 0.5))
            });
            if writes_to_goal {
                direct_targets.insert(st.index);
                continue;
            }
            let writes_rel_drv = st.driver_ops.iter().any(|op| {
                (op.op_type == 0 || op.op_type == 1)
                    && param_read_in_slice.contains(op.dest_name.as_str())
            });
            let writes_rel_aap = st.anim_writes.iter().any(|w| {
                w.path_hash == 0 && param_read_in_slice.contains(w.attribute_name.as_str())
            });
            if !writes_rel_drv && !writes_rel_aap {
                continue;
            }
            let max_in = max_incoming_distinct_params(um, st.index);
            if (u_dist[st.index] != u16::MAX && u_dist[st.index] >= 2 && u_rej[st.index])
                || max_in >= 2
            {
                other_targets.insert(st.index);
            }
        }
        let targets = if !direct_targets.is_empty() {
            direct_targets
        } else {
            other_targets
        };
        if targets.is_empty() {
            continue;
        }
        if um.states.len() <= 64 {
            for conj in symbolic_simple_path_conjunctions(
                um,
                u_start,
                &targets,
                &vm.param_idx,
                &vm.initial_params,
            ) {
                plans.push(TargetPlan::Conjunction(conj));
            }
        }
        for &t_st in &targets {

            for tr in um
                .any_transitions
                .iter()
                .chain(um.states.iter().flat_map(|s| s.transitions.iter()))
            {
                if tr.dest_state == Some(t_st) {
                    let conj: Vec<(usize, i32, f32)> = tr
                        .conditions
                        .iter()
                        .filter(|c| c.mode != 5 && !is_builtin_vrc_param(&c.param_name))
                        .filter_map(|c| Some((*vm.param_idx.get(&c.param_name)?, c.mode, c.threshold)))
                        .collect();
                    if conj.len() >= 2 {
                        plans.push(TargetPlan::Conjunction(conj));
                    }
                }
            }
            if let Some(steps) = find_shortest_guarded_edge_sequence(
                um,
                u_start,
                t_st,
                &vm.param_idx,
                Some((&menu_param_idxs, &boot.params)),
            ) {
                if steps.len() >= 2 {
                    plans.push(TargetPlan::SequentialEdges {
                        m_pos: pos,
                        steps,
                    });
                }
            }
            if let Some(steps) =
                find_shortest_guarded_edge_sequence(um, u_start, t_st, &vm.param_idx, None)
            {
                if steps.len() >= 2 {
                    plans.push(TargetPlan::SequentialEdges {
                        m_pos: pos,
                        steps,
                    });
                }
            }
        }
    }

    plans.sort_by_key(|p| match p {
        TargetPlan::Conjunction(c) => (0usize, c.len()),
        TargetPlan::SequentialEdges { steps, .. } => (1usize, steps.len()),
    });
    plans
}

fn find_shortest_guarded_edge_sequence(
    m: &ControllerMachine,
    start: usize,
    goal: usize,
    param_idx: &HashMap<String, usize>,
    menu_filter: Option<(&HashSet<usize>, &[f32])>,
) -> Option<Vec<(usize, Vec<(usize, i32, f32)>)>> {
    let n = m.states.len();
    if start >= n || goal >= n || start == goal {
        return None;
    }
    let mut parent: Vec<Option<(usize, Vec<(usize, i32, f32)>)>> = vec![None; n];
    let mut visited = vec![false; n];
    let mut q = VecDeque::new();
    visited[start] = true;
    q.push_back(start);

    while let Some(u) = q.pop_front() {
        if u == goal {
            break;
        }
        for tr in &m.states[u].transitions {
            let Some(v) = tr.dest_state else { continue };
            if v >= n || visited[v] {
                continue;
            }
            let conds: Vec<(usize, i32, f32)> = tr
                .conditions
                .iter()
                .filter(|c| c.mode != 5 && !is_builtin_vrc_param(&c.param_name))
                .filter_map(|c| Some((*param_idx.get(&c.param_name)?, c.mode, c.threshold)))
                .collect();
            if let Some((menu_pis, boot_params)) = menu_filter {

                let blocked_by_non_menu = conds.iter().any(|&(pi, mode, th)| {
                    !menu_pis.contains(&pi)
                        && !eval_condition_scalar(mode, boot_params.get(pi).copied().unwrap_or(0.0), th)
                });
                if blocked_by_non_menu {
                    continue;
                }
            }
            visited[v] = true;
            parent[v] = Some((u, conds));
            q.push_back(v);
        }
    }
    if !visited[goal] {
        return None;
    }
    let mut rev_seq = Vec::new();
    let mut cur = goal;
    while cur != start {
        let (p, conds) = parent[cur].as_ref()?;
        if !conds.is_empty() {
            rev_seq.push((cur, conds.clone()));
        }
        cur = *p;
    }
    rev_seq.reverse();
    Some(rev_seq)
}

fn symbolic_simple_path_conjunctions(
    m: &ControllerMachine,
    start: usize,
    targets: &HashSet<usize>,
    param_idx: &HashMap<String, usize>,
    initial_params: &[f32],
) -> Vec<Vec<(usize, i32, f32)>> {
    if targets.contains(&start) {
        return Vec::new();
    }
    let mut self_written: HashSet<usize> = HashSet::new();
    for st in &m.states {
        for op in &st.driver_ops {
            if op.op_type == 0 {
                if let Some(&pi) = param_idx.get(&op.dest_name) {
                    self_written.insert(pi);
                }
            }
        }
    }

    let mut stack: Vec<(usize, u64, BTreeMap<usize, (f32, f32)>, usize)> = Vec::new();
    let mut visited: HashSet<(usize, Vec<(usize, i32, i32)>)> = HashSet::new();
    let init_mask = if start < 64 { 1u64 << start } else { 0 };
    stack.push((start, init_mask, BTreeMap::new(), 0));
    visited.insert((start, Vec::new()));

    let mut out = Vec::new();
    let mut expanded = 0usize;
    while let Some((u, mask, ivs, depth)) = stack.pop() {
        if depth >= 14 || expanded >= 32_768 || out.len() >= 8 {
            break;
        }
        expanded += 1;
        let Some(st) = m.states.get(u) else { continue };
        let mut st_self: HashMap<usize, f32> = HashMap::new();
        for op in &st.driver_ops {
            if op.op_type == 0 {
                if let Some(&pi) = param_idx.get(&op.dest_name) {
                    st_self.insert(pi, op.value);
                }
            }
        }
        for tr in st.transitions.iter().rev() {
            let Some(v) = tr.dest_state else { continue };
            if v == u || (v < 64 && (mask & (1u64 << v)) != 0) {
                continue;
            }
            let mut niv = ivs.clone();
            let mut ok = true;
            for c in &tr.conditions {
                if c.mode == 5 || is_builtin_vrc_param(&c.param_name) {
                    continue;
                }
                let Some(&pi) = param_idx.get(&c.param_name) else {
                    continue;
                };
                if self_written.contains(&pi) {
                    let sv = st_self
                        .get(&pi)
                        .copied()
                        .unwrap_or_else(|| initial_params.get(pi).copied().unwrap_or(0.0));
                    if !eval_condition_scalar(c.mode, sv, c.threshold) {
                        ok = false;
                        break;
                    }
                    continue;
                }
                let e = niv.entry(pi).or_insert((f32::NEG_INFINITY, f32::INFINITY));
                match c.mode {
                    1 => e.0 = e.0.max(0.5),
                    2 => e.1 = e.1.min(0.5),
                    3 => e.0 = e.0.max(c.threshold + 1e-4),
                    4 => e.1 = e.1.min(c.threshold - 1e-4),
                    6 => {
                        e.0 = e.0.max(c.threshold);
                        e.1 = e.1.min(c.threshold);
                    }
                    _ => {}
                }
                if e.0 > e.1 || (e.0.is_finite() && e.1.is_finite() && e.0.ceil() > e.1.floor()) {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }
            if targets.contains(&v) {
                let mut conj = Vec::new();
                for (&pi, &(lo, hi)) in &niv {
                    if lo.is_finite() && hi.is_finite() {
                        conj.push((pi, 6, ((lo + hi) * 0.5).round()));
                    } else if lo.is_finite() {
                        conj.push((pi, 3, lo - 1e-4));
                    } else if hi.is_finite() {
                        conj.push((pi, 4, hi + 1e-4));
                    }
                }
                if conj.len() >= 2 {
                    out.push(conj);
                    if out.len() >= 8 {
                        break;
                    }
                }
                continue;
            }
            let sig: Vec<(usize, i32, i32)> = niv
                .iter()
                .map(|(&k, &(lo, hi))| {
                    (
                        k,
                        if lo.is_finite() { (lo * 10.0).round() as i32 } else { i32::MIN },
                        if hi.is_finite() { (hi * 10.0).round() as i32 } else { i32::MAX },
                    )
                })
                .collect();
            if visited.insert((v, sig)) {
                let nmask = if v < 64 { mask | (1u64 << v) } else { mask };
                stack.push((v, nmask, niv, depth + 1));
            }
        }
    }
    out
}

struct SolvedSeq {
    code_display: String,
    step_count: usize,
    neg_rejections: usize,
    route: String,
    menu_name: String,
    method: String,
    requires_contact: Option<String>,
    steps: Vec<PasswordStep>,
}

fn solve_with_unified_plans(
    model: &AvatarBundleModel,
    vm: &V3Vm,
    sliced: &[(usize, usize)],
    goal_coord: (usize, usize),
    goal_state: usize,
    actions: &[&MenuAction],
    all_actions: &[MenuAction],
    relevant_params: &HashSet<String>,
    effect_kind: &str,
    deadline: Instant,
) -> Option<SolvedSeq> {

    let mut boot_modes: Vec<(V3Snap, bool, Option<String>)> = Vec::new();
    let normal_boot = vm.boot(false);
    if !vm.is_goal(&normal_boot) {
        boot_modes.push((normal_boot.clone(), false, None));
    }
    let trap_boot = vm.boot(true);
    if trap_boot.states != normal_boot.states && !vm.is_goal(&trap_boot) {
        boot_modes.push((
            trap_boot,
            true,
            Some("延时自锁窗口内操作".to_string()),
        ));
    }

    let mut seen_cp = HashSet::new();
    for ct in &model.contacts {
        if ct.is_receiver
            && !ct.parameter.is_empty()
            && relevant_params.contains(&ct.parameter)
            && seen_cp.insert(ct.parameter.clone())
        {
            if let Some(&pi) = vm.param_idx.get(&ct.parameter) {
                let mut seen_cb: HashSet<Vec<usize>> = HashSet::new();

                for hold_cycles in [1usize, 2, 4] {
                    let mut cb = V3Snap {
                        states: vm.machines.iter().map(|m| m.default_state).collect(),
                        params: vm.initial_params.clone(),
                    };
                    cb.params[pi] = 1.0;
                    for pos in 0..vm.machines.len() {
                        vm.exec_entry(pos, cb.states[pos], &mut cb.params);
                    }
                    for _ in 0..hold_cycles {
                        vm.settle_cycle(&mut cb, false);
                    }
                    if hold_cycles == 4 && !vm.is_goal(&cb) && seen_cb.insert(cb.states.clone()) {
                        boot_modes.push((cb.clone(), false, Some(ct.parameter.clone())));
                    }
                    cb.params[pi] = 0.0;
                    for _ in 0..4 {
                        let before = cb.states.clone();
                        vm.settle_cycle(&mut cb, false);
                        if cb.states == before {
                            break;
                        }
                    }
                    if !vm.is_goal(&cb)
                        && (cb.states != normal_boot.states || cb.params != normal_boot.params)
                        && seen_cb.insert(cb.states.clone())
                    {
                        boot_modes.push((cb, false, Some(ct.parameter.clone())));
                    }
                }
            }
            if seen_cp.len() >= 4 {
                break;
            }
        }
    }

    for (boot, hold_traps, contact_note) in boot_modes {
        if Instant::now() >= deadline {
            break;
        }
        let plans = extract_unified_target_plans(model, vm, &boot, sliced, goal_coord, goal_state);
        let mut best_for_boot: Option<SolvedSeq> = None;
        let is_better = |cand: &SolvedSeq, cur: &Option<SolvedSeq>| -> bool {
            match cur {
                None => true,
                Some(b) => {
                    cand.step_count < b.step_count
                        || (cand.step_count == b.step_count && cand.neg_rejections > b.neg_rejections)
                }
            }
        };
        for &release_btn in &[true, false] {
            for plan in &plans {
                if Instant::now() >= deadline {
                    break;
                }
                let seq_opt = match plan {
                    TargetPlan::SequentialEdges { m_pos, steps } => {
                        synthesize_sequential(vm, &boot, *m_pos, steps, actions, release_btn, hold_traps)
                    }
                    TargetPlan::Conjunction(conj) => {
                        synthesize_conjunction(vm, &boot, conj, actions, release_btn, hold_traps, deadline)
                    }
                };
                if let Some(seq) = seq_opt {
                    if let Some(verified) = verify_and_format(
                        vm,
                        &boot,
                        actions,
                        all_actions,
                        &seq,
                        release_btn,
                        hold_traps,
                        effect_kind,
                        contact_note.clone(),
                    ) {
                        if is_better(&verified, &best_for_boot) {
                            best_for_boot = Some(verified);
                        }
                    }
                }
            }

            if best_for_boot.is_none() && Instant::now() < deadline {
                if let Some(seq) =
                    solve_with_goal_distance_astar(vm, &boot, actions, release_btn, hold_traps, deadline)
                {
                    if let Some(verified) = verify_and_format(
                        vm,
                        &boot,
                        actions,
                        all_actions,
                        &seq,
                        release_btn,
                        hold_traps,
                        effect_kind,
                        contact_note.clone(),
                    ) {
                        if is_better(&verified, &best_for_boot) {
                            best_for_boot = Some(verified);
                        }
                    }
                }
            }
        }
        if let Some(best) = best_for_boot {
            return Some(best);
        }
    }
    None
}

fn solve_with_goal_distance_astar(
    vm: &V3Vm,
    boot: &V3Snap,
    actions: &[&MenuAction],
    release_btn: bool,
    hold_traps: bool,
    deadline: Instant,
) -> Option<Vec<usize>> {

    let gm = &vm.machines[vm.goal_pos];
    let n = gm.states.len();
    let mut rev_adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (u, st) in gm.states.iter().enumerate() {
        for tr in &st.trs {
            if tr.dst < n && tr.dst != u {
                rev_adj[tr.dst].push(u);
            }
        }
    }
    let mut dist = vec![20usize; n];
    if vm.goal_state < n {
        dist[vm.goal_state] = 0;
        let mut q = VecDeque::new();
        q.push_back(vm.goal_state);
        while let Some(v) = q.pop_front() {
            for &u in &rev_adj[v] {
                if dist[u] > dist[v] + 1 {
                    dist[u] = dist[v] + 1;
                    q.push_back(u);
                }
            }
        }
    }

    let mut by_param: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut by_menu: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    for (i, a) in actions.iter().enumerate() {
        by_param.entry(a.parameter.as_str()).or_default().push(i);
        by_menu.entry(a.menu_id).or_default().push(i);
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for g in by_param.into_values() {
        if g.len() >= 2 && g.len() <= 16 && !groups.contains(&g) {
            groups.push(g);
        }
    }
    if actions.len() <= 16 {
        let all_g: Vec<usize> = (0..actions.len()).collect();
        if all_g.len() >= 2 && !groups.contains(&all_g) {
            groups.push(all_g);
        }
    }
    for g in by_menu.into_values() {
        if g.len() >= 2 && g.len() <= 16 && !groups.contains(&g) {
            groups.push(g);
        }
    }

    let snap_sig = |s: &V3Snap| -> (Vec<usize>, Vec<i32>) {
        (
            s.states.clone(),
            s.params.iter().map(|v| (v * 100.0).round() as i32).collect(),
        )
    };

    for grp in groups {
        if Instant::now() >= deadline {
            break;
        }
        let mut heap: std::collections::BinaryHeap<std::cmp::Reverse<(usize, usize, usize)>> =
            std::collections::BinaryHeap::new();
        let mut nodes: Vec<(V3Snap, Vec<usize>)> = vec![(boot.clone(), Vec::new())];
        let mut visited: HashSet<(Vec<usize>, Vec<i32>)> = HashSet::new();
        visited.insert(snap_sig(boot));
        let h0 = dist.get(boot.states[vm.goal_pos]).copied().unwrap_or(20);
        heap.push(std::cmp::Reverse((h0 * 2, 0, 0)));

        let mut expanded = 0usize;
        while let Some(std::cmp::Reverse((_, g, nid))) = heap.pop() {
            if expanded >= 1500 || Instant::now() >= deadline {
                break;
            }
            if g >= 12 {
                continue;
            }
            expanded += 1;
            let (cur, seq) = nodes[nid].clone();
            for &ai in &grp {
                let nxt = vm.apply_action(&cur, actions[ai], release_btn, hold_traps);
                if vm.is_goal(&nxt) {
                    let mut ans = seq.clone();
                    ans.push(ai);
                    return Some(ans);
                }
                if visited.insert(snap_sig(&nxt)) {
                    let h = dist.get(nxt.states[vm.goal_pos]).copied().unwrap_or(20);
                    let mut nseq = seq.clone();
                    nseq.push(ai);
                    let next_id = nodes.len();
                    nodes.push((nxt, nseq));
                    heap.push(std::cmp::Reverse((g + 1 + h * 2, g + 1, next_id)));
                }
            }
        }
    }
    None
}

fn synthesize_sequential(
    vm: &V3Vm,
    boot: &V3Snap,
    m_pos: usize,
    steps: &[(usize, Vec<(usize, i32, f32)>)],
    actions: &[&MenuAction],
    release_btn: bool,
    hold_traps: bool,
) -> Option<Vec<usize>> {
    let mut cur = boot.clone();
    let mut seq = Vec::with_capacity(steps.len());
    let state_rank: HashMap<usize, usize> = steps
        .iter()
        .enumerate()
        .map(|(idx, (dst, _))| (*dst, idx))
        .collect();

    for (step_idx, (_dst, conds)) in steps.iter().enumerate() {
        if vm.is_goal(&cur) {
            break;
        }

        if let Some(&cur_rank) = state_rank.get(&cur.states[m_pos]) {
            if cur_rank >= step_idx {
                continue;
            }
        }

        let mut chosen = None;
        for (ai, act) in actions.iter().enumerate() {
            let Some(&pi) = vm.param_idx.get(&act.parameter) else {
                continue;
            };
            let matches_edge = conds.iter().any(|&(ci, mode, th)| {
                ci == pi && eval_condition_scalar(mode, act.value, th)
            });
            if !matches_edge {
                continue;
            }
            let nxt = vm.apply_action(&cur, act, release_btn, hold_traps);
            if vm.is_goal(&nxt) {
                seq.push(ai);
                return Some(seq);
            }
            if state_rank
                .get(&nxt.states[m_pos])
                .map(|&r| r >= step_idx)
                .unwrap_or(false)
            {
                chosen = Some((ai, nxt));
                break;
            }
            if chosen.is_none() && (nxt.states != cur.states || nxt.params != cur.params) {
                chosen = Some((ai, nxt));
            }
        }
        let (ai, nxt) = chosen?;
        seq.push(ai);
        cur = nxt;
    }
    if vm.is_goal(&cur) {
        Some(seq)
    } else {
        None
    }
}

fn synthesize_copy_chain_conjunction(
    vm: &V3Vm,
    boot: &V3Snap,
    conj: &[(usize, i32, f32)],
    actions: &[&MenuAction],
    release_btn: bool,
    hold_traps: bool,
) -> Option<Vec<usize>> {

    let mut copy_from: HashMap<usize, Vec<usize>> = HashMap::new();
    for m in &vm.machines {
        for st in &m.states {
            for op in &st.drvs {
                if op.op_type == 3 {
                    if let Some(si) = op.src {
                        if si != op.dst {
                            let e = copy_from.entry(op.dst).or_default();
                            if !e.contains(&si) {
                                e.push(si);
                            }
                        }
                    }
                }
            }
        }
    }
    if copy_from.is_empty() {
        return None;
    }

    let conj_map: HashMap<usize, (i32, f32)> = conj.iter().map(|&(p, m, t)| (p, (m, t))).collect();
    let mut depth_in_chain: Vec<(usize, usize, i32, f32)> = Vec::new();
    for &(pi, mode, th) in conj {

        let mut cur = pi;
        let mut d = 0usize;
        let mut seen = HashSet::new();
        seen.insert(cur);
        while let Some(srcs) = copy_from.get(&cur) {
            if let Some(&prev) = srcs.iter().find(|s| conj_map.contains_key(s) && !seen.contains(s)) {
                seen.insert(prev);
                cur = prev;
                d += 1;
            } else {
                break;
            }
        }
        depth_in_chain.push((d, pi, mode, th));
    }

    let max_d = depth_in_chain.iter().map(|x| x.0).max().unwrap_or(0);
    if max_d == 0 {
        return None;
    }

    depth_in_chain.sort_by(|a, b| b.0.cmp(&a.0));

    let head_slot = depth_in_chain.last()?.1;
    let mut input_params: HashSet<usize> = HashSet::new();
    input_params.insert(head_slot);
    if let Some(srcs) = copy_from.get(&head_slot) {
        for &s in srcs {
            input_params.insert(s);
        }
    }

    let mut seq = Vec::new();
    let mut cur = boot.clone();
    for &(_, _pi, mode, th) in &depth_in_chain {
        let mut chosen = None;

        for (ai, act) in actions.iter().enumerate() {
            if let Some(&api) = vm.param_idx.get(&act.parameter) {
                if input_params.contains(&api) && eval_condition_scalar(mode, act.value, th) {
                    let nxt = vm.apply_action(&cur, act, release_btn, hold_traps);
                    chosen = Some((ai, nxt));
                    break;
                }
            }
        }

        if chosen.is_none() {
            for (ai, act) in actions.iter().enumerate() {
                let nxt = vm.apply_action(&cur, act, release_btn, hold_traps);
                if eval_condition_scalar(mode, nxt.params[head_slot], th) {
                    chosen = Some((ai, nxt));
                    break;
                }
            }
        }
        let (ai, nxt) = chosen?;
        seq.push(ai);
        cur = nxt;
        if vm.is_goal(&cur) {
            return Some(seq);
        }
    }

    for (ai, act) in actions.iter().enumerate() {
        let nxt = vm.apply_action(&cur, act, release_btn, hold_traps);
        if vm.is_goal(&nxt) {
            seq.push(ai);
            return Some(seq);
        }
    }
    None
}

fn synthesize_direct_conjunction(
    vm: &V3Vm,
    boot: &V3Snap,
    conj: &[(usize, i32, f32)],
    actions: &[&MenuAction],
    release_btn: bool,
    hold_traps: bool,
) -> Option<Vec<usize>> {
    let mut cur = boot.clone();
    let mut seq = Vec::new();
    for &(pi, mode, th) in conj {
        if eval_condition_scalar(mode, cur.params[pi], th) {
            continue;
        }
        let mut chosen = None;
        for (ai, act) in actions.iter().enumerate() {
            if vm.param_idx.get(&act.parameter).copied() == Some(pi)
                && eval_condition_scalar(mode, act.value, th)
            {
                let nxt = vm.apply_action(&cur, act, release_btn, hold_traps);
                chosen = Some((ai, nxt));
                break;
            }
        }
        let (ai, nxt) = chosen?;
        seq.push(ai);
        cur = nxt;
        if vm.is_goal(&cur) {
            return Some(seq);
        }
    }
    if vm.is_goal(&cur) {
        return Some(seq);
    }

    for (ai, act) in actions.iter().enumerate() {
        let nxt = vm.apply_action(&cur, act, release_btn, hold_traps);
        if vm.is_goal(&nxt) {
            seq.push(ai);
            return Some(seq);
        }
    }
    None
}

fn synthesize_conjunction(
    vm: &V3Vm,
    boot: &V3Snap,
    conj: &[(usize, i32, f32)],
    actions: &[&MenuAction],
    release_btn: bool,
    hold_traps: bool,
    deadline: Instant,
) -> Option<Vec<usize>> {

    if let Some(seq) = synthesize_direct_conjunction(vm, boot, conj, actions, release_btn, hold_traps) {
        return Some(seq);
    }

    if let Some(seq) = synthesize_copy_chain_conjunction(vm, boot, conj, actions, release_btn, hold_traps) {
        return Some(seq);
    }

    {
        let mut cur = boot.clone();
        let mut seq = Vec::new();
        let mut seen_g: HashSet<(Vec<usize>, Vec<i32>)> = HashSet::new();
        let gsig = |s: &V3Snap| -> (Vec<usize>, Vec<i32>) {
            (
                s.states.clone(),
                s.params.iter().map(|v| (v * 100.0).round() as i32).collect(),
            )
        };
        seen_g.insert(gsig(&cur));
        for _ in 0..14 {
            let cur_sat: Vec<bool> = conj
                .iter()
                .map(|&(pi, mode, th)| eval_condition_scalar(mode, cur.params[pi], th))
                .collect();
            let mut best: Option<(i32, usize, V3Snap)> = None;
            for (ai, act) in actions.iter().enumerate() {
                let nxt = vm.apply_action(&cur, act, release_btn, hold_traps);
                if vm.is_goal(&nxt) {
                    seq.push(ai);
                    return Some(seq);
                }
                if seen_g.contains(&gsig(&nxt)) {
                    continue;
                }
                let mut gained = 0i32;
                let mut lost = 0i32;
                for (ci, &(pi, mode, th)) in conj.iter().enumerate() {
                    let ok = eval_condition_scalar(mode, nxt.params[pi], th);
                    if ok && !cur_sat[ci] {
                        gained += 1;
                    } else if !ok && cur_sat[ci] {
                        lost += 1;
                    }
                }
                let p_chg = cur
                    .params
                    .iter()
                    .zip(nxt.params.iter())
                    .filter(|(a, b)| (*a - *b).abs() > 1e-4)
                    .count() as i32;
                let same_param_bonus = if seq
                    .last()
                    .map(|&prev| actions[prev].parameter == act.parameter)
                    .unwrap_or(false)
                {
                    200
                } else {
                    0
                };
                let score = gained * 1000 - lost * 2500 + same_param_bonus + p_chg.min(4) * 5;
                if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
                    best = Some((score, ai, nxt));
                }
            }
            let Some((_, ai, nxt)) = best else { break };
            seen_g.insert(gsig(&nxt));
            seq.push(ai);
            cur = nxt;
        }
    }

    let score_snap = |s: &V3Snap, base: &V3Snap| -> i32 {
        let mut sat = 0i32;
        let mut exact_diff = 0i32;
        for &(pi, mode, th) in conj {
            if eval_condition_scalar(mode, s.params[pi], th) {
                sat += 1;
                if !eval_condition_scalar(mode, base.params[pi], th) {
                    exact_diff += 1;
                }
            }
        }
        let p_chg = base
            .params
            .iter()
            .zip(s.params.iter())
            .filter(|(a, b)| (*a - *b).abs() > 1e-4)
            .count() as i32;
        sat * 1000 + exact_diff * 500 + p_chg.min(8) * 10
    };

    let beam_width = 16usize;
    let max_depth = 12usize;
    let mut visited: HashSet<(Vec<usize>, Vec<i32>)> = HashSet::new();
    let snap_sig = |s: &V3Snap| -> (Vec<usize>, Vec<i32>) {
        (
            s.states.clone(),
            s.params.iter().map(|v| (v * 100.0).round() as i32).collect(),
        )
    };
    visited.insert(snap_sig(boot));

    let mut beam: Vec<(i32, Vec<usize>, V3Snap)> = vec![(score_snap(boot, boot), Vec::new(), boot.clone())];
    for _depth in 0..max_depth {
        if Instant::now() >= deadline {
            break;
        }
        let mut next_beam: Vec<(i32, Vec<usize>, V3Snap)> = Vec::new();
        for (_, seq, cur) in &beam {
            if Instant::now() >= deadline {
                break;
            }
            for (ai, act) in actions.iter().enumerate() {
                let nxt = vm.apply_action(cur, act, release_btn, hold_traps);
                if vm.is_goal(&nxt) {
                    let mut ans = seq.clone();
                    ans.push(ai);
                    return Some(ans);
                }
                let sig = snap_sig(&nxt);
                if visited.insert(sig) {
                    let sc = score_snap(&nxt, boot);
                    let mut nseq = seq.clone();
                    nseq.push(ai);
                    next_beam.push((sc, nseq, nxt));
                }
            }
        }
        if next_beam.is_empty() {
            break;
        }
        next_beam.sort_by(|a, b| b.0.cmp(&a.0));
        next_beam.truncate(beam_width);
        beam = next_beam;
    }
    None
}

fn verify_and_format(
    vm: &V3Vm,
    boot: &V3Snap,
    actions: &[&MenuAction],
    all_actions: &[MenuAction],
    raw_seq: &[usize],
    release_btn: bool,
    hold_traps: bool,
    effect_kind: &str,
    requires_contact: Option<String>,
) -> Option<SolvedSeq> {

    let mut seq = raw_seq.to_vec();
    let replay = |s: &[usize]| -> bool {
        let mut st = boot.clone();
        for &ai in s {
            st = vm.apply_action(&st, actions[ai], release_btn, hold_traps);
        }
        vm.is_goal(&st)
    };
    if !replay(&seq) {
        return None;
    }
    let mut changed = true;
    while changed {
        changed = false;
        for win in [3usize, 2, 1] {
            let mut i = 0;
            while i + win <= seq.len() && seq.len() > win {
                let mut trial = Vec::with_capacity(seq.len() - win);
                trial.extend_from_slice(&seq[..i]);
                trial.extend_from_slice(&seq[i + win..]);
                if !trial.is_empty() && replay(&trial) {
                    seq = trial;
                    changed = true;
                } else {
                    i += 1;
                }
            }
        }
    }
    if seq.len() < 2 {
        return None;
    }

    let all_toggles = seq.iter().all(|&ai| actions[ai].control_type == 102);
    if all_toggles && effect_kind != "LocomotionLock" {
        let mut has_consec_dup_toggle = false;
        let mut toggle_counts: HashMap<usize, usize> = HashMap::new();
        for w in seq.windows(2) {
            if w[0] == w[1] {
                has_consec_dup_toggle = true;
            }
        }
        for &ai in &seq {
            *toggle_counts.entry(ai).or_insert(0) += 1;
        }
        let max_same_toggle = toggle_counts.values().copied().max().unwrap_or(0);
        if has_consec_dup_toggle || max_same_toggle >= 3 {
            return None;
        }
    }

    if effect_kind != "LocomotionLock" && !hold_traps && seq.len() <= 3 {
        let rev: Vec<usize> = seq.iter().copied().rev().collect();
        if rev != seq && replay(&rev) {
            for &ai in &seq {
                if actions[ai].control_type == 102 {
                    let mut toggled_off = seq.clone();
                    toggled_off.push(ai);
                    if !replay(&toggled_off) {
                        return None;
                    }
                }
            }
        }
    }

    let mut neg_rejections = 0usize;
    let mut steps_with_rej = 0usize;
    for pos in 0..seq.len() {
        let orig_act = actions[seq[pos]];
        let orig_menu = orig_act.menu_id;
        let mut pos_rej = 0usize;
        for alt_act in all_actions {
            let same_menu = alt_act.menu_id == orig_menu && alt_act.ctl_index != orig_act.ctl_index;
            let same_param = !orig_act.parameter.is_empty()
                && alt_act.parameter == orig_act.parameter
                && (alt_act.value - orig_act.value).abs() > 1e-4;
            if !same_menu && !same_param {
                continue;
            }
            let mut st = boot.clone();
            for (k, &ai) in seq.iter().enumerate() {
                let a = if k == pos { alt_act } else { actions[ai] };
                st = vm.apply_action(&st, a, release_btn, hold_traps);
            }
            if !vm.is_goal(&st) {
                pos_rej += 1;
            }
        }
        if pos_rej > 0 {
            steps_with_rej += 1;
            neg_rejections += pos_rej;
        }
    }
    let passes_entropy = match effect_kind {
        "LocomotionLock" => {
            (seq.len() >= 3 && steps_with_rej * 2 >= seq.len() && neg_rejections >= seq.len() * 2)
                || (seq.len() == 2 && steps_with_rej == 2 && neg_rejections >= 2)
        }
        "LatchMachine" => {
            seq.len() >= 3
                && steps_with_rej >= 3
                && neg_rejections >= seq.len() * 3
                && neg_rejections >= 12
        }
        _ => {
            (seq.len() >= 3 && steps_with_rej * 2 >= seq.len() && neg_rejections >= seq.len() * 3)
                || (seq.len() == 2 && steps_with_rej == 2 && neg_rejections >= 6)
        }
    };
    if !passes_entropy {
        return None;
    }

    let tokens: Vec<String> = seq.iter().map(|&ai| actions[ai].label.clone()).collect();
    let code_display = if tokens.iter().all(|t| t.chars().count() == 1) {
        tokens.join("")
    } else {
        tokens.join(" → ")
    };
    let route = if let Some(first) = seq.first() {
        let bc = &actions[*first].breadcrumb;
        if bc.is_empty() {
            "主菜单".to_string()
        } else {
            format!("主菜单 → {}", bc.join(" → "))
        }
    } else {
        "主菜单".to_string()
    };

    let menu_name = seq
        .first()
        .map(|&ai| actions[ai].menu_name.clone())
        .unwrap_or_else(|| "主菜单".to_string());
    let steps: Vec<PasswordStep> = seq
        .iter()
        .map(|&ai| {
            let a = actions[ai];
            PasswordStep {
                menu_path_id: a.menu_id,
                menu_name: a.menu_name.clone(),
                breadcrumb: a.breadcrumb.clone(),
                control_index: a.ctl_index,
                label: a.label.clone(),
                parameter: a.parameter.clone(),
                value: a.value,
                control_type: a.control_type,
            }
        })
        .collect();

    Some(SolvedSeq {
        code_display,
        step_count: seq.len(),
        neg_rejections,
        route,
        menu_name,
        method: "v3 零黑名单通用符号求解 + VM 错码验证".to_string(),
        requires_contact,
        steps,
    })
}
