use crate::serialized_file::SerializedAssetFile;
use crate::sink_slicer::{
    eval_condition_scalar, BackwardSlice, ContactGuardNote, LockSink, MenuButtonBinding, SinkKind,
};
use crate::typetree::TtValue;
use crate::unityfs::{FixedBytePatch, UnityFsBundle};
use crate::vrca_model::{AvatarBundleModel, ControllerMachine};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordStep {
    #[serde(serialize_with = "crate::vrca_model::ser_i64_as_str")]
    pub menu_path_id: i64,
    pub menu_name: String,
    pub breadcrumb: Vec<String>,
    pub control_index: usize,
    pub label: String,
    pub parameter: String,
    pub value: f32,
    pub control_type: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolvedCandidate {
    pub display_code: String,
    pub menu_route: String,
    pub menu_name: String,
    pub steps: Vec<PasswordStep>,
    pub confidence: String,
    pub method: String,
    pub requires_contact_prepulse: Option<String>,
    pub verified_negative_rejections: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockActionSummary {
    pub target_kind: String,
    pub target_name: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockReceipt {
    pub output_path: String,
    pub source_sha256: String,
    pub output_sha256: String,
    pub patch_count: usize,
    pub total_patched_bytes: usize,
    pub reparsed_object_count: usize,
    pub frame0_verified_unlocked: bool,
    pub actions: Vec<UnlockActionSummary>,
}

#[derive(Debug, Clone)]
struct CandidateAction {
    binding: MenuButtonBinding,
    effective_value: f32,
    display_token: String,
}

#[derive(Clone)]
struct CompiledCond {
    mode: i32,
    param_idx: Option<usize>,
    threshold: f32,
}

#[derive(Clone)]
struct CompiledTrans {
    dest_state: usize,
    has_exit_time: bool,
    exit_time: f32,
    duration: f32,
    can_transition_to_self: bool,
    conditions: Vec<CompiledCond>,
}

#[derive(Clone)]
struct CompiledDriver {
    op_type: i32,
    dst_idx: usize,
    src_idx: Option<usize>,
    value: f32,
    convert_range: bool,
    source_min: f32,
    source_max: f32,
    dest_min: f32,
    dest_max: f32,
}

#[derive(Clone)]
struct CompiledAapWrite {
    dst_idx: usize,
    samples: Vec<f32>,
    clip_start_time: f32,
    clip_stop_time: f32,
    cubic_keys: Vec<[f32; 5]>,
}

impl CompiledAapWrite {
    #[inline]
    fn eval_at_normalized_time(&self, norm_t: f32) -> f32 {
        let nt = norm_t.clamp(0.0, 1.0);
        if !self.cubic_keys.is_empty() {
            let span = (self.clip_stop_time - self.clip_start_time).max(1e-6);
            let t = self.clip_start_time + nt * span;
            let mut chosen = &self.cubic_keys[0];
            for k in &self.cubic_keys {
                if k[0] <= t + 1e-6 {
                    chosen = k;
                } else {
                    break;
                }
            }
            let dt = (t - chosen[0]).max(0.0);
            let v = ((chosen[1] * dt + chosen[2]) * dt + chosen[3]) * dt + chosen[4];
            if v.is_finite() {
                return v;
            }
        }
        if self.samples.is_empty() {
            return 0.0;
        }
        if self.samples.len() == 1 {
            return self.samples[0];
        }
        let idx_f = nt * ((self.samples.len() - 1) as f32);
        let idx = (idx_f.round() as usize).min(self.samples.len() - 1);
        self.samples[idx]
    }
}

#[derive(Clone)]
struct CompiledState {
    transitions: Vec<CompiledTrans>,
    drivers: Vec<CompiledDriver>,
    aap_writes: Vec<CompiledAapWrite>,
    time_param_idx: Option<usize>,
    cycle_offset: f32,
}

#[derive(Clone)]
struct CompiledMachine {
    any_transitions: Vec<CompiledTrans>,
    states: Vec<CompiledState>,
    default_weight: f32,
}

#[derive(Clone)]
struct SliceVm {
    compiled: Vec<CompiledMachine>,
    param_idx: HashMap<String, usize>,
    initial_params: Vec<f32>,
    ctrl_initial_params: Vec<f32>,
    initial_states: Vec<usize>,

    goal_states: HashMap<usize, HashSet<usize>>,

    transient_goal_states: HashMap<usize, HashSet<usize>>,

    backward_dist: Vec<Vec<u16>>,

    goal_conjunctions: Vec<Vec<(usize, i32, f32)>>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct VmStateKey {
    states: Vec<u16>,
    quant_params: Vec<i32>,
    reached_transient_goals: u128,
}

#[derive(Clone)]
struct VmSnapshot {
    states: Vec<usize>,
    params: Vec<f32>,
    reached_transient_goals: u128,
}

impl SliceVm {
    fn new(model: &AvatarBundleModel, slice: &BackwardSlice) -> Self {
        let mut param_names: Vec<String> = slice.relevant_params.iter().cloned().collect();
        for builtin in [
            "IsLocal",
            "AvatarVersion",
            "Grounded",
            "Upright",
            "TrackingType",
            "IsAnimatorEnabled",
            "ScaleFactor",
            "ScaleFactorInverse",
        ] {
            if !param_names.iter().any(|p| p == builtin) {
                param_names.push(builtin.to_string());
            }
        }
        param_names.sort();

        let mut param_idx = HashMap::with_capacity(param_names.len());
        for (i, name) in param_names.iter().enumerate() {
            param_idx.insert(name.clone(), i);
        }

        let mut expr_defaults: HashMap<&str, f32> = HashMap::new();
        for ep in &model.expr_params {
            expr_defaults.insert(&ep.name, ep.default_value);
        }

        let mut initial_params = vec![0.0f32; param_names.len()];
        let mut ctrl_initial_params = vec![0.0f32; param_names.len()];
        for (i, pname) in param_names.iter().enumerate() {
            if let Some(bv) = crate::sink_slicer::builtin_vrc_runtime_default(pname) {
                initial_params[i] = bv;
                ctrl_initial_params[i] = bv;
                continue;
            }
            let mut ctrl_def = None;
            for &(c_idx, _) in &slice.sliced_machines {
                if let Some((_, def)) = model.controllers[c_idx].param_defaults.get(pname) {
                    ctrl_def = Some(*def);
                    break;
                }
            }
            let expr_def = expr_defaults.get(pname.as_str()).copied();
            initial_params[i] = expr_def.or(ctrl_def).unwrap_or(0.0);
            ctrl_initial_params[i] = ctrl_def.or(expr_def).unwrap_or(0.0);
        }

        let initial_states: Vec<usize> = slice
            .sliced_machines
            .iter()
            .map(|&(c_idx, m_idx)| model.controllers[c_idx].machines[m_idx].default_state)
            .collect();

        let mut goal_states: HashMap<usize, HashSet<usize>> = HashMap::new();
        for sink in &slice.selected_sinks {
            if let Some(pos) = slice.sliced_machines.iter().position(|&(c_idx, m_idx)| {
                model.controllers[c_idx].path_id == sink.controller_path_id
                    && m_idx == sink.machine_index
            }) {
                goal_states
                    .entry(pos)
                    .or_default()
                    .insert(sink.unlock_state);
            }
        }

        let mut machine_targets: Vec<HashSet<usize>> =
            vec![HashSet::new(); slice.sliced_machines.len()];
        for (&pos, u_set) in &goal_states {
            machine_targets[pos].extend(u_set.iter().copied());
        }

        let mut wanted_param_pols: HashSet<(String, i32)> = HashSet::new();
        let mut raw_edge_conjunctions: Vec<Vec<(usize, i32, f32)>> = Vec::new();
        let mut seen_edges: HashSet<Vec<(usize, i32, u32)>> = HashSet::new();

        for _hop in 0..6 {
            let mut changed = false;

            for (pos, &(c_idx, m_idx)) in slice.sliced_machines.iter().enumerate() {
                if machine_targets[pos].is_empty() {
                    continue;
                }
                let m = &model.controllers[c_idx].machines[m_idx];

                let mut eff_targets = machine_targets[pos].clone();
                for st in &m.states {
                    if st.transitions.len() == 1
                        && st.transitions[0].conditions.is_empty()
                        && st.transitions[0]
                            .dest_state
                            .map(|d| eff_targets.contains(&d))
                            .unwrap_or(false)
                    {
                        eff_targets.insert(st.index);
                    }
                }
                for tr in m
                    .any_transitions
                    .iter()
                    .chain(m.states.iter().flat_map(|s| s.transitions.iter()))
                {
                    let Some(dst) = tr.dest_state else { continue };
                    if !eff_targets.contains(&dst) {
                        continue;
                    }
                    let mut edge_vec = Vec::new();
                    let mut edge_sig = Vec::new();
                    for c in &tr.conditions {
                        if c.mode == 5 || c.param_name == "IsLocal" {
                            continue;
                        }
                        if let Some(&p_i) = param_idx.get(&c.param_name) {
                            edge_vec.push((p_i, c.mode, c.threshold));
                            edge_sig.push((p_i, c.mode, c.threshold.to_bits()));
                            let pol = if c.mode == 1
                                || (c.mode == 6 && c.threshold > 0.5)
                                || (c.mode == 3 && c.threshold >= 0.0)
                            {
                                1
                            } else {
                                0
                            };
                            if wanted_param_pols.insert((c.param_name.clone(), pol)) {
                                changed = true;
                            }
                        }
                    }
                    if !edge_vec.is_empty() && seen_edges.insert(edge_sig) {
                        raw_edge_conjunctions.push(edge_vec);
                    }
                }
            }

            for (pos, &(c_idx, m_idx)) in slice.sliced_machines.iter().enumerate() {
                let m = &model.controllers[c_idx].machines[m_idx];
                for st in &m.states {
                    if st.index == m.default_state
                        || machine_targets[pos].contains(&st.index)
                        || st.driver_ops.len() > 24
                    {
                        continue;
                    }
                    let writes_wanted = st.driver_ops.iter().any(|op| {
                        op.op_type == 0
                            && ((wanted_param_pols.contains(&(op.dest_name.clone(), 1))
                                && op.value > 0.5)
                                || (wanted_param_pols.contains(&(op.dest_name.clone(), 0))
                                    && op.value <= 0.5))
                    });
                    if writes_wanted {
                        machine_targets[pos].insert(st.index);
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }

        let mut copy_next: HashMap<usize, usize> = HashMap::new();
        let mut copy_prev: HashMap<usize, usize> = HashMap::new();
        for &(c_idx, m_idx) in &slice.sliced_machines {
            for st in &model.controllers[c_idx].machines[m_idx].states {
                if st.driver_ops.len() > 24 {
                    continue;
                }
                for op in &st.driver_ops {
                    if op.op_type == 3 {
                        if let (Some(&s_i), Some(&d_i)) = (
                            param_idx.get(&op.source_name),
                            param_idx.get(&op.dest_name),
                        ) {
                            if s_i != d_i {
                                copy_next.insert(s_i, d_i);
                                copy_prev.insert(d_i, s_i);
                            }
                        }
                    }
                }
            }
        }

        let mut goal_conjunctions: Vec<Vec<(usize, i32, f32)>> = Vec::new();
        for (pos, &(c_idx, m_idx)) in slice.sliced_machines.iter().enumerate() {
            let m = &model.controllers[c_idx].machines[m_idx];
            if m.states.len() < 4 || m.states.len() > 64 {
                continue;
            }

            let mut ext_targets: HashSet<usize> =
                goal_states.get(&pos).cloned().unwrap_or_default();
            if ext_targets.is_empty() {
                let mut ext_wanted_pols: HashSet<(&str, i32)> = HashSet::new();
                for (opos, &(oc_idx, om_idx)) in slice.sliced_machines.iter().enumerate() {
                    if opos == pos {
                        continue;
                    }
                    let Some(og) = goal_states.get(&opos) else {
                        continue;
                    };
                    let om = &model.controllers[oc_idx].machines[om_idx];
                    for tr in om
                        .any_transitions
                        .iter()
                        .chain(om.states.iter().flat_map(|s| s.transitions.iter()))
                    {
                        if tr.dest_state.map(|d| og.contains(&d)).unwrap_or(false) {
                            for c in &tr.conditions {
                                if c.mode != 5 && !c.param_name.is_empty() && c.param_name != "IsLocal" {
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
                }
                for st in &m.states {
                    if st.index == m.default_state || st.driver_ops.len() > 24 {
                        continue;
                    }
                    let writes_ext = st.driver_ops.iter().any(|op| {
                        op.op_type == 0
                            && ((ext_wanted_pols.contains(&(op.dest_name.as_str(), 1))
                                && op.value > 0.5)
                                || (ext_wanted_pols.contains(&(op.dest_name.as_str(), 0))
                                    && op.value <= 0.5))
                    });
                    if writes_ext {
                        ext_targets.insert(st.index);
                    }
                }
            }
            if !ext_targets.is_empty() {
                let sym_conjs = extract_comparator_path_conjunctions(
                    m,
                    &ext_targets,
                    &param_idx,
                    &initial_params,
                );
                for sc in sym_conjs {
                    goal_conjunctions.push(sort_conjunction_along_copy(sc, &copy_prev, &copy_next));
                }
            }
        }
        for raw in raw_edge_conjunctions {
            goal_conjunctions.push(sort_conjunction_along_copy(raw, &copy_prev, &copy_next));
        }

        let mut backward_dist = Vec::with_capacity(slice.sliced_machines.len());
        for (pos, &(c_idx, m_idx)) in slice.sliced_machines.iter().enumerate() {
            let m = &model.controllers[c_idx].machines[m_idx];
            let tvec: Vec<usize> = machine_targets[pos].iter().copied().collect();
            backward_dist.push(compute_machine_backward_dist(m, &tvec));
        }

        let compile_trans = |tr: &crate::vrca_model::StateTransition| -> Option<CompiledTrans> {
            let dst = tr.dest_state?;
            let conds: Vec<CompiledCond> = tr
                .conditions
                .iter()
                .filter(|c| c.mode != 5)
                .map(|c| CompiledCond {
                    mode: c.mode,
                    param_idx: param_idx.get(&c.param_name).copied(),
                    threshold: c.threshold,
                })
                .collect();
            Some(CompiledTrans {
                dest_state: dst,
                has_exit_time: tr.has_exit_time,
                exit_time: tr.exit_time,
                duration: tr.duration,
                can_transition_to_self: tr.can_transition_to_self,
                conditions: conds,
            })
        };

        let mut compiled = Vec::with_capacity(slice.sliced_machines.len());
        for &(c_idx, m_idx) in &slice.sliced_machines {
            let m = &model.controllers[c_idx].machines[m_idx];
            let default_weight = if m.layer_index == Some(0) && m.default_weight == 0.0 {
                1.0
            } else {
                m.default_weight
            };
            let any_transitions = m.any_transitions.iter().filter_map(compile_trans).collect();
            let states = m
                .states
                .iter()
                .map(|st| {
                    let transitions = st.transitions.iter().filter_map(compile_trans).collect();
                    let drivers = st
                        .driver_ops
                        .iter()
                        .filter_map(|op| {
                            let dst_idx = *param_idx.get(&op.dest_name)?;
                            let src_idx = if op.op_type == 3 {
                                param_idx.get(&op.source_name).copied()
                            } else {
                                None
                            };
                            Some(CompiledDriver {
                                op_type: op.op_type,
                                dst_idx,
                                src_idx,
                                value: op.value,
                                convert_range: op.convert_range,
                                source_min: op.source_min,
                                source_max: op.source_max,
                                dest_min: op.dest_min,
                                dest_max: op.dest_max,
                            })
                        })
                        .collect();
                    let aap_writes = st
                        .anim_writes
                        .iter()
                        .filter(|w| w.path_hash == 0 && w.type_id == 95)
                        .filter_map(|w| {
                            let dst_idx = *param_idx.get(&w.attribute_name)?;
                            let samples = if !w.sample_values.is_empty() {
                                w.sample_values.clone()
                            } else {
                                vec![w.first_value, w.last_value]
                            };
                            Some(CompiledAapWrite {
                                dst_idx,
                                samples,
                                clip_start_time: w.clip_start_time,
                                clip_stop_time: w.clip_stop_time,
                                cubic_keys: w.cubic_keys.clone(),
                            })
                        })
                        .collect();
                    let time_param_idx = st
                        .time_param
                        .as_ref()
                        .and_then(|tp| param_idx.get(tp).copied());
                    CompiledState {
                        transitions,
                        drivers,
                        aap_writes,
                        time_param_idx,
                        cycle_offset: st.cycle_offset,
                    }
                })
                .collect();
            compiled.push(CompiledMachine {
                any_transitions,
                states,
                default_weight,
            });
        }

        let mut transient_goal_states: HashMap<usize, HashSet<usize>> = HashMap::new();
        for (&pos, targets) in &goal_states {
            if let Some(cm) = compiled.get(pos) {
                for &g in targets {
                    if let Some(st) = cm.states.get(g) {
                        let has_uncond_exit = st
                            .transitions
                            .iter()
                            .any(|tr| tr.dest_state != g && tr.conditions.is_empty());
                        if has_uncond_exit {
                            transient_goal_states.entry(pos).or_default().insert(g);
                        }
                    }
                }
            }
        }

        Self {
            compiled,
            param_idx,
            initial_params,
            ctrl_initial_params,
            initial_states,
            goal_states,
            transient_goal_states,
            backward_dist,
            goal_conjunctions,
        }
    }

    fn boot_snapshot(&self, contact_override: Option<(&str, f32)>) -> VmSnapshot {
        let snap = self.boot_snapshot_with_base(&self.initial_params, contact_override);
        if contact_override.is_none() && self.is_goal_reached(&snap) {
            let alt = self.boot_snapshot_with_base(&self.ctrl_initial_params, None);
            if !self.is_goal_reached(&alt) {
                return alt;
            }
        }
        snap
    }

    fn boot_snapshot_with_base(
        &self,
        base_params: &[f32],
        contact_override: Option<(&str, f32)>,
    ) -> VmSnapshot {
        let mut snap = VmSnapshot {
            states: self.initial_states.clone(),
            params: base_params.to_vec(),
            reached_transient_goals: 0,
        };
        if let Some((cp, val)) = contact_override {
            if let Some(&idx) = self.param_idx.get(cp) {
                snap.params[idx] = val;
            }
        }
        for pos in 0..self.compiled.len() {
            self.exec_state_entry(pos, snap.states[pos], &mut snap.params);
        }
        self.settle_autonomous_cycles(&mut snap, 6);
        snap
    }

    #[inline]
    fn record_transient_goal(&self, snap: &mut VmSnapshot, pos: usize, state_idx: usize) {
        if pos < 128
            && self
                .transient_goal_states
                .get(&pos)
                .map(|s| s.contains(&state_idx))
                .unwrap_or(false)
        {
            snap.reached_transient_goals |= 1u128 << pos;
        }
    }

    fn eval_time_param_aaps(&self, snap: &mut VmSnapshot) -> bool {
        let mut changed = false;
        for (pos, m) in self.compiled.iter().enumerate() {
            if m.default_weight <= 0.01 {
                continue;
            }
            let Some(st) = m.states.get(snap.states[pos]) else {
                continue;
            };
            let Some(tp_idx) = st.time_param_idx else {
                continue;
            };
            if st.aap_writes.is_empty() {
                continue;
            }
            let norm_t = snap.params[tp_idx] + st.cycle_offset;
            for aap in &st.aap_writes {
                let new_v = aap.eval_at_normalized_time(norm_t) * m.default_weight;
                if (snap.params[aap.dst_idx] - new_v).abs() > 1e-4 {
                    snap.params[aap.dst_idx] = new_v;
                    changed = true;
                }
            }
        }
        changed
    }

    #[inline]
    fn exec_state_entry(&self, pos: usize, state_idx: usize, params: &mut [f32]) {
        let m = &self.compiled[pos];
        let Some(st) = m.states.get(state_idx) else {
            return;
        };
        for op in &st.drivers {
            match op.op_type {
                0 => params[op.dst_idx] = op.value,
                1 => params[op.dst_idx] += op.value,
                3 => {
                    if let Some(src_i) = op.src_idx {
                        let mut v = params[src_i];
                        if op.convert_range && (op.source_max - op.source_min).abs() > 1e-9 {
                            let t = (v - op.source_min) / (op.source_max - op.source_min);
                            v = op.dest_min + t * (op.dest_max - op.dest_min);
                        }
                        params[op.dst_idx] = v;
                    }
                }
                _ => {}
            }
        }

        if m.default_weight > 0.01 {
            if let Some(tp_idx) = st.time_param_idx {
                let norm_t = params[tp_idx] + st.cycle_offset;
                for aap in &st.aap_writes {
                    params[aap.dst_idx] = aap.eval_at_normalized_time(norm_t) * m.default_weight;
                }
            } else {
                for aap in &st.aap_writes {
                    if let Some(&v0) = aap.samples.first() {
                        params[aap.dst_idx] = v0 * m.default_weight;
                    }
                }
            }
        }
    }

    fn eval_aap_sweep_transition(&self, pos: usize, cur: usize, params: &mut [f32]) -> Option<usize> {
        let m = &self.compiled[pos];
        if m.default_weight <= 0.01 {
            return None;
        }
        let st = m.states.get(cur)?;
        if st.aap_writes.is_empty() || st.time_param_idx.is_some() {
            return None;
        }
        let max_samples = st.aap_writes.iter().map(|w| w.samples.len()).max().unwrap_or(0);
        if max_samples == 0 {
            return None;
        }
        for s_idx in 0..max_samples {
            for aap in &st.aap_writes {
                let val = aap
                    .samples
                    .get(s_idx)
                    .or_else(|| aap.samples.last())
                    .copied()
                    .unwrap_or(0.0);
                params[aap.dst_idx] = val * m.default_weight;
            }
            for tr in &m.any_transitions {
                if tr.dest_state == cur && !tr.can_transition_to_self {
                    continue;
                }
                if !tr.has_exit_time
                    && !tr.conditions.is_empty()
                    && Self::conds_hold(&tr.conditions, params)
                {
                    return Some(tr.dest_state);
                }
            }
            for tr in &st.transitions {
                if tr.dest_state == cur || tr.has_exit_time || tr.conditions.is_empty() {
                    continue;
                }
                if Self::conds_hold(&tr.conditions, params) {
                    return Some(tr.dest_state);
                }
            }
        }
        None
    }

    fn settle_instant(&self, snap: &mut VmSnapshot, max_ticks: usize) {
        let n_m = self.compiled.len();
        let mut fired_uncond: Vec<HashSet<(usize, usize)>> = vec![HashSet::new(); n_m];
        let mut fired_any: Vec<HashSet<usize>> = vec![HashSet::new(); n_m];
        for _ in 0..max_ticks {
            let mut any_changed = self.eval_time_param_aaps(snap);
            for (pos, m) in self.compiled.iter().enumerate() {
                let cur = snap.states[pos];
                let mut next_state = None;

                for tr in &m.any_transitions {
                    if tr.dest_state == cur && !tr.can_transition_to_self {
                        continue;
                    }
                    if !tr.has_exit_time
                        && !tr.conditions.is_empty()
                        && !fired_any[pos].contains(&tr.dest_state)
                        && Self::conds_hold(&tr.conditions, &snap.params)
                    {
                        fired_any[pos].insert(tr.dest_state);
                        next_state = Some(tr.dest_state);
                        break;
                    }
                }

                if next_state.is_none() {
                    if let Some(st) = m.states.get(cur) {
                        for tr in &st.transitions {
                            if tr.dest_state == cur || tr.has_exit_time {
                                continue;
                            }
                            if tr.conditions.is_empty() {
                                if fired_uncond[pos].insert((cur, tr.dest_state)) {
                                    next_state = Some(tr.dest_state);
                                    break;
                                }
                                continue;
                            }
                            if Self::conds_hold(&tr.conditions, &snap.params) {
                                next_state = Some(tr.dest_state);
                                break;
                            }
                        }
                    }
                }

                if next_state.is_none() {
                    next_state = self.eval_aap_sweep_transition(pos, cur, &mut snap.params);
                }

                if let Some(dst) = next_state {
                    snap.states[pos] = dst;
                    self.record_transient_goal(snap, pos, dst);
                    self.exec_state_entry(pos, dst, &mut snap.params);
                    any_changed = true;
                }
            }
            if !any_changed {
                break;
            }
        }
    }

    fn settle_full_cycle(&self, snap: &mut VmSnapshot) {
        self.settle_cycle_ex(snap, false);
    }

    fn settle_cycle_ex(&self, snap: &mut VmSnapshot, hold_timed_traps: bool) {
        self.settle_instant(snap, 16);
        let mut exit_moved = false;
        for (pos, m) in self.compiled.iter().enumerate() {
            let cur = snap.states[pos];
            if let Some(st) = m.states.get(cur) {
                for tr in &st.transitions {
                    if tr.dest_state == cur || !tr.has_exit_time {
                        continue;
                    }
                    if hold_timed_traps
                        && tr.conditions.is_empty()
                        && (tr.duration >= 0.5 || tr.exit_time > 2.5)
                    {
                        continue;
                    }
                    if tr.conditions.is_empty() || Self::conds_hold(&tr.conditions, &snap.params) {
                        snap.states[pos] = tr.dest_state;
                        self.record_transient_goal(snap, pos, tr.dest_state);
                        self.exec_state_entry(pos, tr.dest_state, &mut snap.params);
                        exit_moved = true;
                        break;
                    }
                }
            }
        }
        if exit_moved {
            self.settle_instant(snap, 16);
        }
    }

    fn settle_autonomous_cycles(&self, snap: &mut VmSnapshot, max_cycles: usize) {
        let mut seen = HashSet::with_capacity(max_cycles + 1);
        seen.insert(self.state_key(snap));
        for _ in 0..max_cycles {
            self.settle_full_cycle(snap);
            if !seen.insert(self.state_key(snap)) {
                break;
            }
        }
    }

    #[inline]
    fn conds_hold(conds: &[CompiledCond], params: &[f32]) -> bool {
        for c in conds {
            let val = c.param_idx.map(|i| params[i]).unwrap_or(0.0);
            if !eval_condition_scalar(c.mode, val, c.threshold) {
                return false;
            }
        }
        true
    }

    fn boot_before_timed_trap(&self) -> VmSnapshot {
        let mut snap = VmSnapshot {
            states: self.initial_states.clone(),
            params: self.initial_params.clone(),
            reached_transient_goals: 0,
        };
        for pos in 0..self.compiled.len() {
            self.exec_state_entry(pos, snap.states[pos], &mut snap.params);
        }
        for _ in 0..4 {
            self.settle_instant(&mut snap, 16);
            let mut moved = false;
            for (pos, m) in self.compiled.iter().enumerate() {
                let cur = snap.states[pos];
                if let Some(st) = m.states.get(cur) {
                    for tr in &st.transitions {
                        if tr.dest_state == cur
                            || !tr.has_exit_time
                            || tr.duration >= 0.5
                            || tr.exit_time > 2.5
                        {
                            continue;
                        }
                        if tr.conditions.is_empty() || Self::conds_hold(&tr.conditions, &snap.params)
                        {
                            snap.states[pos] = tr.dest_state;
                            self.record_transient_goal(&mut snap, pos, tr.dest_state);
                            self.exec_state_entry(pos, tr.dest_state, &mut snap.params);
                            moved = true;
                            break;
                        }
                    }
                }
            }
            if !moved {
                break;
            }
        }
        snap
    }

    fn apply_action_ex(
        &self,
        base: &VmSnapshot,
        act: &CandidateAction,
        release_button: bool,
        hold_timed_traps: bool,
    ) -> VmSnapshot {
        let mut snap = base.clone();
        if let Some(&p_i) = self.param_idx.get(&act.binding.parameter) {
            if act.binding.control_type == 101 {

                snap.params[p_i] = act.effective_value;
                self.settle_instant(&mut snap, 24);
                if release_button {
                    snap.params[p_i] = 0.0;
                    self.settle_cycle_ex(&mut snap, hold_timed_traps);
                } else {
                    self.settle_cycle_ex(&mut snap, hold_timed_traps);
                }
            } else if act.binding.control_type == 102 {
                let target = act.effective_value;
                if (snap.params[p_i] - target).abs() < 1e-4 {
                    snap.params[p_i] = 0.0;
                    self.settle_cycle_ex(&mut snap, hold_timed_traps);
                } else {
                    snap.params[p_i] = target;
                    self.settle_cycle_ex(&mut snap, hold_timed_traps);
                }
            } else {
                snap.params[p_i] = act.effective_value;
                self.settle_cycle_ex(&mut snap, hold_timed_traps);
            }
        }
        snap
    }

    fn is_goal_reached(&self, snap: &VmSnapshot) -> bool {
        if self.goal_states.is_empty() {
            return false;
        }
        self.goal_states.iter().all(|(&pos, targets)| {
            targets.contains(&snap.states[pos])
                || (pos < 128 && (snap.reached_transient_goals & (1u128 << pos)) != 0)
        })
    }

    fn heuristic_cost(&self, snap: &VmSnapshot) -> i32 {
        let mut state_dist_sum = 0i32;
        for (pos, &st_idx) in snap.states.iter().enumerate() {
            let d = self
                .backward_dist
                .get(pos)
                .and_then(|v| v.get(st_idx))
                .copied()
                .unwrap_or(50);
            state_dist_sum += (d.min(50) as i32) * 100;
        }

        let mut best_conj_bonus = 0i32;
        for conj in &self.goal_conjunctions {
            let exact_matches = conj
                .iter()
                .filter(|&&(p_i, mode, thresh)| {
                    eval_condition_scalar(mode, snap.params[p_i], thresh)
                })
                .count() as i32;
            let shift_bonus = Self::compute_shift_alignment_bonus_for(conj, &snap.params);
            let score = exact_matches * 45 + shift_bonus * 75;
            if score > best_conj_bonus {
                best_conj_bonus = score;
            }
        }

        state_dist_sum - best_conj_bonus
    }

    fn compute_shift_alignment_bonus_for(conj: &[(usize, i32, f32)], params: &[f32]) -> i32 {
        let eq_targets: Vec<(usize, f32)> = conj
            .iter()
            .filter(|&&(_, m, _)| m == 6 || m == 1 || m == 2)
            .map(|&(pi, m, th)| {
                let v = if m == 1 {
                    1.0
                } else if m == 2 {
                    0.0
                } else {
                    th
                };
                (pi, v)
            })
            .collect();
        let n = eq_targets.len();
        if n < 3 {
            return 0;
        }
        let cur_vals: Vec<f32> = eq_targets.iter().map(|&(pi, _)| params[pi]).collect();
        let want_vals: Vec<f32> = eq_targets.iter().map(|&(_, th)| th).collect();

        let mut best = 0usize;

        for len in (1..=n).rev() {
            if (0..len).all(|k| (cur_vals[k] - want_vals[n - len + k]).abs() < 1e-4) {
                best = best.max(len);
                break;
            }
        }

        for len in (1..=n).rev() {
            if (0..len).all(|k| (cur_vals[n - len + k] - want_vals[k]).abs() < 1e-4) {
                best = best.max(len);
                break;
            }
        }
        best as i32
    }

    fn state_key(&self, snap: &VmSnapshot) -> VmStateKey {
        VmStateKey {
            states: snap.states.iter().map(|&s| s as u16).collect(),
            quant_params: snap
                .params
                .iter()
                .map(|&v| (v * 10000.0).round() as i32)
                .collect(),
            reached_transient_goals: snap.reached_transient_goals,
        }
    }
}

fn extract_comparator_path_conjunctions(
    m: &ControllerMachine,
    targets: &HashSet<usize>,
    param_idx: &HashMap<String, usize>,
    initial_params: &[f32],
) -> Vec<Vec<(usize, i32, f32)>> {
    use std::collections::BTreeMap;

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
    if self_written.is_empty() {
        return Vec::new();
    }

    let mut cur_st = m.default_state;
    let mut local_p = initial_params.to_vec();
    for _ in 0..8 {
        if let Some(st) = m.states.get(cur_st) {
            for op in &st.driver_ops {
                if op.op_type == 0 {
                    if let Some(&pi) = param_idx.get(&op.dest_name) {
                        local_p[pi] = op.value;
                    }
                }
            }
            let mut moved = false;
            for tr in &st.transitions {
                let Some(dst) = tr.dest_state else { continue };
                if dst == cur_st || tr.has_exit_time {
                    continue;
                }
                let holds = tr.conditions.iter().all(|c| {
                    if c.mode == 5 {
                        return true;
                    }
                    let val = param_idx.get(&c.param_name).map(|&i| local_p[i]).unwrap_or(0.0);
                    eval_condition_scalar(c.mode, val, c.threshold)
                });
                if holds {
                    cur_st = dst;
                    moved = true;
                    break;
                }
            }
            if !moved {
                break;
            }
        } else {
            break;
        }
    }
    if targets.contains(&cur_st) {
        return Vec::new();
    }

    let mut stack: Vec<(usize, u64, BTreeMap<usize, (f32, f32)>, usize)> = Vec::new();
    let mut visited: HashSet<(usize, Vec<(usize, i32, i32)>)> = HashSet::new();
    let init_mask = if cur_st < 64 { 1u64 << cur_st } else { 0 };
    stack.push((cur_st, init_mask, BTreeMap::new(), 0));
    visited.insert((cur_st, Vec::new()));

    let mut out = Vec::new();
    let mut expanded = 0usize;
    while let Some((st_idx, path_mask, intervals, depth)) = stack.pop() {
        if depth >= 14 || expanded >= 65_536 || out.len() >= 8 {
            break;
        }
        expanded += 1;
        let Some(st) = m.states.get(st_idx) else {
            continue;
        };

        let mut st_self_vals: HashMap<usize, f32> = HashMap::new();
        for op in &st.driver_ops {
            if op.op_type == 0 {
                if let Some(&pi) = param_idx.get(&op.dest_name) {
                    st_self_vals.insert(pi, op.value);
                }
            }
        }

        for tr in st.transitions.iter().rev() {
            let Some(dst) = tr.dest_state else { continue };
            if dst == st_idx || (dst < 64 && (path_mask & (1u64 << dst)) != 0) {
                continue;
            }
            let mut next_iv = intervals.clone();
            let mut feasible = true;
            for c in &tr.conditions {
                if c.mode == 5 || c.param_name == "IsLocal" {
                    continue;
                }
                let Some(&pi) = param_idx.get(&c.param_name) else {
                    continue;
                };
                if self_written.contains(&pi) {
                    let sv = st_self_vals
                        .get(&pi)
                        .copied()
                        .unwrap_or_else(|| initial_params.get(pi).copied().unwrap_or(0.0));
                    if !eval_condition_scalar(c.mode, sv, c.threshold) {
                        feasible = false;
                        break;
                    }
                    continue;
                }
                let entry = next_iv
                    .entry(pi)
                    .or_insert((f32::NEG_INFINITY, f32::INFINITY));
                match c.mode {
                    1 => entry.0 = entry.0.max(0.5),
                    2 => entry.1 = entry.1.min(0.5),
                    3 => entry.0 = entry.0.max(c.threshold + 1e-4),
                    4 => entry.1 = entry.1.min(c.threshold - 1e-4),
                    6 => {
                        entry.0 = entry.0.max(c.threshold);
                        entry.1 = entry.1.min(c.threshold);
                    }
                    _ => {}
                }
                if entry.0 > entry.1 {
                    feasible = false;
                    break;
                }
                if entry.0.is_finite() && entry.1.is_finite() && entry.0.ceil() > entry.1.floor() {
                    feasible = false;
                    break;
                }
            }
            if !feasible {
                continue;
            }
            if targets.contains(&dst) {
                let mut conj = Vec::new();
                for (&pi, &(lo, hi)) in &next_iv {
                    if lo.is_finite() && hi.is_finite() {
                        let target_v = ((lo + hi) * 0.5).round();
                        conj.push((pi, 6, target_v));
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
            let sig: Vec<(usize, i32, i32)> = next_iv
                .iter()
                .map(|(&k, &(lo, hi))| {
                    let qlo = if lo.is_finite() { (lo * 10.0).round() as i32 } else { i32::MIN };
                    let qhi = if hi.is_finite() { (hi * 10.0).round() as i32 } else { i32::MAX };
                    (k, qlo, qhi)
                })
                .collect();
            if visited.insert((dst, sig)) {
                let next_mask = if dst < 64 { path_mask | (1u64 << dst) } else { path_mask };
                stack.push((dst, next_mask, next_iv, depth + 1));
            }
        }
    }
    out
}

fn sort_conjunction_along_copy(
    raw: Vec<(usize, i32, f32)>,
    copy_prev: &HashMap<usize, usize>,
    copy_next: &HashMap<usize, usize>,
) -> Vec<(usize, i32, f32)> {
    let slot_param_set: HashSet<usize> = raw.iter().map(|x| x.0).collect();
    let mut ordered_slots: Vec<usize> = Vec::new();
    for &(p_i, _, _) in &raw {
        let prev_in_set = copy_prev
            .get(&p_i)
            .map(|prev| slot_param_set.contains(prev))
            .unwrap_or(false);
        if !prev_in_set && !ordered_slots.contains(&p_i) {
            let mut cur = p_i;
            let mut guard = 0usize;
            while slot_param_set.contains(&cur) && !ordered_slots.contains(&cur) && guard < 64 {
                ordered_slots.push(cur);
                guard += 1;
                if let Some(&nxt) = copy_next.get(&cur) {
                    cur = nxt;
                } else {
                    break;
                }
            }
        }
    }
    let mut sorted = Vec::with_capacity(raw.len());
    for p_i in ordered_slots {
        for &item in &raw {
            if item.0 == p_i {
                sorted.push(item);
            }
        }
    }
    for item in raw {
        if !sorted.contains(&item) {
            sorted.push(item);
        }
    }
    sorted
}

fn compute_machine_backward_dist(m: &ControllerMachine, targets: &[usize]) -> Vec<u16> {
    let n = m.states.len();
    let mut dist = vec![u16::MAX; n];
    let mut rev_adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (u, st) in m.states.iter().enumerate() {
        for tr in &st.transitions {
            if let Some(v) = tr.dest_state {
                if v < n && u != v {
                    rev_adj[v].push(u);
                }
            }
        }
    }
    let mut q = VecDeque::new();
    for &t in targets {
        if t < n {
            dist[t] = 0;
            q.push_back(t);
        }
    }
    while let Some(cur) = q.pop_front() {
        let next_d = dist[cur].saturating_add(1);
        for &prev in &rev_adj[cur] {
            if dist[prev] == u16::MAX {
                dist[prev] = next_d;
                q.push_back(prev);
            }
        }

        if m.any_transitions.iter().any(|tr| tr.dest_state == Some(cur)) {
            for d in &mut dist {
                if *d == u16::MAX {
                    *d = next_d;
                }
            }
        }
    }
    dist
}

#[derive(Clone)]
struct SearchNode {
    priority: i32,
    depth: usize,
    snap: VmSnapshot,
    history: Vec<usize>,
}

impl PartialEq for SearchNode {
    fn eq(&self, other: &Self) -> bool {
        self.priority == other.priority && self.depth == other.depth
    }
}
impl Eq for SearchNode {}
impl PartialOrd for SearchNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for SearchNode {
    fn cmp(&self, other: &Self) -> Ordering {

        other
            .priority
            .cmp(&self.priority)
            .then_with(|| other.depth.cmp(&self.depth))
    }
}

fn build_candidate_actions(
    model: &AvatarBundleModel,
    slice: &BackwardSlice,
) -> Vec<CandidateAction> {

    let mut param_thresholds: HashMap<String, Vec<f32>> = HashMap::new();
    for &(c_idx, m_idx) in &slice.sliced_machines {
        let m = &model.controllers[c_idx].machines[m_idx];
        for tr in m
            .any_transitions
            .iter()
            .chain(m.states.iter().flat_map(|s| s.transitions.iter()))
        {
            let mut gt: HashMap<&str, f32> = HashMap::new();
            let mut lt: HashMap<&str, f32> = HashMap::new();
            for c in &tr.conditions {
                if c.mode == 3 {
                    gt.insert(&c.param_name, c.threshold);
                } else if c.mode == 4 {
                    lt.insert(&c.param_name, c.threshold);
                } else if c.mode == 6 {
                    param_thresholds
                        .entry(c.param_name.clone())
                        .or_default()
                        .push(c.threshold);
                }
            }
            for (p, &lo) in &gt {
                if let Some(&hi) = lt.get(p) {
                    if hi > lo {
                        let mid = 0.5 * (lo + hi);
                        param_thresholds
                            .entry((*p).to_string())
                            .or_default()
                            .push(mid);
                    }
                }
            }
        }
    }

    let mut actions = Vec::new();
    for b in &slice.menu_bindings {
        if b.control_type == 203 || b.control_type == 201 || b.control_type == 202 {

            if let Some(vals) = param_thresholds.get(&b.parameter) {
                let mut uniq: Vec<f32> = Vec::new();
                for &v in vals {
                    if (0.0..=1.0).contains(&v) && !uniq.iter().any(|&u| (u - v).abs() < 1e-4) {
                        uniq.push(v);
                    }
                }
                for v in uniq.into_iter().take(8) {
                    let pct = (v * 100.0).round() as i32;
                    let label = if b.label.is_empty() {
                        format!("第{}格({pct}%)", b.control_index + 1)
                    } else {
                        format!("{}({pct}%)", b.label)
                    };
                    actions.push(CandidateAction {
                        binding: b.clone(),
                        effective_value: v,
                        display_token: label,
                    });
                }
            }
        } else {
            let tok = if !b.label.is_empty() {

                let dup_in_same_menu = model
                    .menus
                    .get(&b.menu_path_id)
                    .map(|m| {
                        m.controls
                            .iter()
                            .filter(|c| crate::sink_slicer::strip_rich_text(&c.name) == b.label)
                            .count()
                            > 1
                    })
                    .unwrap_or(false);

                let same_label_diff_param = slice
                    .menu_bindings
                    .iter()
                    .any(|o| o.menu_path_id != b.menu_path_id && o.label == b.label && o.parameter != b.parameter);
                if dup_in_same_menu {
                    format!("{}(第{}格)", b.label, b.control_index + 1)
                } else if same_label_diff_param && !b.menu_name.is_empty() {
                    let clean_m = crate::sink_slicer::sanitize_ui_label(&b.menu_name, "子菜单");
                    format!("{clean_m}:{}", b.label)
                } else {
                    b.label.clone()
                }
            } else if b.control_type == 102 {
                if (b.value - b.value.round()).abs() < 1e-5 {
                    format!("第{}格开关(值{})", b.control_index + 1, b.value.round() as i64)
                } else {
                    format!("第{}格开关", b.control_index + 1)
                }
            } else if (b.value - b.value.round()).abs() < 1e-5 {

                format!("第{}格(值{})", b.control_index + 1, b.value.round() as i64)
            } else {
                format!("第{}格({:.2})", b.control_index + 1, b.value)
            };
            actions.push(CandidateAction {
                binding: b.clone(),
                effective_value: b.value,
                display_token: tok,
            });
        }
    }
    actions
}

fn try_solve_direct_conjunction(
    vm: &SliceVm,
    boot: &VmSnapshot,
    actions: &[CandidateAction],
    allowed_indices: &[usize],
    release_btn: bool,
    hold_timed_traps: bool,
) -> Option<Vec<usize>> {
    if vm.is_goal_reached(boot) {
        return None;
    }
    for conj in &vm.goal_conjunctions {
        if conj.len() < 2 {
            continue;
        }
        let mut plan: Vec<usize> = Vec::new();
        let mut possible = true;
        for &(p_idx, mode, thresh) in conj {
            if eval_condition_scalar(mode, boot.params[p_idx], thresh) {
                continue;
            }
            let found_act = allowed_indices.iter().copied().find(|&ai| {
                let a = &actions[ai];
                vm.param_idx.get(&a.binding.parameter) == Some(&p_idx)
                    && eval_condition_scalar(mode, a.effective_value, thresh)
            });
            if let Some(ai) = found_act {
                if !plan.contains(&ai) {
                    plan.push(ai);
                }
            } else {
                possible = false;
                break;
            }
        }
        if !possible || plan.is_empty() {
            continue;
        }
        let mut snap = boot.clone();
        for &ai in &plan {
            snap = vm.apply_action_ex(&snap, &actions[ai], release_btn, hold_timed_traps);
        }
        if vm.is_goal_reached(&snap) {
            let min_sol = prune_to_minimal_sequence_ex(
                vm,
                boot,
                actions,
                &plan,
                release_btn,
                hold_timed_traps,
            );
            let distinct_params = min_sol
                .iter()
                .map(|&idx| actions[idx].binding.parameter.as_str())
                .collect::<HashSet<_>>()
                .len();
            if min_sol.len() >= 3 || distinct_params >= 2 {
                return Some(min_sol);
            }
        }
    }
    None
}

fn try_solve_guided_slot_sequence(
    vm: &SliceVm,
    boot: &VmSnapshot,
    actions: &[CandidateAction],
    allowed_indices: &[usize],
    release_btn: bool,
    hold_timed_traps: bool,
) -> Option<Vec<usize>> {
    if vm.goal_conjunctions.is_empty() || vm.is_goal_reached(boot) {
        return None;
    }
    for conj in vm.goal_conjunctions.iter().take(32) {
        if conj.len() < 2 {
            continue;
        }
        let mut cur = boot.clone();
        let mut seq = Vec::new();
        let mut visited_keys = HashSet::new();
        visited_keys.insert(vm.state_key(&cur));

        for _step in 0..12 {
            let cur_sat: Vec<bool> = conj
                .iter()
                .map(|&(pi, mode, th)| eval_condition_scalar(mode, cur.params[pi], th))
                .collect();

            let mut best: Option<(i32, usize, VmSnapshot)> = None;
            for &act_idx in allowed_indices {
                let nxt = vm.apply_action_ex(&cur, &actions[act_idx], release_btn, hold_timed_traps);
                if vm.is_goal_reached(&nxt) {
                    seq.push(act_idx);
                    let min_sol = prune_to_minimal_sequence_ex(
                        vm,
                        boot,
                        actions,
                        &seq,
                        release_btn,
                        hold_timed_traps,
                    );
                    if min_sol.len() >= 2 {
                        return Some(min_sol);
                    }
                    return Some(seq);
                }
                let k = vm.state_key(&nxt);
                if visited_keys.contains(&k) {
                    continue;
                }
                let mut gained = 0i32;
                let mut lost = 0i32;
                for (ci, &(pi, mode, th)) in conj.iter().enumerate() {
                    let now_ok = eval_condition_scalar(mode, nxt.params[pi], th);
                    if now_ok && !cur_sat[ci] {
                        gained += 1;
                    } else if !now_ok && cur_sat[ci] {
                        lost += 1;
                    }
                }
                let params_changed = cur
                    .params
                    .iter()
                    .zip(nxt.params.iter())
                    .filter(|(a, b)| (*a - *b).abs() > 1e-4)
                    .count() as i32;
                let score = gained * 1000 - lost * 2500 + params_changed.min(4) * 5 - vm.heuristic_cost(&nxt);
                if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
                    best = Some((score, act_idx, nxt));
                }
            }
            let Some((_, best_act, best_nxt)) = best else {
                break;
            };
            visited_keys.insert(vm.state_key(&best_nxt));
            seq.push(best_act);
            cur = best_nxt;
        }
    }
    None
}

pub fn solve_submenu_maze_passwords(model: &AvatarBundleModel) -> Vec<SolvedCandidate> {
    if model.menus.is_empty() || model.root_menu_ids.is_empty() {
        return Vec::new();
    }

    let mut menu_route_by_id: HashMap<i64, Vec<String>> = HashMap::new();
    let mut q: VecDeque<(i64, Vec<String>)> = VecDeque::new();
    for &rid in &model.root_menu_ids {
        if model.menus.contains_key(&rid) && !menu_route_by_id.contains_key(&rid) {
            menu_route_by_id.insert(rid, Vec::new());
            q.push_back((rid, Vec::new()));
        }
    }
    while let Some((mid, crumb)) = q.pop_front() {
        let Some(menu) = model.menus.get(&mid) else {
            continue;
        };
        for c in &menu.controls {
            if c.control_type == 103 && c.submenu_id != 0 && !menu_route_by_id.contains_key(&c.submenu_id) {
                let mut nc = crumb.clone();
                let lbl = crate::sink_slicer::sanitize_ui_label(&c.name, "子菜单");
                nc.push(lbl);
                menu_route_by_id.insert(c.submenu_id, nc.clone());
                q.push_back((c.submenu_id, nc));
            }
        }
    }

    let mut parents_of: HashMap<i64, Vec<i64>> = HashMap::new();
    let mut has_payload: HashSet<i64> = HashSet::new();
    let mut pq: VecDeque<i64> = VecDeque::new();
    for (&mid, menu) in &model.menus {
        let mut direct_payload = false;
        for c in &menu.controls {
            if c.control_type == 103 && c.submenu_id != 0 {
                if c.submenu_id != mid {
                    parents_of.entry(c.submenu_id).or_default().push(mid);
                }
                if !c.parameter.is_empty() {
                    direct_payload = true;
                }
            } else if !c.parameter.is_empty() || !c.sub_parameters.is_empty() {
                direct_payload = true;
            }
        }
        if direct_payload && has_payload.insert(mid) {
            pq.push_back(mid);
        }
    }
    while let Some(cur) = pq.pop_front() {
        if let Some(ps) = parents_of.get(&cur) {
            for &p in ps {
                if has_payload.insert(p) {
                    pq.push_back(p);
                }
            }
        }
    }

    let analyze_maze_node = |mid: i64| -> Option<(usize, Vec<(usize, i64)>)> {
        let menu = model.menus.get(&mid)?;
        let all_subs: Vec<(usize, i64)> = menu
            .controls
            .iter()
            .enumerate()
            .filter(|(_, c)| c.control_type == 103)
            .map(|(i, c)| (i, c.submenu_id))
            .collect();
        if all_subs.len() < 4 {
            return None;
        }

        let mut target_counts: HashMap<i64, usize> = HashMap::new();
        for &(_, sub_id) in &all_subs {
            if sub_id != 0 {
                *target_counts.entry(sub_id).or_insert(0) += 1;
            }
        }
        if let Some((&decoy_id, &decoy_cnt)) = target_counts.iter().max_by_key(|&(_, &cnt)| cnt) {
            if decoy_cnt >= 3 {
                let advancing: Vec<(usize, i64)> = all_subs
                    .iter()
                    .copied()
                    .filter(|&(_, sid)| sid != 0 && sid != decoy_id)
                    .collect();
                if !advancing.is_empty() && advancing.len() <= 2 {
                    return Some((decoy_cnt, advancing));
                }
            }
        }

        let mut live: Vec<(usize, i64)> = Vec::new();
        let mut dead_cnt = 0usize;
        for &(ci, sid) in &all_subs {
            let is_live = sid != 0
                && sid != mid
                && (has_payload.contains(&sid) || !menu.controls[ci].parameter.is_empty());
            if is_live {
                live.push((ci, sid));
            } else {
                dead_cnt += 1;
            }
        }
        if dead_cnt >= 3 && !live.is_empty() && live.len() <= 2 {
            return Some((dead_cnt, live));
        }
        None
    };

    let maze_nodes: HashSet<i64> = menu_route_by_id
        .keys()
        .copied()
        .filter(|&mid| analyze_maze_node(mid).is_some())
        .collect();
    if maze_nodes.len() < 3 {
        return Vec::new();
    }
    let mut non_entry: HashSet<i64> = HashSet::new();
    for &mid in &maze_nodes {
        if let Some((_, adv)) = analyze_maze_node(mid) {
            for (_, next_id) in adv {
                if maze_nodes.contains(&next_id) {
                    non_entry.insert(next_id);
                }
            }
        }
    }

    let mut out = Vec::new();
    let mut entry_ids: Vec<i64> = maze_nodes
        .iter()
        .copied()
        .filter(|id| !non_entry.contains(id))
        .collect();
    entry_ids.sort_unstable();

    for entry_id in entry_ids {
        let base_crumb = menu_route_by_id.get(&entry_id).cloned().unwrap_or_default();
        let mut cur_id = entry_id;
        let mut cur_crumb = base_crumb.clone();
        let mut visited_chain: HashSet<i64> = HashSet::new();
        let mut steps: Vec<PasswordStep> = Vec::new();
        let mut tokens: Vec<String> = Vec::new();
        let mut neg_rejects = 0usize;

        while visited_chain.insert(cur_id) && steps.len() < 16 {
            let Some((decoy_cnt, advancing)) = analyze_maze_node(cur_id) else {
                break;
            };
            let Some(menu) = model.menus.get(&cur_id) else {
                break;
            };

            let chosen = advancing
                .iter()
                .copied()
                .find(|&(_, nid)| maze_nodes.contains(&nid) && !visited_chain.contains(&nid))
                .or_else(|| {
                    advancing.iter().copied().find(|&(ci, nid)| {
                        !menu.controls[ci].parameter.is_empty()
                            || model
                                .menus
                                .get(&nid)
                                .map(|nm| !nm.controls.is_empty())
                                .unwrap_or(false)
                    })
                });
            let Some((ctl_idx, next_id)) = chosen else {
                break;
            };
            let ctl = &menu.controls[ctl_idx];
            let lbl = crate::sink_slicer::sanitize_ui_label(&ctl.name, &format!("第{}项", ctl_idx + 1));
            tokens.push(lbl.clone());
            steps.push(PasswordStep {
                menu_path_id: cur_id,
                menu_name: crate::sink_slicer::sanitize_ui_label(&menu.name, "子菜单"),
                breadcrumb: cur_crumb.clone(),
                control_index: ctl_idx,
                label: lbl.clone(),
                parameter: ctl.parameter.clone(),
                value: ctl.value,
                control_type: ctl.control_type,
            });
            neg_rejects += decoy_cnt;
            cur_crumb.push(lbl);
            cur_id = next_id;
            if !maze_nodes.contains(&cur_id) {
                break;
            }
        }

        if steps.len() >= 3 {

            if let Some(leaf_menu) = model.menus.get(&cur_id) {
                let func_ctls: Vec<(usize, &crate::vrca_model::MenuControl)> = leaf_menu
                    .controls
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.control_type != 103 && !c.parameter.is_empty())
                    .collect();
                if func_ctls.len() == 1 && leaf_menu.controls.len() <= 2 {
                    let (ci, fc) = func_ctls[0];
                    let flbl = crate::sink_slicer::sanitize_ui_label(&fc.name, &format!("第{}项", ci + 1));
                    steps.push(PasswordStep {
                        menu_path_id: cur_id,
                        menu_name: crate::sink_slicer::sanitize_ui_label(&leaf_menu.name, "解锁菜单"),
                        breadcrumb: cur_crumb.clone(),
                        control_index: ci,
                        label: flbl.clone(),
                        parameter: fc.parameter.clone(),
                        value: if fc.control_type == 102 && fc.value.abs() < 1e-6 {
                            1.0
                        } else {
                            fc.value
                        },
                        control_type: fc.control_type,
                    });
                }
            }
            let display_code = if tokens.iter().all(|t| t.chars().count() == 1) {
                tokens.join("")
            } else {
                tokens.join(" → ")
            };
            let menu_route = if base_crumb.is_empty() {
                "主菜单".to_string()
            } else {
                format!("主菜单 → {}", base_crumb.join(" → "))
            };
            let entry_name = model
                .menus
                .get(&entry_id)
                .map(|m| crate::sink_slicer::sanitize_ui_label(&m.name, "密码菜单"))
                .unwrap_or_else(|| "密码菜单".to_string());
            out.push(SolvedCandidate {
                display_code,
                menu_route,
                menu_name: entry_name,
                steps,
                confidence: "high".to_string(),
                method: "菜单树拓扑分析 (嵌套子菜单迷宫锁)".to_string(),
                requires_contact_prepulse: None,
                verified_negative_rejections: neg_rejects,
            });
        }
    }

    out
}

pub fn solve_slice_passwords(
    model: &AvatarBundleModel,
    slice: &BackwardSlice,
) -> Vec<SolvedCandidate> {
    let deadline = Instant::now() + Duration::from_secs(6);
    let direct = solve_single_slice(model, slice, deadline);
    if !direct.is_empty() || slice.selected_sinks.len() <= 1 || Instant::now() >= deadline {
        return direct;
    }

    let mut combined = Vec::new();
    let mut seen = HashSet::new();
    for sink in &slice.selected_sinks {
        if Instant::now() >= deadline {
            break;
        }
        let sub_slice =
            crate::sink_slicer::build_backward_slice(model, std::slice::from_ref(sink));
        for c in solve_single_slice(model, &sub_slice, deadline) {
            if seen.insert((c.menu_name.clone(), c.display_code.clone())) {
                combined.push(c);
            }
        }
    }
    combined
}

fn solve_single_slice(
    model: &AvatarBundleModel,
    slice: &BackwardSlice,
    deadline: Instant,
) -> Vec<SolvedCandidate> {
    if slice.selected_sinks.is_empty() || slice.sliced_machines.is_empty() {
        return Vec::new();
    }
    let actions = build_candidate_actions(model, slice);
    if actions.is_empty() {
        return Vec::new();
    }

    let vm = SliceVm::new(model, slice);

    let mut menu_groups: Vec<Vec<usize>> = Vec::new();
    let mut seen_groups: HashSet<Vec<usize>> = HashSet::new();

    let mut by_param: HashMap<&str, Vec<usize>> = HashMap::new();
    for (idx, a) in actions.iter().enumerate() {
        by_param
            .entry(a.binding.parameter.as_str())
            .or_default()
            .push(idx);
    }
    let mut param_keys: Vec<&str> = by_param.keys().copied().collect();
    param_keys.sort_by_key(|k| std::cmp::Reverse(by_param[k].len()));
    for pk in param_keys {
        if by_param[pk].len() >= 3 {
            let g = by_param.remove(pk).unwrap();
            if seen_groups.insert(g.clone()) {
                menu_groups.push(g);
            }
        }
    }

    let mut by_menu: HashMap<i64, Vec<usize>> = HashMap::new();
    for (idx, a) in actions.iter().enumerate() {
        by_menu.entry(a.binding.menu_path_id).or_default().push(idx);
    }
    let mut menu_ids: Vec<i64> = by_menu.keys().copied().collect();
    menu_ids.sort_by_key(|id| std::cmp::Reverse(by_menu[id].len()));
    for mid in menu_ids {
        if by_menu[&mid].len() >= 2 {
            let g = by_menu.remove(&mid).unwrap();
            if seen_groups.insert(g.clone()) {
                menu_groups.push(g);
            }
        }
    }

    let mut by_parent_crumb: HashMap<Vec<String>, Vec<usize>> = HashMap::new();
    for (idx, a) in actions.iter().enumerate() {
        if a.binding.breadcrumb.len() >= 2 {
            let parent = a.binding.breadcrumb[..a.binding.breadcrumb.len() - 1].to_vec();
            by_parent_crumb.entry(parent).or_default().push(idx);
        }
    }
    let mut parent_keys: Vec<Vec<String>> = by_parent_crumb.keys().cloned().collect();
    parent_keys.sort_by_key(|k| std::cmp::Reverse(by_parent_crumb[k].len()));
    for pk in parent_keys {
        let g = by_parent_crumb.remove(&pk).unwrap();
        if (4..=96).contains(&g.len()) && seen_groups.insert(g.clone()) {
            menu_groups.push(g);
        }
    }

    if actions.len() <= 32 {
        let all_g: Vec<usize> = (0..actions.len()).collect();
        if seen_groups.insert(all_g.clone()) {
            menu_groups.insert(0, all_g);
        }
    } else if actions.len() <= 96 {
        let all_g: Vec<usize> = (0..actions.len()).collect();
        if seen_groups.insert(all_g.clone()) {
            menu_groups.push(all_g);
        }
    }

    let mut found = Vec::new();
    let mut seen_codes = HashSet::new();

    {
        let normal_boot = vm.boot_snapshot(None);
        for &release_btn in &[true, false] {
            for group_indices in &menu_groups {
                let fast_seq = try_solve_direct_conjunction(
                    &vm,
                    &normal_boot,
                    &actions,
                    group_indices,
                    release_btn,
                    false,
                )
                .or_else(|| {
                    try_solve_guided_slot_sequence(
                        &vm,
                        &normal_boot,
                        &actions,
                        group_indices,
                        release_btn,
                        false,
                    )
                });
                if let Some(seq) = fast_seq {
                    let cand = build_verified_candidate_from_boot_ex(
                        &vm,
                        &normal_boot,
                        &actions,
                        group_indices,
                        &seq,
                        None,
                        release_btn,
                        false,
                    );
                    if seen_codes.insert((cand.menu_name.clone(), cand.display_code.clone())) {
                        found.push(cand);
                        return found;
                    }
                }
            }
        }
    }

    for &release_btn in &[true, false] {
        if Instant::now() >= deadline {
            break;
        }
        let base_budget = if release_btn { 8_000 } else { 2_500 };
        for group_indices in &menu_groups {
            if Instant::now() >= deadline {
                break;
            }
            let b = (base_budget / group_indices.len().max(8)).clamp(400, 5_000);
            if let Some(seq) =
                run_astar_search(&vm, &actions, group_indices, None, release_btn, 14, b, deadline)
            {
                let cand =
                    build_verified_candidate(&vm, &actions, group_indices, &seq, None, release_btn);
                if seen_codes.insert((cand.menu_name.clone(), cand.display_code.clone())) {
                    let is_high = cand.confidence == "high";
                    found.push(cand);
                    if is_high {
                        return found;
                    }
                }
            }
        }
    }

    if Instant::now() < deadline {
        let pre_boot = vm.boot_before_timed_trap();
        let normal_boot = vm.boot_snapshot(None);
        if vm.state_key(&pre_boot) != vm.state_key(&normal_boot) && !vm.is_goal_reached(&pre_boot) {
            for &release_btn in &[false, true] {
                if Instant::now() >= deadline {
                    break;
                }
                for group_indices in &menu_groups {
                    if Instant::now() >= deadline {
                        break;
                    }
                    let direct_or_astar = try_solve_direct_conjunction(
                        &vm,
                        &pre_boot,
                        &actions,
                        group_indices,
                        release_btn,
                        true,
                    )
                    .or_else(|| {
                        run_astar_from_boot_ex(
                            &vm,
                            pre_boot.clone(),
                            &actions,
                            group_indices,
                            release_btn,
                            true,
                            14,
                            2_500,
                            deadline,
                        )
                    });
                    if let Some(seq) = direct_or_astar {
                        let note = "该锁含超时不可逆自锁陷阱：需在切模后倒计时内开启上述开关（若已锁死，保持开关开启后重载模型即可生效）".to_string();
                        let mut cand = build_verified_candidate_from_boot_ex(
                            &vm,
                            &pre_boot,
                            &actions,
                            group_indices,
                            &seq,
                            Some(note),
                            release_btn,
                            true,
                        );
                        cand.method = "反向切片求解 (延时自锁窗口 + 组合开关)".to_string();
                        if seen_codes.insert((cand.menu_name.clone(), cand.display_code.clone())) {
                            found.push(cand);
                            return found;
                        }
                    }
                }
            }
        }
    }

    let mut seen_contact_params = HashSet::new();
    for cg in slice
        .contact_guards
        .iter()
        .filter(|c| seen_contact_params.insert(c.parameter.clone()))
        .take(6)
    {
        if Instant::now() >= deadline {
            break;
        }
        let mut seen_boots = HashSet::new();
        for prepulse_mode in ["tap_2", "tap_1", "tap_instant", "hold_1"] {
            if Instant::now() >= deadline {
                break;
            }
            let mut boot = vm.boot_snapshot(None);
            if let Some(&pi) = vm.param_idx.get(&cg.parameter) {
                boot.params[pi] = 1.0;
                match prepulse_mode {
                    "tap_instant" => {
                        vm.settle_instant(&mut boot, 16);
                        boot.params[pi] = 0.0;
                        vm.settle_autonomous_cycles(&mut boot, 4);
                    }
                    "tap_1" => {
                        vm.settle_full_cycle(&mut boot);
                        boot.params[pi] = 0.0;
                        vm.settle_autonomous_cycles(&mut boot, 4);
                    }
                    "tap_2" => {
                        vm.settle_full_cycle(&mut boot);
                        vm.settle_full_cycle(&mut boot);
                        boot.params[pi] = 0.0;
                        vm.settle_autonomous_cycles(&mut boot, 4);
                    }
                    _ => {
                        vm.settle_autonomous_cycles(&mut boot, 4);
                    }
                }
            }
            if !seen_boots.insert(vm.state_key(&boot)) {
                continue;
            }
            for group_indices in &menu_groups {
                if Instant::now() >= deadline {
                    break;
                }
                let cb = (4_000 / group_indices.len().max(8)).clamp(350, 3_500);
                if let Some(seq) = run_astar_from_boot(
                    &vm,
                    boot.clone(),
                    &actions,
                    group_indices,
                    true,
                    14,
                    cb,
                    deadline,
                ) {
                    let note = format!(
                        "需先触发接触器 `{}` (参数 `{}`) 解除前置复位门禁",
                        cg.game_object_name, cg.parameter
                    );
                    let mut cand = build_verified_candidate_from_boot(
                        &vm,
                        &boot,
                        &actions,
                        group_indices,
                        &seq,
                        Some(note),
                        true,
                    );
                    cand.method = "反向切片求解 (含 Contact 前置门禁)".to_string();
                    if seen_codes.insert((cand.menu_name.clone(), cand.display_code.clone())) {
                        found.push(cand);
                        return found;
                    }
                }
            }
        }
    }

    let _ = ContactGuardNote {
        parameter: String::new(),
        game_object_name: String::new(),
        receiver_type: 0,
        allow_self: false,
        allow_others: false,
        tags: Vec::new(),
        note: String::new(),
    };

    found
}

#[allow(clippy::too_many_arguments)]
fn run_astar_search(
    vm: &SliceVm,
    actions: &[CandidateAction],
    allowed_indices: &[usize],
    contact_override: Option<(&str, f32)>,
    release_btn: bool,
    max_depth: usize,
    budget: usize,
    deadline: Instant,
) -> Option<Vec<usize>> {
    let boot = vm.boot_snapshot(contact_override);
    run_astar_from_boot(
        vm,
        boot,
        actions,
        allowed_indices,
        release_btn,
        max_depth,
        budget,
        deadline,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_astar_from_boot(
    vm: &SliceVm,
    boot: VmSnapshot,
    actions: &[CandidateAction],
    allowed_indices: &[usize],
    release_btn: bool,
    max_depth: usize,
    budget: usize,
    deadline: Instant,
) -> Option<Vec<usize>> {
    run_astar_from_boot_ex(
        vm,
        boot,
        actions,
        allowed_indices,
        release_btn,
        false,
        max_depth,
        budget,
        deadline,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_astar_from_boot_ex(
    vm: &SliceVm,
    boot: VmSnapshot,
    actions: &[CandidateAction],
    allowed_indices: &[usize],
    release_btn: bool,
    hold_timed_traps: bool,
    max_depth: usize,
    budget: usize,
    deadline: Instant,
) -> Option<Vec<usize>> {
    if vm.is_goal_reached(&boot) || Instant::now() >= deadline {
        return None;
    }
    let boot_ref = boot.clone();
    let mut heap = BinaryHeap::new();
    let mut best_depth_seen: HashMap<VmStateKey, usize> = HashMap::new();

    let h0 = vm.heuristic_cost(&boot);
    best_depth_seen.insert(vm.state_key(&boot), 0);
    heap.push(SearchNode {
        priority: h0,
        depth: 0,
        snap: boot,
        history: Vec::new(),
    });

    let mut expansions = 0usize;
    while let Some(node) = heap.pop() {
        if (expansions & 63) == 0 && Instant::now() >= deadline {
            break;
        }
        if node.depth >= max_depth || expansions >= budget {
            continue;
        }
        expansions += 1;

        for &act_idx in allowed_indices {
            let next_snap =
                vm.apply_action_ex(&node.snap, &actions[act_idx], release_btn, hold_timed_traps);
            let next_depth = node.depth + 1;
            if vm.is_goal_reached(&next_snap) {
                let mut raw_sol = node.history.clone();
                raw_sol.push(act_idx);
                let min_sol = prune_to_minimal_sequence_ex(
                    vm,
                    &boot_ref,
                    actions,
                    &raw_sol,
                    release_btn,
                    hold_timed_traps,
                );
                let has_puppet = min_sol
                    .iter()
                    .any(|&idx| actions[idx].binding.control_type >= 200);
                let distinct_toggle_params = min_sol
                    .iter()
                    .filter(|&&idx| actions[idx].binding.control_type == 102)
                    .map(|&idx| actions[idx].binding.parameter.as_str())
                    .collect::<HashSet<_>>()
                    .len();
                let min_valid_steps = if has_puppet || distinct_toggle_params >= 2 {
                    2
                } else {
                    3
                };
                if min_sol.len() >= min_valid_steps {
                    return Some(min_sol);
                }
                continue;
            }
            let key = vm.state_key(&next_snap);
            if let Some(&prev_d) = best_depth_seen.get(&key) {
                if prev_d <= next_depth {
                    continue;
                }
            }
            best_depth_seen.insert(key, next_depth);

            let h = vm.heuristic_cost(&next_snap);
            let mut next_hist = node.history.clone();
            next_hist.push(act_idx);
            heap.push(SearchNode {
                priority: (next_depth as i32) * 18 + h,
                depth: next_depth,
                snap: next_snap,
                history: next_hist,
            });
        }
    }
    None
}

fn prune_to_minimal_sequence_ex(
    vm: &SliceVm,
    boot: &VmSnapshot,
    actions: &[CandidateAction],
    seq: &[usize],
    release_btn: bool,
    hold_timed_traps: bool,
) -> Vec<usize> {
    let mut cur_seq = seq.to_vec();
    loop {
        let mut removed = false;
        for skip_i in 0..cur_seq.len() {
            let mut snap = boot.clone();
            for (i, &act_idx) in cur_seq.iter().enumerate() {
                if i != skip_i {
                    snap =
                        vm.apply_action_ex(&snap, &actions[act_idx], release_btn, hold_timed_traps);
                }
            }
            if vm.is_goal_reached(&snap) {
                cur_seq.remove(skip_i);
                removed = true;
                break;
            }
        }
        if !removed || cur_seq.is_empty() {
            break;
        }
    }
    cur_seq
}

fn build_verified_candidate(
    vm: &SliceVm,
    actions: &[CandidateAction],
    allowed_indices: &[usize],
    seq: &[usize],
    contact_note: Option<String>,
    release_btn: bool,
) -> SolvedCandidate {
    let boot = vm.boot_snapshot(None);
    build_verified_candidate_from_boot(
        vm,
        &boot,
        actions,
        allowed_indices,
        seq,
        contact_note,
        release_btn,
    )
}

fn build_verified_candidate_from_boot(
    vm: &SliceVm,
    boot: &VmSnapshot,
    actions: &[CandidateAction],
    allowed_indices: &[usize],
    seq: &[usize],
    contact_note: Option<String>,
    release_btn: bool,
) -> SolvedCandidate {
    build_verified_candidate_from_boot_ex(
        vm,
        boot,
        actions,
        allowed_indices,
        seq,
        contact_note,
        release_btn,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_verified_candidate_from_boot_ex(
    vm: &SliceVm,
    boot: &VmSnapshot,
    actions: &[CandidateAction],
    allowed_indices: &[usize],
    seq: &[usize],
    contact_note: Option<String>,
    release_btn: bool,
    hold_timed_traps: bool,
) -> SolvedCandidate {

    let mut rejections = 0usize;
    let mut total_perturbations = 0usize;
    for pos in 0..seq.len() {
        for &alt_idx in allowed_indices {
            if alt_idx == seq[pos] {
                continue;
            }
            total_perturbations += 1;
            let mut cur = boot.clone();
            for (step_i, &orig_act) in seq.iter().enumerate() {
                let use_act = if step_i == pos { alt_idx } else { orig_act };
                cur = vm.apply_action_ex(&cur, &actions[use_act], release_btn, hold_timed_traps);
            }
            if !vm.is_goal_reached(&cur) {
                rejections += 1;
            }
        }
    }

    let steps: Vec<PasswordStep> = seq
        .iter()
        .map(|&idx| {
            let a = &actions[idx];
            PasswordStep {
                menu_path_id: a.binding.menu_path_id,
                menu_name: a.binding.menu_name.clone(),
                breadcrumb: a.binding.breadcrumb.clone(),
                control_index: a.binding.control_index,
                label: a.display_token.clone(),
                parameter: a.binding.parameter.clone(),
                value: a.effective_value,
                control_type: a.binding.control_type,
            }
        })
        .collect();

    let all_single_char = steps
        .iter()
        .all(|s| s.label.chars().count() == 1 && s.control_type != 102);
    let display_code = if all_single_char {
        steps.iter().map(|s| s.label.as_str()).collect::<String>()
    } else {
        steps
            .iter()
            .map(|s| s.label.as_str())
            .collect::<Vec<_>>()
            .join(" → ")
    };

    let first_crumb = steps
        .first()
        .map(|s| {
            if s.breadcrumb.is_empty() {
                "主菜单".to_string()
            } else {
                format!("主菜单 → {}", s.breadcrumb.join(" → "))
            }
        })
        .unwrap_or_else(|| "主菜单".to_string());
    let menu_name = steps
        .first()
        .map(|s| s.menu_name.clone())
        .unwrap_or_default();

    let high_conf = contact_note.is_none()
        && total_perturbations > 0
        && rejections * 10 >= total_perturbations * 8;

    SolvedCandidate {
        display_code,
        menu_route: first_crumb,
        menu_name,
        steps,
        confidence: if high_conf {
            "high".to_string()
        } else {
            "reference".to_string()
        },
        method: if release_btn {
            "结果导向反向切片 + 帧级 VM 验证".to_string()
        } else {
            "结果导向反向切片 + 组合拨码求解".to_string()
        },
        requires_contact_prepulse: contact_note,
        verified_negative_rejections: rejections,
    }
}

pub fn execute_surgical_unlock(
    bundle: &UnityFsBundle,
    asset: &SerializedAssetFile,
    model: &AvatarBundleModel,
    selected_sinks: &[LockSink],
    source_path: &Path,
    output_path: &Path,
) -> Result<UnlockReceipt, String> {
    if selected_sinks.is_empty() {
        return Err("请至少勾选一项要拆除的封锁终点".to_string());
    }

    let mut target_sinks: Vec<LockSink> = selected_sinks.to_vec();
    let mut last_remaining = 0usize;

    // 策略 1：优先使用纯净精确模式（不误伤无关层），若解锁后暴露出次级联动锁层则自动合并并迭代收敛（最多 3 轮）
    for _round in 0..3 {
        let (rec, remaining, frame0_ok) = run_surgical_unlock_pass(
            bundle,
            asset,
            model,
            &target_sinks,
            false,
            source_path,
            output_path,
        )?;
        if frame0_ok {
            return Ok(rec);
        }
        last_remaining = remaining.len();
        let mut added = false;
        for rs in remaining {
            if !target_sinks.iter().any(|s| {
                s.controller_path_id == rs.controller_path_id && s.machine_index == rs.machine_index
            }) {
                target_sinks.push(rs);
                added = true;
            }
        }
        if !added {
            break;
        }
    }

    // 策略 2：若仍需要跨层门禁参数锁存，启用收紧后的切片安全跨层模式再尝试收敛（最多 2 轮）
    let mut cross_sinks: Vec<LockSink> = target_sinks.clone();
    for _round in 0..2 {
        let (rec, remaining, frame0_ok) = run_surgical_unlock_pass(
            bundle,
            asset,
            model,
            &cross_sinks,
            true,
            source_path,
            output_path,
        )?;
        if frame0_ok {
            return Ok(rec);
        }
        last_remaining = remaining.len();
        let mut added = false;
        for rs in remaining {
            if !cross_sinks.iter().any(|s| {
                s.controller_path_id == rs.controller_path_id && s.machine_index == rs.machine_index
            }) {
                cross_sinks.push(rs);
                added = true;
            }
        }
        if !added {
            break;
        }
    }

    let _ = std::fs::remove_file(output_path);
    Err(format!(
        "复验拦截：写回后仍残留 {last_remaining} 处活动封锁或发生第 0~10 帧回跳，已自动撤回输出文件"
    ))
}

fn run_surgical_unlock_pass(
    bundle: &UnityFsBundle,
    asset: &SerializedAssetFile,
    model: &AvatarBundleModel,
    selected_sinks: &[LockSink],
    include_gate_latches: bool,
    source_path: &Path,
    output_path: &Path,
) -> Result<(UnlockReceipt, Vec<LockSink>, bool), String> {
    let mut menu_param_set: HashSet<&str> = HashSet::new();
    for menu in model.menus.values() {
        for ctl in &menu.controls {
            if !ctl.parameter.is_empty() {
                menu_param_set.insert(ctl.parameter.as_str());
            }
        }
    }

    let mut ctrl_machine_targets: HashMap<i64, HashMap<usize, (usize, SinkKind, String)>> =
        HashMap::new();
    let mut loco_behaviours_to_disarm: HashSet<i64> = HashSet::new();
    let mut actions: Vec<UnlockActionSummary> = Vec::new();
    let mut gate_param_targets: HashMap<String, f32> = HashMap::new();

    for sink in selected_sinks {
        ctrl_machine_targets
            .entry(sink.controller_path_id)
            .or_default()
            .insert(
                sink.machine_index,
                (sink.unlock_state, sink.kind, sink.layer_name.clone()),
            );

        if let Some(ctrl) = model
            .controllers
            .iter()
            .find(|c| c.path_id == sink.controller_path_id)
        {
            if let Some(m) = ctrl.machines.get(sink.machine_index) {

                if sink.kind == SinkKind::LocomotionLock {
                    for st in &m.states {
                        if st.index != sink.unlock_state {
                            if let Some(loco) = &st.locomotion {
                                if loco.disable_locomotion {
                                    loco_behaviours_to_disarm.insert(loco.behaviour_path_id);
                                }
                            }
                        }
                    }
                }

                if include_gate_latches {
                    if let Some(u_st) = m.states.get(sink.unlock_state) {
                        if u_st.driver_ops.len() <= 8 {
                            for op in &u_st.driver_ops {
                                if op.op_type == 0
                                    && op.value.abs() > 1e-4
                                    && !op.dest_name.is_empty()
                                    && !menu_param_set.contains(op.dest_name.as_str())
                                    && !crate::sink_slicer::is_builtin_vrc_param(&op.dest_name)
                                {
                                    gate_param_targets.insert(op.dest_name.clone(), op.value);
                                }
                            }
                        }
                    }

                    for st in &m.states {
                        for tr in &st.transitions {
                            if tr.dest_state == Some(sink.unlock_state) && tr.conditions.len() == 1 {
                                let c = &tr.conditions[0];
                                if !menu_param_set.contains(c.param_name.as_str())
                                    && !crate::sink_slicer::is_builtin_vrc_param(&c.param_name)
                                {
                                    if c.mode == 1 {
                                        gate_param_targets.insert(c.param_name.clone(), 1.0);
                                    } else if c.mode == 6 && c.threshold.abs() > 1e-4 {
                                        gate_param_targets.insert(c.param_name.clone(), c.threshold);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if include_gate_latches && !gate_param_targets.is_empty() {
        let slice = crate::sink_slicer::build_backward_slice(model, selected_sinks);
        let sliced_set: HashSet<(i64, usize)> = slice
            .sliced_machines
            .iter()
            .filter_map(|&(ci, mi)| model.controllers.get(ci).map(|c| (c.path_id, mi)))
            .collect();

        for ctrl in &model.controllers {
            if !ctrl.is_active_playable {
                continue;
            }
            for m in &ctrl.machines {
                if !sliced_set.contains(&(ctrl.path_id, m.machine_index)) {
                    continue;
                }
                if ctrl_machine_targets
                    .get(&ctrl.path_id)
                    .map(|mm| mm.contains_key(&m.machine_index))
                    .unwrap_or(false)
                {
                    continue;
                }
                for st in &m.states {
                    if st.index == m.default_state || st.driver_ops.len() > 8 {
                        continue;
                    }
                    if st.locomotion.as_ref().map(|l| l.disable_locomotion).unwrap_or(false) {
                        continue;
                    }
                    if st
                        .anim_writes
                        .iter()
                        .any(|w| w.attribute_name == "m_IsActive" && w.last_value < 0.5)
                    {
                        continue;
                    }
                    let writes_wanted_gate = st.driver_ops.iter().any(|op| {
                        op.op_type == 0
                            && gate_param_targets
                                .get(&op.dest_name)
                                .map(|&w| (op.value - w).abs() < 1e-4)
                                .unwrap_or(false)
                    });
                    if writes_wanted_gate {
                        ctrl_machine_targets
                            .entry(ctrl.path_id)
                            .or_default()
                            .insert(
                                m.machine_index,
                                (
                                    st.index,
                                    SinkKind::GateLatchMachine,
                                    format!("{} (跨层门禁锁存层)", m.layer_name),
                                ),
                            );
                        break;
                    }
                }
            }
        }
    }

    let mut all_patches: Vec<FixedBytePatch> = Vec::new();

    let mut ctrl_ids: Vec<i64> = ctrl_machine_targets.keys().copied().collect();
    ctrl_ids.sort_unstable();
    for cpid in ctrl_ids {
        let m_targets = &ctrl_machine_targets[&cpid];
        let mut sorted_m: Vec<(usize, usize, SinkKind, String)> = m_targets
            .iter()
            .map(|(&mi, (us, k, ln))| (mi, *us, *k, ln.clone()))
            .collect();
        sorted_m.sort_by_key(|x| x.0);

        let mut action_notes_local = Vec::new();
        let patches = asset.build_surgical_patches(cpid, "AnimatorController解锁写回", |tree| {
            let ctrl = tree
                .get_mut("m_Controller")
                .ok_or("缺少 m_Controller")?
                .unwrap_data_mut();
            let sm_arr = ctrl
                .get_mut("m_StateMachineArray")
                .and_then(|v| v.as_array_mut())
                .ok_or("缺少 m_StateMachineArray")?;

            for (m_idx, unlock_idx, _kind, layer_name) in &sorted_m {
                let sm = sm_arr
                    .get_mut(*m_idx)
                    .ok_or("状态机索引越界")?
                    .unwrap_data_mut();
                let old_def = sm
                    .get("m_DefaultState")
                    .and_then(|v| v.as_u64())
                    .ok_or("缺少 m_DefaultState")? as usize;

                let mut relock_pinned = 0usize;
                if let Some(states) = sm
                    .get_mut("m_StateConstantArray")
                    .and_then(|v| v.as_array_mut())
                {
                    if *unlock_idx >= states.len() {
                        return Err("解锁目标状态索引越界".to_string());
                    }
                    let u_state = states[*unlock_idx].unwrap_data_mut();
                    let self_full_id = u_state
                        .get("m_FullPathID")
                        .and_then(|v| v.as_u64())
                        .unwrap_or((30000 + *unlock_idx) as u64)
                        as u32;

                    if let Some(trs) = u_state
                        .get_mut("m_TransitionConstantArray")
                        .and_then(|v| v.as_array_mut())
                    {
                        for tr_val in trs.iter_mut() {
                            let tr = tr_val.unwrap_data_mut();
                            if let Some(dst_field) = tr.get_mut("m_DestinationState") {
                                let cur_dst = dst_field.as_u64().unwrap_or(0) as u32;
                                if cur_dst != self_full_id
                                    && cur_dst != (30000 + *unlock_idx) as u32
                                {
                                    *dst_field = TtValue::U64(self_full_id as u64);
                                    relock_pinned += 1;
                                }
                            }
                            if let Some(self_flag) = tr.get_mut("m_CanTransitionToSelf") {
                                *self_flag = TtValue::Bool(0);
                            }
                        }
                    }

                    if let Some(any_trs) = sm
                        .get_mut("m_AnyStateTransitionConstantArray")
                        .and_then(|v| v.as_array_mut())
                    {
                        for atr_val in any_trs.iter_mut() {
                            let atr = atr_val.unwrap_data_mut();
                            let cur_dst = atr
                                .get("m_DestinationState")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0) as u32;
                            if cur_dst != self_full_id
                                && cur_dst != (30000 + *unlock_idx) as u32
                            {
                                if let Some(dst_field) = atr.get_mut("m_DestinationState") {
                                    *dst_field = TtValue::U64(self_full_id as u64);
                                    relock_pinned += 1;
                                }
                            }
                            if let Some(self_flag) = atr.get_mut("m_CanTransitionToSelf") {
                                *self_flag = TtValue::Bool(0);
                            }
                        }
                    }
                    if let Some(sels) = sm
                        .get_mut("m_SelectorStateConstantArray")
                        .and_then(|v| v.as_array_mut())
                    {
                        for sel_val in sels.iter_mut() {
                            let sel = sel_val.unwrap_data_mut();
                            if let Some(starr) = sel
                                .get_mut("m_TransitionConstantArray")
                                .and_then(|v| v.as_array_mut())
                            {
                                for te_val in starr.iter_mut() {
                                    let te = te_val.unwrap_data_mut();
                                    for dname in ["m_Destination", "m_DestinationState"] {
                                        if let Some(df) = te.get_mut(dname) {
                                            *df = TtValue::U64(self_full_id as u64);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    let _ = old_def;
                }

                if let Some(def_field) = sm.get_mut("m_DefaultState") {
                    *def_field = TtValue::U64(*unlock_idx as u64);
                }

                let clean_target = crate::sink_slicer::sanitize_ui_label(
                    layer_name,
                    &format!("[混淆状态层 #{m_idx}]"),
                );
                action_notes_local.push(UnlockActionSummary {
                    target_kind: "状态层默认解锁".to_string(),
                    target_name: clean_target,
                    detail: format!(
                        "Machine #{m_idx}: 默认状态 {old_def} → {unlock_idx}{}",
                        if relock_pinned > 0 {
                            format!("（并阻断 {relock_pinned} 条回锁边）")
                        } else {
                            String::new()
                        }
                    ),
                });
            }
            Ok(())
        })?;

        actions.extend(action_notes_local);
        all_patches.extend(patches);
    }

    let mut loco_ids: Vec<i64> = loco_behaviours_to_disarm.into_iter().collect();
    loco_ids.sort_unstable();
    for b_pid in loco_ids {
        if let Ok(patches) = asset.build_surgical_patches(b_pid, "解除Locomotion锁", |tree| {
            if let Some(dl) = tree.get_mut("disableLocomotion") {
                *dl = TtValue::Bool(0);
            }
            Ok(())
        }) {
            if !patches.is_empty() {
                actions.push(UnlockActionSummary {
                    target_kind: "解除移动限制".to_string(),
                    target_name: format!("VRCAnimatorLocomotionControl ({b_pid})"),
                    detail: "disableLocomotion: true → false".to_string(),
                });
                all_patches.extend(patches);
            }
        }
    }

    if let Some(ep_pid) = model.expr_params_path_id {
        if !gate_param_targets.is_empty() {
            let mut ep_notes = Vec::new();
            if let Ok(patches) =
                asset.build_surgical_patches(ep_pid, "同步锁存参数默认解锁", |tree| {
                    if let Some(arr) = tree.get_mut("parameters").and_then(|v| v.as_array_mut()) {
                        for p in arr.iter_mut() {
                            let pname = p.get("name").and_then(|v| v.as_str()).unwrap_or_default();
                            if let Some(&want_v) = gate_param_targets.get(&pname) {
                                if let Some(dv) = p.get_mut("defaultValue") {
                                    let old_v = dv.as_f64().unwrap_or(0.0) as f32;
                                    if (old_v - want_v).abs() > 1e-4 {
                                        *dv = TtValue::F32(want_v.to_bits());
                                        let clean_p =
                                            crate::sink_slicer::sanitize_ui_label(&pname, "latch");
                                        ep_notes.push(UnlockActionSummary {
                                            target_kind: "门禁锁存默认值".to_string(),
                                            target_name: clean_p,
                                            detail: format!("defaultValue: {old_v} → {want_v}"),
                                        });
                                    }
                                }
                            }
                        }
                    }
                    Ok(())
                })
            {
                if !patches.is_empty() {
                    actions.extend(ep_notes);
                    all_patches.extend(patches);
                }
            }
        }
    }

    if all_patches.is_empty() {
        return Err("所选目标已处于解锁默认态，无需重复写回".to_string());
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

    let verify_model = AvatarBundleModel::extract(&verify_asset)
        .map_err(|e| format!("复验失败（模型语义重建错误）: {e}"))?;

    let verify_slice = crate::sink_slicer::build_backward_slice(&verify_model, selected_sinks);
    let verify_vm = SliceVm::new(&verify_model, &verify_slice);
    let mut boot_after = verify_vm.boot_snapshot(None);
    for _ in 0..4 {
        verify_vm.settle_full_cycle(&mut boot_after);
    }
    let remaining_sinks: Vec<LockSink> = crate::sink_slicer::detect_lock_sinks(&verify_model)
        .into_iter()
        .filter(|s| s.default_selected)
        .collect();
    let frame0_ok = verify_vm.is_goal_reached(&boot_after) && remaining_sinks.is_empty();

    Ok((
        UnlockReceipt {
            output_path: output_path.display().to_string(),
            source_sha256: bundle.source_sha256.clone(),
            output_sha256: verify_bundle.source_sha256,
            patch_count,
            total_patched_bytes,
            reparsed_object_count: verify_asset.objects.len(),
            frame0_verified_unlocked: frame0_ok,
            actions,
        },
        remaining_sinks,
        frame0_ok,
    ))
}
