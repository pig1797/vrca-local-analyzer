#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod ajisai_unlock;
mod menu_icons;
mod serialized_file;
mod sink_slicer;
mod solver_unlock;
mod typetree;
mod ui_html;
mod unityfs;
mod v3_engine;
mod vrca_model;

use serde::{Deserialize, Serialize};
use serialized_file::SerializedAssetFile;
use sha2::{Digest, Sha256};
use sink_slicer::{build_backward_slice, detect_lock_sinks, LockSink};
use solver_unlock::{execute_surgical_unlock, solve_slice_passwords, SolvedCandidate};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;
use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use unityfs::UnityFsBundle;
use vrca_model::{AvatarBundleModel, MenuAsset};
use wry::{DragDropEvent, WebViewBuilder};

#[derive(Debug)]
enum AppEvent {
    SendToJs(serde_json::Value),
}

#[derive(Debug, Deserialize)]
struct JsCommand {
    cmd: String,
    #[serde(default)]
    path: String,
    #[serde(default, rename = "exportDir")]
    export_dir: String,
    #[serde(default, rename = "lastOutputPath")]
    last_output_path: String,
    #[serde(default, rename = "sinkIds")]
    sink_ids: Option<Vec<String>>,
    #[serde(default)]
    report: Option<serde_json::Value>,
    #[serde(default, rename = "logText")]
    log_text: String,
}

#[derive(Debug, Serialize)]
struct ScanUiPayload {
    event: &'static str,
    summary: String,
    elapsed_ms: u128,
    source_sha256: String,
    avatar_name: String,
    unity_engine: String,
    sliced_machine_count: usize,
    relevant_param_count: usize,
    menu_binding_count: usize,
    contact_guard_count: usize,
    sinks: Vec<LockSink>,
    selected_sink_ids: Vec<String>,
    candidates: Vec<SolvedCandidate>,
    menus: HashMap<String, MenuAsset>,
    root_menu_id: Option<String>,
    trace_lines: Vec<String>,
}

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn perform_scan(
    path: &Path,
    override_sink_ids: Option<Vec<String>>,
) -> Result<ScanUiPayload, String> {
    perform_scan_with_context(path, override_sink_ids).map(|(p, _, _, _)| p)
}

fn perform_scan_with_context(
    path: &Path,
    override_sink_ids: Option<Vec<String>>,
) -> Result<
    (
        ScanUiPayload,
        UnityFsBundle,
        SerializedAssetFile,
        HashMap<i64, MenuAsset>,
    ),
    String,
> {
    let t0 = Instant::now();
    let bundle = UnityFsBundle::inspect(path)?;
    let extracted = bundle.extract_serialized_nodes(path)?;
    let cab = extracted
        .into_iter()
        .max_by_key(|n| n.bytes.len())
        .ok_or("未找到主序列化节点")?;
    let asset = SerializedAssetFile::parse(cab.node.index, cab.node.name, cab.bytes)?;
    let model = AvatarBundleModel::extract(&asset)?;

    let ajisai = ajisai_unlock::detect_ajisai_profile(&asset, &model);
    let (_sinks, mut effective_sinks, mut selected_sink_ids, slice, candidates) =
        if override_sink_ids.is_none() {
            let (v3_sinks, v3_cands) = v3_engine::analyze_v3_as_sinks_and_candidates(&model);
            if !v3_cands.is_empty() {
                let ids: Vec<String> = v3_sinks.iter().map(|s| s.sink_id.clone()).collect();
                let sl = build_backward_slice(&model, &v3_sinks);
                (v3_sinks.clone(), v3_sinks, ids, sl, v3_cands)
            } else {
                let sinks = detect_lock_sinks(&model);
                let effective_sinks: Vec<LockSink> = sinks
                    .iter()
                    .filter(|s| s.default_selected)
                    .cloned()
                    .collect();
                let selected_sink_ids: Vec<String> =
                    effective_sinks.iter().map(|s| s.sink_id.clone()).collect();
                let slice = build_backward_slice(&model, &effective_sinks);
                let mut candidates = solve_slice_passwords(&model, &slice);
                if candidates.is_empty() {
                    for gs in sinks.iter().filter(|s| {
                        s.kind == sink_slicer::SinkKind::GateLatchMachine
                            && s.confidence == "high"
                    }) {
                        let g_slice = build_backward_slice(&model, std::slice::from_ref(gs));
                        let mut g_cands = solve_slice_passwords(&model, &g_slice);
                        for gc in &mut g_cands {
                            gc.confidence = "reference".to_string();
                        }
                        if !g_cands.is_empty() {
                            candidates = g_cands;
                            break;
                        }
                    }
                }
                if candidates.is_empty() {
                    let maze_cands = solver_unlock::solve_submenu_maze_passwords(&model);
                    if !maze_cands.is_empty() {
                        candidates = maze_cands;
                    }
                }
                (sinks, effective_sinks, selected_sink_ids, slice, candidates)
            }
        } else {
            let mut sinks = detect_lock_sinks(&model);
            let (v3_sinks, _) = v3_engine::analyze_v3_as_sinks_and_candidates(&model);
            for vs in v3_sinks {
                if !sinks.iter().any(|s| {
                    s.controller_path_id == vs.controller_path_id
                        && s.machine_index == vs.machine_index
                }) {
                    sinks.push(vs);
                }
            }
            let ids = override_sink_ids.as_ref().unwrap();
            let effective_sinks: Vec<LockSink> = sinks
                .iter()
                .filter(|s| ids.iter().any(|id| id == &s.sink_id))
                .cloned()
                .collect();
            let selected_sink_ids: Vec<String> =
                effective_sinks.iter().map(|s| s.sink_id.clone()).collect();
            let slice = build_backward_slice(&model, &effective_sinks);
            let candidates = solve_slice_passwords(&model, &slice);
            (sinks, effective_sinks, selected_sink_ids, slice, candidates)
        };
    let elapsed_ms = t0.elapsed().as_millis();

    let total_machines: usize = model
        .controllers
        .iter()
        .filter(|c| c.is_active_playable)
        .map(|c| c.machines.len())
        .sum();
    let total_states: usize = model
        .controllers
        .iter()
        .filter(|c| c.is_active_playable)
        .flat_map(|c| c.machines.iter())
        .map(|m| m.states.len())
        .sum();

    let clean_avatar_name = sink_slicer::sanitize_ui_label(&model.avatar_name, "Avatar");
    let mut lines = Vec::new();
    lines.push(format!(
        "  <span class=\"log-muted\">模型名称:</span> <span class=\"log-cyan\">{}</span>  |  <span class=\"log-muted\">引擎:</span> {}  |  <span class=\"log-muted\">对象数:</span> {}",
        esc_html(&clean_avatar_name),
        esc_html(&bundle.version_engine),
        asset.objects.len()
    ));
    lines.push(format!(
        "  <span class=\"log-muted\">SHA-256 :</span> {}",
        &bundle.source_sha256
    ));
    lines.push(format!(
        "  <span class=\"log-muted\">状态规模:</span> 活动控制器 {} 个 · 共 {} 层状态机 / {} 个状态",
        model.controllers.iter().filter(|c| c.is_active_playable).count(),
        total_machines,
        total_states
    ));

    for ci in &model.crypto_indicators {
        let clean_t = sink_slicer::sanitize_ui_label(&ci.target_name, "加密资源");
        lines.push(format!(
            "  <span class=\"log-pink\">⚠ [数学加密特征]</span> [{}] <b>{}</b> — {}",
            esc_html(&ci.kind),
            esc_html(&clean_t),
            esc_html(&ci.detail)
        ));
    }

    if effective_sinks.is_empty() {
        if model.crypto_indicators.is_empty() {
            lines.push("  <span class=\"log-gold\">[结论] 未检出密码锁类的移动限制、遮挡罩或受门禁隐藏的核心网格。</span>".to_string());
        } else {
            lines.push("  <span class=\"log-pink\">[结论] 检出外部密钥/OSC 数学加密锁（网格或贴图在包内已数学加密，无内置恢复动画，无法离线无密钥还原）。</span>".to_string());
        }
    } else {
        lines.push(format!(
            "  <span class=\"log-pink\">[封锁终点识别]</span> 已自动锁定 <b>{}</b> 处核心封锁层：",
            effective_sinks.len()
        ));
        for s in &effective_sinks {
            let clean_layer = sink_slicer::sanitize_ui_label(
                &s.layer_name,
                &format!("Machine#{}", s.machine_index),
            );
            let clean_gate = sink_slicer::sanitize_ui_label(&s.gate_summary, "内部参数门禁");
            let vert_info = if s.total_vertices > 0 {
                format!(" · 关联顶点 {}", s.total_vertices)
            } else {
                String::new()
            };
            lines.push(format!(
                "    • <span class=\"log-cyan\">{}</span> · [{} / {}] 状态 #{} → #{} · {}{}",
                esc_html(&s.kind_label),
                esc_html(&s.playable_slot),
                esc_html(&clean_layer),
                s.locked_state,
                s.unlock_state,
                esc_html(&clean_gate),
                vert_info
            ));
        }
        lines.push(format!(
            "  <span class=\"log-cyan\">[反向因果切片]</span> 从 {} 层状态机精准收敛至 <b>{}</b> 个核心关联层 · 关联参数 {} 个 · 关联菜单按键 {} 个",
            total_machines,
            slice.sliced_machines.len(),
            slice.relevant_params.len(),
            slice.menu_bindings.len()
        ));
        for cg in &slice.contact_guards {
            let clean_note = sink_slicer::sanitize_ui_label(&cg.note, "接触器前置门禁");
            lines.push(format!(
                "  <span class=\"log-gold\">[接触器门禁提示] {}</span>",
                esc_html(&clean_note)
            ));
        }
    }

    if ajisai.is_detected() && effective_sinks.is_empty() {
        let sink = LockSink {
            sink_id: "ajisai_crypto_lock".to_string(),
            kind: sink_slicer::SinkKind::GateLatchMachine,
            kind_label: "AjisaiFlow 加密保护（已适配离线 GPU 解耦）".to_string(),
            controller_path_id: ajisai
                .mesh_unlock_layers
                .first()
                .map(|x| x.0)
                .or_else(|| ajisai.tk_fx_layers.first().map(|x| x.0))
                .unwrap_or(0),
            controller_name: "AjisaiFlow".to_string(),
            playable_slot: "FX".to_string(),
            machine_index: ajisai
                .mesh_unlock_layers
                .first()
                .map(|x| x.1)
                .unwrap_or(0),
            layer_name: "AjisaiFlow 加密保护".to_string(),
            locked_state: 0,
            locked_state_name: "Encrypted".to_string(),
            unlock_state: ajisai
                .mesh_unlock_layers
                .first()
                .map(|x| x.2)
                .unwrap_or(1),
            unlock_state_name: "Decrypted".to_string(),
            affected_objects: vec![format!(
                "{} 个加密材质 / {} 组加密贴图 / {} 个锁定网格",
                ajisai.ar_material_pids.len(),
                ajisai.tex_pairs.len(),
                ajisai.locked_smrs.len()
            )],
            affected_game_object_ids: Vec::new(),
            total_vertices: 0,
            gate_summary: "已适配 AjisaiFlow 加密效果（GPU 恢复 32-bit TK + 网格还原 + FX 解除）".to_string(),
            confidence: "high".to_string(),
            default_selected: true,
        };
        selected_sink_ids.push(sink.sink_id.clone());
        effective_sinks.push(sink);
    }

    let summary = if ajisai.is_detected() {
        lines.push(format!(
            "  <span class=\"log-green\">✓ [AjisaiFlow 加密保护已适配]</span> 检出 {} 个加密材质 / {} 组加密贴图 / {} 个锁定网格",
            ajisai.ar_material_pids.len(),
            ajisai.tex_pairs.len(),
            ajisai.locked_smrs.len()
        ));
        lines.push(
            "  <span class=\"log-gold\">  ↳ 请直接点击上方【UNLOCK 移除密码锁】，将自动通过 GPU 离线恢复贴图密钥并还原全部锁定网格与控制器层</span>"
                .to_string(),
        );
        format!(
            "✓ 已检出并适配 AjisaiFlow 加密保护（{} 材质 / {} 锁定网格，请直接点击「UNLOCK 移除密码锁」）",
            ajisai.ar_material_pids.len(),
            ajisai.locked_smrs.len()
        )
    } else if let Some(first) = candidates.first() {
        lines.push(format!(
            "  <span class=\"log-green\">✓ [密码反解成功]</span> 菜单路径: <b>{}</b>  |  密码: <span class=\"log-gold\">{}</span>",
            esc_html(&first.menu_route),
            esc_html(&first.display_code)
        ));
        if let Some(ref cnote) = first.requires_contact_prepulse {
            let clean_cnote = sink_slicer::sanitize_ui_label(cnote, "需先触发接触器解除前置复位");
            lines.push(format!(
                "  <span class=\"log-gold\">  ↳ 注意: {}（也可直接点上方【UNLOCK 移除密码锁】一键彻底拆除）</span>",
                esc_html(&clean_cnote)
            ));
        }
        format!(
            "✓ 分析完成 · 检出密码: {}（路径: {}）",
            first.display_code, first.menu_route
        )
    } else if !effective_sinks.is_empty() {
        lines.push(
            "  <span class=\"log-gold\">[提示] 检出外部 OSC / 混淆或接触器门禁状态机封锁层（未找到纯菜单按键解，可尝试点击上方【UNLOCK 移除密码锁】执行拆除与复验）</span>"
                .to_string(),
        );
        format!(
            "检出 {} 处无菜单解/OSC 状态机封锁层（可尝试点击「UNLOCK 移除密码锁」拆除并复验）",
            effective_sinks.len()
        )
    } else if !model.crypto_indicators.is_empty() {
        "⚠ 检出外部密钥/OSC 加密锁（网格/贴图在包内已数学加密，无内置恢复动画，无法离线无密钥还原）".to_string()
    } else {
        "分析完成 · 未检出密码锁结构".to_string()
    };

    let mut menu_map = HashMap::new();
    for (id, m) in &model.menus {
        menu_map.insert(id.to_string(), m.clone());
    }
    let root_menu_id = model.root_menu_ids.first().map(|id| id.to_string());

    let payload = ScanUiPayload {
        event: "scan_done",
        summary,
        elapsed_ms,
        source_sha256: bundle.source_sha256.clone(),
        avatar_name: clean_avatar_name,
        unity_engine: bundle.version_engine.clone(),
        sliced_machine_count: slice.sliced_machines.len(),
        relevant_param_count: slice.relevant_params.len(),
        menu_binding_count: slice.menu_bindings.len(),
        contact_guard_count: slice.contact_guards.len(),
        sinks: effective_sinks,
        selected_sink_ids,
        candidates,
        menus: menu_map,
        root_menu_id,
        trace_lines: lines,
    };
    Ok((payload, bundle, asset, model.menus))
}

fn default_unlocked_output_path(source: &Path, export_dir: &str) -> PathBuf {
    let stem = source
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("avatar");
    let dir = if !export_dir.trim().is_empty() {
        PathBuf::from(export_dir.trim())
    } else {
        source
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    };
    let mut candidate = dir.join(format!("{stem}_已去锁.vrca"));
    let mut seq = 2usize;
    while candidate.exists() {
        candidate = dir.join(format!("{stem}_已去锁_{seq}.vrca"));
        seq += 1;
    }
    candidate
}

fn perform_unlock(
    source_path: &Path,
    output_path: &Path,
    override_sink_ids: Option<Vec<String>>,
) -> Result<(solver_unlock::UnlockReceipt, u128), String> {
    let t0 = Instant::now();
    let bundle = UnityFsBundle::inspect(source_path)?;
    let extracted = bundle.extract_serialized_nodes(source_path)?;
    let cab = extracted
        .into_iter()
        .max_by_key(|n| n.bytes.len())
        .ok_or("未找到主序列化节点")?;
    let asset = SerializedAssetFile::parse(cab.node.index, cab.node.name, cab.bytes)?;
    let model = AvatarBundleModel::extract(&asset)?;
    let ajisai = ajisai_unlock::detect_ajisai_profile(&asset, &model);
    if ajisai.is_detected() {
        let receipt = ajisai_unlock::execute_ajisai_surgical_unlock(
            &bundle,
            &asset,
            &model,
            &ajisai,
            source_path,
            output_path,
        )?;
        return Ok((receipt, t0.elapsed().as_millis()));
    }
    let (v3_sinks, _) = v3_engine::analyze_v3_as_sinks_and_candidates(&model);
    let mut all_sinks = v3_sinks;
    for ls in detect_lock_sinks(&model) {
        if !all_sinks.iter().any(|s| {
            s.controller_path_id == ls.controller_path_id && s.machine_index == ls.machine_index
        }) {
            all_sinks.push(ls);
        }
    }
    if all_sinks.is_empty() {
        return Err("该模型未检出可拆除的密码锁封锁层".to_string());
    }

    let selected: Vec<LockSink> = match override_sink_ids {
        Some(ids) if !ids.is_empty() => all_sinks
            .into_iter()
            .filter(|s| ids.iter().any(|id| id == &s.sink_id))
            .collect(),
        _ => {
            let auto: Vec<LockSink> = all_sinks
                .iter()
                .filter(|s| s.default_selected)
                .cloned()
                .collect();
            if auto.is_empty() {
                vec![all_sinks[0].clone()]
            } else {
                auto
            }
        }
    };

    let receipt =
        execute_surgical_unlock(&bundle, &asset, &model, &selected, source_path, output_path)?;
    Ok((receipt, t0.elapsed().as_millis()))
}

fn run_redacted_cli_selftest(args: &[String]) -> i32 {

    let mut out_file: Option<PathBuf> = None;
    let mut unlock_pair: Option<(PathBuf, PathBuf)> = None;
    let mut test_icons = false;
    let mut samples: Vec<PathBuf> = Vec::new();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--self-test" => i += 1,
            "--test-icons" => {
                test_icons = true;
                i += 1;
            }
            "--out" if i + 1 < args.len() => {
                out_file = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--samples-file" if i + 1 < args.len() => {
                if let Ok(txt) = std::fs::read_to_string(&args[i + 1]) {
                    for line in txt.lines() {
                        let t = line.trim().trim_start_matches('\u{feff}');
                        if !t.is_empty() {
                            samples.push(PathBuf::from(t));
                        }
                    }
                }
                i += 2;
            }
            "--unlock-test" if i + 2 < args.len() => {
                unlock_pair = Some((PathBuf::from(&args[i + 1]), PathBuf::from(&args[i + 2])));
                i += 3;
            }
            other => {
                samples.push(PathBuf::from(other));
                i += 1;
            }
        }
    }

    let mut results = Vec::new();
    for sp in &samples {
        let label = sp
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("sample")
            .to_string();
        match perform_scan_with_context(sp, None) {
            Ok((res, bundle, asset, menus_raw)) => {
                let (icon_count, icon_elapsed_ms) = if test_icons {
                    let ti0 = Instant::now();
                    let ic = menu_icons::extract_menu_icon_data_urls(sp, &bundle, &asset, &menus_raw);
                    (Some(ic.len()), Some(ti0.elapsed().as_millis()))
                } else {
                    (None, None)
                };
                let redacted_cands: Vec<serde_json::Value> = res
                    .candidates
                    .iter()
                    .map(|c| {
                        let mut h = Sha256::new();
                        h.update(c.display_code.as_bytes());
                        let digest = format!("{:x}", h.finalize());
                        serde_json::json!({
                            "step_count": c.steps.len(),
                            "code_sha256_12": &digest[..12],
                            "confidence": c.confidence,
                            "method": c.method,
                            "requires_contact_prepulse": c.requires_contact_prepulse.is_some(),
                            "verified_negative_rejections": c.verified_negative_rejections,
                        })
                    })
                    .collect();
                let redacted_sinks: Vec<serde_json::Value> = res
                    .sinks
                    .iter()
                    .map(|s| {
                        serde_json::json!({
                            "kind": s.kind,
                            "playable_slot": s.playable_slot,
                            "machine_index": s.machine_index,
                            "locked_state": s.locked_state,
                            "unlock_state": s.unlock_state,
                            "total_vertices": s.total_vertices,
                            "gate_summary": s.gate_summary,
                            "confidence": s.confidence,
                        })
                    })
                    .collect();
                results.push(serde_json::json!({
                    "sample": label,
                    "status": "ok",
                    "elapsed_ms": res.elapsed_ms,
                    "source_sha256": res.source_sha256,
                    "engine": res.unity_engine,
                    "sliced_machines": res.sliced_machine_count,
                    "relevant_params": res.relevant_param_count,
                    "menu_bindings": res.menu_binding_count,
                    "contact_guards": res.contact_guard_count,
                    "sink_count": redacted_sinks.len(),
                    "sinks": redacted_sinks,
                    "candidate_count": redacted_cands.len(),
                    "candidates_redacted": redacted_cands,
                    "decoded_icon_count": icon_count,
                    "icon_elapsed_ms": icon_elapsed_ms,
                }));
            }
            Err(e) => {
                results.push(serde_json::json!({
                    "sample": label,
                    "status": "error",
                    "error": e,
                }));
            }
        }
    }

    let mut unlock_result = serde_json::Value::Null;
    if let Some((src, dst)) = unlock_pair {
        if dst.exists() {
            let _ = std::fs::remove_file(&dst);
        }
        match perform_unlock(&src, &dst, None) {
            Ok((rec, ms)) => {
                unlock_result = serde_json::json!({
                    "status": "ok",
                    "elapsed_ms": ms,
                    "source_sha256": rec.source_sha256,
                    "output_sha256": rec.output_sha256,
                    "patch_count": rec.patch_count,
                    "total_patched_bytes": rec.total_patched_bytes,
                    "reparsed_object_count": rec.reparsed_object_count,
                    "frame0_verified_unlocked": rec.frame0_verified_unlocked,
                    "actions": rec.actions,
                });
            }
            Err(e) => {
                unlock_result = serde_json::json!({
                    "status": "error",
                    "error": e,
                });
            }
        }
    }

    let payload = serde_json::json!({
        "scans": results,
        "unlock_verification": unlock_result,
    });
    let text = serde_json::to_string_pretty(&payload).unwrap_or_default();
    if let Some(out) = out_file {
        if let Some(p) = out.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let _ = std::fs::write(out, &text);
    } else {
        println!("{text}");
    }
    0
}

fn handle_ipc_command(raw: String, proxy: EventLoopProxy<AppEvent>) {
    let Ok(cmd) = serde_json::from_str::<JsCommand>(&raw) else {
        return;
    };
    match cmd.cmd.as_str() {
        "browse_vrca" => {
            std::thread::spawn(move || {
                let mut dlg = rfd::FileDialog::new()
                    .set_title("选择 VRChat Avatar (.vrca) 模型文件")
                    .add_filter("VRChat Avatar", &["vrca"]);
                if let Ok(profile) = std::env::var("USERPROFILE") {
                    let dl = PathBuf::from(profile).join("Downloads");
                    if dl.exists() {
                        dlg = dlg.set_directory(dl);
                    }
                }
                if let Some(file) = dlg.pick_file() {
                    let _ = proxy.send_event(AppEvent::SendToJs(serde_json::json!({
                        "event": "file_selected",
                        "path": file.display().to_string(),
                    })));
                }
            });
        }
        "choose_export_dir" => {
            std::thread::spawn(move || {
                if let Some(folder) = rfd::FileDialog::new()
                    .set_title("选择去锁模型导出目录")
                    .pick_folder()
                {
                    let _ = proxy.send_event(AppEvent::SendToJs(serde_json::json!({
                        "event": "export_dir_selected",
                        "dir": folder.display().to_string(),
                    })));
                }
            });
        }
        "open_export_dir" => {
            let last_file = cmd.last_output_path.trim();
            if !last_file.is_empty() && Path::new(last_file).exists() {
                let _ = std::process::Command::new("explorer.exe")
                    .arg(format!("/select,{}", last_file))
                    .spawn();
            } else {
                let target_dir = if !cmd.export_dir.trim().is_empty() {
                    PathBuf::from(cmd.export_dir.trim())
                } else if !cmd.path.trim().is_empty() {
                    Path::new(cmd.path.trim())
                        .parent()
                        .map(Path::to_path_buf)
                        .unwrap_or_else(|| PathBuf::from("."))
                } else {
                    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
                };
                let _ = std::fs::create_dir_all(&target_dir);
                let _ = std::process::Command::new("explorer.exe")
                    .arg(&target_dir)
                    .spawn();
            }
        }
        "save_report" => {
            std::thread::spawn(move || {
                if let Some(out) = rfd::FileDialog::new()
                    .set_title("保存分析报告")
                    .set_file_name("vrca_reverse_report.json")
                    .add_filter("JSON 报告", &["json"])
                    .add_filter("文本日志", &["txt"])
                    .save_file()
                {
                    let is_txt = out
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("txt"))
                        .unwrap_or(false);
                    let content = if is_txt || cmd.report.is_none() {
                        cmd.log_text
                    } else {
                        serde_json::to_string_pretty(&cmd.report).unwrap_or(cmd.log_text)
                    };
                    let msg = match std::fs::write(&out, content) {
                        Ok(()) => format!("报告已保存至: {}", out.display()),
                        Err(e) => format!("保存失败: {e}"),
                    };
                    let _ = proxy.send_event(AppEvent::SendToJs(serde_json::json!({
                        "event": "toast",
                        "text": msg,
                    })));
                }
            });
        }
        "scan_vrca" => {
            let p = PathBuf::from(cmd.path.trim().trim_matches('"'));
            let path_str = p.display().to_string();
            std::thread::spawn(move || match perform_scan_with_context(&p, None) {
                Ok((payload, bundle, asset, menus_raw)) => {
                    if let Ok(val) = serde_json::to_value(payload) {
                        let _ = proxy.send_event(AppEvent::SendToJs(val));
                    }
                    let icons = menu_icons::extract_menu_icon_data_urls(&p, &bundle, &asset, &menus_raw);
                    if !icons.is_empty() {
                        let _ = proxy.send_event(AppEvent::SendToJs(serde_json::json!({
                            "event": "menu_icons_loaded",
                            "path": path_str,
                            "icons": icons,
                        })));
                    }
                }
                Err(err) => {
                    let _ = proxy.send_event(AppEvent::SendToJs(serde_json::json!({
                        "event": "op_error",
                        "error": err,
                    })));
                }
            });
        }
        "load_menu" => {
            let p = PathBuf::from(cmd.path.trim().trim_matches('"'));
            let path_str = p.display().to_string();
            std::thread::spawn(move || {
                let res = (|| -> Result<
                    (
                        serde_json::Value,
                        UnityFsBundle,
                        SerializedAssetFile,
                        HashMap<i64, MenuAsset>,
                    ),
                    String,
                > {
                    let t0 = Instant::now();
                    let bundle = UnityFsBundle::inspect(&p)?;
                    let extracted = bundle.extract_serialized_nodes(&p)?;
                    let cab = extracted
                        .into_iter()
                        .max_by_key(|n| n.bytes.len())
                        .ok_or("未找到主序列化节点")?;
                    let asset = SerializedAssetFile::parse(cab.node.index, cab.node.name, cab.bytes)?;
                    let model = AvatarBundleModel::extract(&asset)?;
                    let mut menu_map = HashMap::new();
                    for (id, m) in &model.menus {
                        menu_map.insert(id.to_string(), m.clone());
                    }
                    let root_menu_id = model.root_menu_ids.first().map(|id| id.to_string());
                    let clean_avatar = sink_slicer::sanitize_ui_label(&model.avatar_name, "Avatar");
                    let val = serde_json::json!({
                        "event": "menu_loaded",
                        "path": path_str,
                        "avatar_name": clean_avatar,
                        "menus": menu_map,
                        "root_menu_id": root_menu_id,
                        "elapsed_ms": t0.elapsed().as_millis(),
                    });
                    Ok((val, bundle, asset, model.menus))
                })();
                match res {
                    Ok((val, bundle, asset, menus_raw)) => {
                        let _ = proxy.send_event(AppEvent::SendToJs(val));
                        let icons = menu_icons::extract_menu_icon_data_urls(&p, &bundle, &asset, &menus_raw);
                        if !icons.is_empty() {
                            let _ = proxy.send_event(AppEvent::SendToJs(serde_json::json!({
                                "event": "menu_icons_loaded",
                                "path": path_str,
                                "icons": icons,
                            })));
                        }
                    }
                    Err(err) => {
                        let _ = proxy.send_event(AppEvent::SendToJs(serde_json::json!({
                            "event": "menu_error",
                            "error": err,
                        })));
                    }
                }
            });
        }
        "unlock_vrca" => {
            let src = PathBuf::from(cmd.path.trim().trim_matches('"'));
            let out = default_unlocked_output_path(&src, &cmd.export_dir);
            std::thread::spawn(move || match perform_unlock(&src, &out, None) {
                Ok((rec, elapsed_ms)) => {
                    let mut lines = Vec::new();
                    lines.push(format!(
                        "  <span class=\"log-green\">✓ 去锁写回成功！耗时 {} ms · 共写入 {} 处等长补丁 ({} 字节)</span>",
                        elapsed_ms, rec.patch_count, rec.total_patched_bytes
                    ));
                    for a in &rec.actions {
                        lines.push(format!(
                            "    · <span class=\"log-cyan\">[{}]</span> {} — {}",
                            esc_html(&a.target_kind),
                            esc_html(&a.target_name),
                            esc_html(&a.detail)
                        ));
                    }
                    lines.push(format!(
                        "  <span class=\"log-muted\">独立二次复解析:</span> {} 个对象完整性通过 · 第 0~10 帧状态机稳态解锁校验 = <b>{}</b>",
                        rec.reparsed_object_count, rec.frame0_verified_unlocked
                    ));
                    lines.push(format!(
                        "  <span class=\"log-gold\">输出文件: {}</span>",
                        esc_html(&rec.output_path)
                    ));
                    lines.push(format!(
                        "  <span class=\"log-muted\">输出 SHA-256: {}</span>",
                        &rec.output_sha256
                    ));
                    let _ = proxy.send_event(AppEvent::SendToJs(serde_json::json!({
                        "event": "unlock_done",
                        "elapsed_ms": elapsed_ms,
                        "receipt": rec,
                        "trace_lines": lines,
                    })));
                }
                Err(err) => {
                    let _ = proxy.send_event(AppEvent::SendToJs(serde_json::json!({
                        "event": "op_error",
                        "error": err,
                    })));
                }
            });
        }
        _ => {}
    }
}

fn load_window_icon() -> Option<tao::window::Icon> {
    let ico_bytes = include_bytes!("../assets/app.ico");
    if ico_bytes.len() < 22 {
        return None;
    }
    let count = u16::from_le_bytes([ico_bytes[4], ico_bytes[5]]) as usize;
    if count == 0 || ico_bytes.len() < 6 + count * 16 {
        return None;
    }

    let mut best: Option<(u32, usize, usize)> = None;
    for i in 0..count {
        let base = 6 + i * 16;
        let w = if ico_bytes[base] == 0 { 256u32 } else { ico_bytes[base] as u32 };
        let size = u32::from_le_bytes(ico_bytes[base + 8..base + 12].try_into().ok()?) as usize;
        let offset = u32::from_le_bytes(ico_bytes[base + 12..base + 16].try_into().ok()?) as usize;
        if offset.saturating_add(size) <= ico_bytes.len() && size > 40 {

            if &ico_bytes[offset..offset + 4] != b"\x89PNG"
                && best.map(|b| w >= b.0).unwrap_or(true)
            {
                best = Some((w, offset, size));
            }
        }
    }
    let (_, off, sz) = best?;
    let dib = &ico_bytes[off..off + sz];
    let hdr_size = u32::from_le_bytes(dib[0..4].try_into().ok()?) as usize;
    let width = i32::from_le_bytes(dib[4..8].try_into().ok()?) as usize;
    let height_2x = i32::from_le_bytes(dib[8..12].try_into().ok()?).unsigned_abs() as usize;
    let height = height_2x / 2;
    let bpp = u16::from_le_bytes(dib[14..16].try_into().ok()?);
    if bpp != 32 || width == 0 || height == 0 || hdr_size + width * height * 4 > dib.len() {
        return None;
    }
    let pixels = &dib[hdr_size..hdr_size + width * height * 4];
    let mut rgba = vec![0u8; width * height * 4];
    for y in 0..height {
        let src_row = (height - 1 - y) * width * 4;
        let dst_row = y * width * 4;
        for x in 0..width {
            let b = pixels[src_row + x * 4];
            let g = pixels[src_row + x * 4 + 1];
            let r = pixels[src_row + x * 4 + 2];
            let a = pixels[src_row + x * 4 + 3];
            rgba[dst_row + x * 4] = r;
            rgba[dst_row + x * 4 + 1] = g;
            rgba[dst_row + x * 4 + 2] = b;
            rgba[dst_row + x * 4 + 3] = a;
        }
    }
    tao::window::Icon::from_rgba(rgba, width as u32, height as u32).ok()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--self-test") {
        std::process::exit(run_redacted_cli_selftest(&args));
    }

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let mut wb = WindowBuilder::new()
        .with_title("VRCA Reverse Unlocker v3.1.3")
        .with_inner_size(LogicalSize::new(960.0, 820.0))
        .with_min_inner_size(LogicalSize::new(820.0, 620.0));
    if let Some(icon) = load_window_icon() {
        wb = wb.with_window_icon(Some(icon));
    }
    let window = wb.build(&event_loop).expect("创建主窗口失败");

    let ipc_proxy = proxy.clone();
    let drop_proxy = proxy.clone();

    let mut web_ctx = wry::WebContext::new(
        std::env::var("LOCALAPPDATA")
            .ok()
            .map(|p| PathBuf::from(p).join("VRCA_ReverseUnlocker_WebView2")),
    );

    let webview = WebViewBuilder::with_web_context(&mut web_ctx)
        .with_html(ui_html::INDEX_HTML)
        .with_background_color((4, 6, 15, 255))
        .with_ipc_handler(move |req| {
            handle_ipc_command(req.body().clone(), ipc_proxy.clone());
        })
        .with_drag_drop_handler(move |event| {
            match event {
                DragDropEvent::Enter { .. } => {
                    let _ = drop_proxy.send_event(AppEvent::SendToJs(serde_json::json!({
                        "event": "drag_hover",
                        "hover": true,
                    })));
                }
                DragDropEvent::Leave => {
                    let _ = drop_proxy.send_event(AppEvent::SendToJs(serde_json::json!({
                        "event": "drag_hover",
                        "hover": false,
                    })));
                }
                DragDropEvent::Drop { paths, .. } => {
                    if let Some(first) = paths.first() {
                        let _ = drop_proxy.send_event(AppEvent::SendToJs(serde_json::json!({
                            "event": "file_selected",
                            "path": first.display().to_string(),
                        })));
                    } else {
                        let _ = drop_proxy.send_event(AppEvent::SendToJs(serde_json::json!({
                            "event": "drag_hover",
                            "hover": false,
                        })));
                    }
                }
                _ => {}
            }
            true
        })
        .build(&window)
        .expect("初始化 WebView2 界面失败，请确认系统已包含 Microsoft Edge WebView2 Runtime");

    let initial_arg_path = args
        .get(1)
        .filter(|s| !s.starts_with('-'))
        .cloned();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::NewEvents(StartCause::Init) => {
                if let Some(ref p) = initial_arg_path {
                    let js = format!(
                        "window.__fromRust && window.__fromRust({});",
                        serde_json::json!({ "event": "file_selected", "path": p })
                    );
                    let _ = webview.evaluate_script(&js);
                }
            }
            Event::UserEvent(AppEvent::SendToJs(val)) => {
                if let Ok(json_str) = serde_json::to_string(&val) {
                    let script = format!("window.__fromRust && window.__fromRust({json_str});");
                    let _ = webview.evaluate_script(&script);
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}
