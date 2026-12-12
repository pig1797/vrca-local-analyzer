pub const INDEX_HTML: &str = r##"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>VRChat Avatar 密码分析工具</title>
<style>  :root {
    --bg-a: rgb(3, 5, 14);
    --bg-b: rgb(18, 8, 31);
    --panel: rgb(12, 18, 35);
    --input: rgb(7, 12, 25);
    --border: rgb(44, 246, 255);
    --cyan: rgb(0, 229, 255);
    --magenta: rgb(255, 43, 214);
    --emerald: rgb(60, 210, 125);
    --text: rgb(237, 252, 255);
    --muted: rgb(116, 154, 170);
    --warn: rgb(255, 204, 64);
    --trace-fg: rgb(119, 255, 232);
  }
  * { box-sizing: border-box; user-select: none; }
  html, body {
    margin: 0; padding: 0; width: 100%; height: 100%; overflow: hidden;
    font-family: "Microsoft YaHei UI", "Segoe UI", sans-serif;
    font-size: 12.7px; color: var(--text);
    background:
      radial-gradient(130px 130px at 40px 200px, rgba(0, 229, 255, 0.135), transparent 100%),
      radial-gradient(150px 130px at calc(100% - 30px) 60px, rgba(255, 43, 214, 0.12), transparent 100%),
      repeating-linear-gradient(0deg, rgba(0, 229, 255, 0.085) 0 1px, transparent 1px 42px),
      repeating-linear-gradient(90deg, rgba(0, 229, 255, 0.085) 0 1px, transparent 1px 42px),
      linear-gradient(135deg, var(--bg-a), var(--bg-b));
  }

  ::-webkit-scrollbar { width: 10px; height: 10px; }
  ::-webkit-scrollbar-track { background: rgb(6, 11, 22); }
  ::-webkit-scrollbar-thumb {
    background: rgba(0, 229, 255, 0.28);
    border-radius: 5px;
    border: 2px solid rgb(6, 11, 22);
  }
  ::-webkit-scrollbar-thumb:hover { background: rgba(0, 229, 255, 0.48); }
  ::-webkit-scrollbar-corner { background: rgb(6, 11, 22); }

  .app-root {
    display: flex; flex-direction: column;
    width: 100%; height: 100%;
    padding: 18px 18px 14px 18px;
  }

  .round-panel {
    position: relative;
    flex-shrink: 0;
  }
  .round-panel.ticks-magenta::before,
  .round-panel.ticks-cyan::before {
    content: ""; position: absolute; left: 8px; top: 8px;
    width: 24px; height: 24px; pointer-events: none; z-index: 3;
  }
  .round-panel.ticks-magenta::after,
  .round-panel.ticks-cyan::after {
    content: ""; position: absolute; right: 8px; bottom: 8px;
    width: 24px; height: 24px; pointer-events: none; z-index: 3;
  }
  .round-panel.ticks-magenta::before {
    border-top: 2px solid rgba(255, 43, 214, 0.78);
    border-left: 2px solid rgba(255, 43, 214, 0.78);
  }
  .round-panel.ticks-magenta::after {
    border-bottom: 2px solid rgba(255, 43, 214, 0.78);
    border-right: 2px solid rgba(255, 43, 214, 0.78);
  }
  .round-panel.ticks-cyan::before {
    border-top: 2px solid rgba(0, 229, 255, 0.78);
    border-left: 2px solid rgba(0, 229, 255, 0.78);
  }
  .round-panel.ticks-cyan::after {
    border-bottom: 2px solid rgba(0, 229, 255, 0.78);
    border-right: 2px solid rgba(0, 229, 255, 0.78);
  }

  .r-btn {
    position: relative;
    display: inline-flex; align-items: center; justify-content: center;
    border-radius: 10px;
    font-family: "Microsoft YaHei UI", sans-serif;
    font-size: 12.7px; font-weight: 400;
    cursor: pointer; outline: none;
    background: linear-gradient(180deg, rgb(36, 46, 63), rgb(6, 16, 33));
    color: #fff;
    border: 1px solid rgba(255, 255, 255, 0.42);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.24);
    transition: filter 0.08s ease;
    white-space: nowrap;
  }
  .r-btn:hover:not(:disabled) {
    filter: brightness(1.16);
    border-color: rgba(255, 255, 255, 0.75);
  }
  .r-btn:active:not(:disabled) {
    filter: brightness(0.92);
  }
  .r-btn:disabled {
    background: linear-gradient(180deg, rgb(62, 72, 84), rgb(32, 42, 54)) !important;
    color: rgb(125, 139, 150) !important;
    border-color: rgba(125, 139, 150, 0.28) !important;
    box-shadow: none !important;
    cursor: default;
  }

  .header-panel {
    height: 112px;
    border-radius: 18px;
    background: linear-gradient(135deg, rgb(13, 18, 36), rgb(38, 10, 48));
    border: 1px solid rgba(0, 229, 255, 0.63);
    margin-bottom: 16px;
  }
  .hdr-bar {
    position: absolute; left: 18px; top: 16px; width: 6px; height: 66px;
    border-radius: 4px;
    background: linear-gradient(135deg, var(--magenta), var(--cyan));
  }
  .hdr-title {
    position: absolute; left: 38px; top: 13px;
    font-family: Consolas, monospace; font-size: 25px; font-weight: 700;
    color: var(--text); letter-spacing: 0.3px; line-height: 1.1;
  }
  .hdr-ver {
    position: absolute; left: 42px; top: 56px;
    font-family: Consolas, monospace; font-size: 11.8px; font-weight: 700;
    color: var(--cyan);
  }
  .hdr-disc {
    position: absolute; left: 42px; right: 170px; top: 82px;
    font-size: 11.5px; color: var(--muted);
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .hdr-mode {
    position: absolute; right: 22px; top: 18px;
    font-family: Consolas, monospace; font-size: 13.3px; font-weight: 700;
    color: var(--warn);
  }
  .hdr-badge {
    position: absolute; right: 20px; top: 48px;
    width: 122px; height: 36px; border-radius: 10px;
    background: linear-gradient(180deg, rgb(90, 56, 90), rgb(60, 26, 60));
    border: 1px solid rgba(237, 252, 255, 0.42);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.22);
    display: flex; align-items: center; justify-content: center;
    font-size: 11.5px; font-weight: 700; color: var(--text);
  }
  .hdr-lang-bar {
    position: absolute; right: 152px; top: 51px;
    display: flex; gap: 4px; z-index: 4;
  }
  .hdr-lang-btn {
    background: rgba(12, 18, 35, 0.85); color: var(--muted);
    border: 1px solid rgba(0, 229, 255, 0.35); border-radius: 7px;
    padding: 5px 8px; font-size: 11px; cursor: pointer; font-family: inherit;
  }
  .hdr-lang-btn:hover { color: #fff; border-color: var(--cyan); }
  .hdr-lang-btn.active {
    background: rgba(0, 229, 255, 0.22); border-color: var(--cyan);
    color: #fff; font-weight: 700;
  }

  .source-panel {
    height: 94px;
    border-radius: 16px;
    background: linear-gradient(135deg, rgb(9, 15, 30), rgb(12, 24, 42));
    border: 1px solid rgba(0, 229, 255, 0.41);
    margin-bottom: 14px;
  }
  .src-title {
    position: absolute; left: 18px; top: 14px;
    font-family: Consolas, monospace; font-size: 13.3px; font-weight: 700; color: var(--cyan);
  }
  .src-hint {
    position: absolute; left: 224px; right: 20px; top: 15px;
    font-size: 11.5px; color: var(--muted);
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .drop-box {
    position: absolute; left: 16px; right: 118px; top: 42px; height: 38px;
    border-radius: 10px;
    background: linear-gradient(135deg, rgb(7, 12, 25), rgb(11, 20, 42));
    border: 1px solid rgba(0, 229, 255, 0.47);
    display: flex; align-items: center; padding: 0 12px;
  }
  .drop-box input {
    width: 100%; border: none; outline: none; background: transparent;
    color: var(--text); font-family: Consolas, "Microsoft YaHei UI", monospace;
    font-size: 13px; user-select: text;
  }
  .btn-browse-vrca {
    position: absolute; right: 18px; top: 42px; width: 90px; height: 38px;
    background: linear-gradient(180deg, rgb(36, 56, 76), rgb(8, 26, 46));
  }

  .action-panel {
    height: 92px;
    border-radius: 16px;
    background: linear-gradient(135deg, rgb(10, 14, 28), rgb(24, 8, 36));
    border: 1px solid rgba(255, 43, 214, 0.36);
    margin-bottom: 16px;
  }
  .act-title {
    position: absolute; left: 18px; top: 12px;
    font-family: Consolas, monospace; font-size: 13.3px; font-weight: 700; color: var(--magenta);
  }
  .act-row {
    position: absolute; left: 18px; right: 18px; top: 38px; height: 42px;
    display: grid; grid-template-columns: 1fr 1fr; gap: 12px;
  }
  .btn-primary-scan {
    height: 42px; border-radius: 14px;
    font-size: 15px; font-weight: 700;
    background: linear-gradient(180deg, rgb(18, 247, 255), rgb(0, 217, 243));
    color: rgb(4, 8, 16);
    border: 1px solid rgb(44, 246, 255);
  }
  .btn-primary-unlock {
    height: 42px; border-radius: 14px;
    font-size: 15px; font-weight: 700;
    background: linear-gradient(180deg, rgb(78, 228, 143), rgb(48, 198, 113));
    color: #fff;
    border: 1px solid rgba(255, 255, 255, 0.45);
  }

  .status-panel {
    height: 58px;
    border-radius: 14px;
    background: linear-gradient(135deg, rgb(7, 12, 25), rgb(10, 20, 38));
    border: 1px solid rgba(0, 229, 255, 0.30);
    margin-bottom: 18px;
  }
  .neon-prog-track {
    position: absolute; left: 16px; right: 16px; top: 14px; height: 10px;
    border-radius: 5px;
    background: rgb(7, 12, 25);
    border: 1px solid rgba(44, 246, 255, 0.63);
    overflow: hidden;
  }
  .neon-prog-fill {
    height: 100%; width: 0%;
    border-radius: 4px;
    background: linear-gradient(90deg, rgb(0, 229, 255), rgb(255, 43, 214));
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.42);
    transition: width 0.18s ease;
  }
  .lbl-status {
    position: absolute; left: 16px; right: 16px; top: 30px;
    font-size: 12.7px; font-weight: 700; color: var(--warn);
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }

  .out-title-row {
    height: 22px; flex-shrink: 0;
    display: flex; align-items: center; justify-content: space-between;
  }
  .out-title {
    font-size: 12.7px; color: var(--cyan);
  }
  .out-stage-wrap {
    position: relative;
    flex: 1; min-height: 140px;
    margin-bottom: 12px;
  }
  .panel-out {
    position: absolute; inset: 0;
    border-radius: 14px;
    padding: 12px 14px;
    background:
      repeating-linear-gradient(0deg, rgba(255, 255, 255, 0.025) 0 1px, transparent 1px 7px),
      linear-gradient(135deg, rgb(5, 9, 20), rgb(10, 18, 34));
    border: 1px solid rgba(0, 229, 255, 0.37);
    display: flex; flex-direction: column; overflow: hidden;
  }

  #cand-bar {
    flex-shrink: 0;
  }
  .cand-banner {
    margin-bottom: 8px; padding: 8px 12px; border-radius: 10px;
    background: rgba(0, 229, 255, 0.09);
    border: 1px solid rgba(0, 229, 255, 0.45);
    display: flex; align-items: center; justify-content: space-between; gap: 10px;
  }
  .cand-code {
    font-family: Consolas, monospace; font-size: 18px; font-weight: 700;
    color: var(--warn); letter-spacing: 1.5px; user-select: text;
  }
  .cand-sub { font-size: 11.5px; color: var(--muted); }
  .cand-btns { display: flex; gap: 8px; flex-shrink: 0; }
  .cand-btn {
    height: 28px; padding: 0 11px; border-radius: 8px; font-size: 12px; font-weight: 700;
    cursor: pointer; border: 1px solid rgba(0, 229, 255, 0.55);
    background: rgb(14, 34, 52); color: var(--text);
  }
  .cand-btn.gold {
    background: rgba(95, 74, 16, 0.55); border-color: var(--warn); color: var(--warn);
  }
  .cand-btn:hover { filter: brightness(1.18); }

  #txt-output {
    flex: 1; overflow: auto;
    font-family: Consolas, "Microsoft YaHei UI", monospace;
    font-size: 12.7px; line-height: 1.58;
    color: var(--trace-fg);
    white-space: pre;
    user-select: text;
    cursor: pointer;
  }
  .log-cyan { color: var(--cyan); font-weight: 700; }
  .log-pink { color: var(--magenta); font-weight: 700; }
  .log-gold { color: var(--warn); font-weight: 700; }
  .log-green { color: rgb(144, 238, 144); font-weight: 700; }
  .log-muted { color: var(--muted); }
  .log-red { color: rgb(255, 92, 92); font-weight: 700; }

  #pnl-wheel {
    position: absolute; inset: 0;
    border-radius: 14px;
    background: rgb(8, 18, 21);
    border: 1px solid rgba(57, 172, 177, 0.55);
    display: none; flex-direction: column; overflow: hidden;
    z-index: 20;
  }
  #pnl-wheel.visible { display: flex; }
  .wheel-header {
    height: 42px; flex-shrink: 0;
    display: flex; align-items: center; gap: 10px;
    padding: 0 10px 0 8px;
    background: rgb(8, 18, 21);
  }
  .btn-wheel-back {
    width: 110px; height: 28px; border-radius: 9px; font-size: 12px;
    background: linear-gradient(180deg, rgb(30, 36, 53), rgb(6, 12, 26));
  }
  .lbl-wheel-status {
    flex: 1; font-size: 12.5px; color: rgb(170, 225, 222);
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .btn-wheel-reset {
    height: 28px; padding: 0 10px; border-radius: 8px; font-size: 11.5px;
    background: rgba(88, 68, 16, 0.55); border: 1px solid rgb(255, 205, 76);
    color: rgb(255, 205, 76); cursor: pointer; display: none;
  }
  .btn-wheel-reset.show { display: inline-flex; align-items: center; }
  .wheel-stage {
    flex: 1; position: relative; min-height: 120px;
  }
  #wheel-canvas {
    width: 100%; height: 100%; display: block; cursor: pointer;
  }

  .bottom-bar {
    height: 34px; flex-shrink: 0;
    display: flex; align-items: center; justify-content: space-between;
  }
  .bottom-left {
    display: flex; align-items: center; gap: 8px;
  }
  .btn-clear {
    width: 66px; height: 34px;
    background: linear-gradient(180deg, rgb(36, 46, 63), rgb(8, 16, 33));
  }
  .btn-save {
    width: 84px; height: 34px;
    background: linear-gradient(180deg, rgb(36, 46, 63), rgb(8, 16, 33));
  }
  .btn-open-export {
    width: 88px; height: 34px;
    background: linear-gradient(180deg, rgb(255, 222, 82), rgb(243, 192, 52));
    color: rgb(4, 8, 16);
    border: 1px solid rgb(44, 246, 255);
  }
  .btn-choose-export {
    width: 88px; height: 34px;
    background: linear-gradient(180deg, rgb(18, 198, 208), rgb(0, 168, 178));
    color: #fff;
  }
  .btn-menu-wheel {
    width: 92px; height: 34px;
    background: linear-gradient(180deg, rgb(18, 247, 255), rgb(0, 217, 243));
    color: rgb(4, 8, 16);
    border: 1px solid rgb(44, 246, 255);
  }
  .export-hint {
    font-size: 11.5px; color: var(--muted);
    max-width: 380px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }

  .drop-mask {
    position: fixed; inset: 12px; border-radius: 18px;
    background: rgba(4, 10, 24, 0.88);
    border: 2px dashed var(--cyan);
    display: none; align-items: center; justify-content: center;
    font-size: 18px; font-weight: 700; color: var(--cyan); z-index: 999;
    pointer-events: none;
  }
  .drop-mask.show { display: flex; }
</style>
</head>
<body>
<div class="drop-mask" id="drop-mask">松开鼠标载入 .vrca 模型文件</div>
<div class="app-root">

  <div class="round-panel ticks-magenta header-panel">
    <div class="hdr-bar"></div>
    <div class="hdr-title">VRCA // NEON OPS CONSOLE</div>
    <div class="hdr-ver">PASSWORD ANALYSIS / SAFE LOCK REMOVAL</div>
    <div class="hdr-disc">仅供自有/已授权模型使用  |  高置信度识别与安全移除  |  纯本机无损离线引擎</div>
    <div class="hdr-mode">LIVE SYSTEM</div>
    <div class="hdr-lang-bar" id="lang-bar">
      <button class="hdr-lang-btn" data-lang="zh" type="button">中文</button>
      <button class="hdr-lang-btn" data-lang="en" type="button">EN</button>
      <button class="hdr-lang-btn" data-lang="ja" type="button">日本語</button>
      <button class="hdr-lang-btn" data-lang="ko" type="button">한국어</button>
    </div>
    <div class="hdr-badge">开源免卡密</div>
  </div>

  <div class="round-panel ticks-cyan source-panel">
    <div class="src-title">01 / SOURCE TARGET</div>
    <div class="src-hint">.vrca 支持头像密码分析、菜单轮盘预览与一键无损移除密码锁</div>
    <div class="drop-box">
      <input id="txt-vrca" type="text" placeholder="拖入 .vrca 文件到此窗口，或点击右侧「浏览文件」…" spellcheck="false">
    </div>
    <button class="r-btn btn-browse-vrca" id="btn-browse" type="button">浏览文件</button>
  </div>

  <div class="round-panel ticks-magenta action-panel">
    <div class="act-title">02 / PRIMARY OPS</div>
    <div class="act-row">
      <button class="r-btn btn-primary-scan" id="btn-scan" type="button">SCAN  分析密码</button>
      <button class="r-btn btn-primary-unlock" id="btn-unlock" type="button">UNLOCK  移除密码锁</button>
    </div>
  </div>

  <div class="round-panel status-panel">
    <div class="neon-prog-track"><div class="neon-prog-fill" id="prog-fill"></div></div>
    <div class="lbl-status" id="lbl-status">请选择或拖入 .vrca 文件，然后选择对应操作</div>
  </div>

  <div class="out-title-row">
    <span class="out-title">03 / SYSTEM TRACE</span>
    <span id="elapsed-tag" style="font-family:Consolas,monospace;font-size:12px;color:var(--muted);"></span>
  </div>
  <div class="out-stage-wrap">
    <div class="round-panel ticks-cyan panel-out" id="panel-out">
      <div id="cand-bar"></div>
      <div id="txt-output">  欢迎使用 VRChat Avatar 密码分析工具（纯 Rust 反向切片开源版）。
  请选择或拖入 .vrca 模型文件，点击「SCAN 分析密码」或「UNLOCK 移除密码锁」。</div>
    </div>

    <div id="pnl-wheel">
      <div class="wheel-header">
        <button class="r-btn btn-wheel-back" id="btn-wheel-back" type="button">← 返回结果</button>
        <div class="lbl-wheel-status" id="lbl-wheel-status">正在解析菜单…</div>
        <button class="btn-wheel-reset" id="btn-wheel-reset" type="button">重置引导</button>
      </div>
      <div class="wheel-stage">
        <canvas id="wheel-canvas"></canvas>
      </div>
    </div>
  </div>

  <div class="bottom-bar">
    <div class="bottom-left">
      <button class="r-btn btn-clear" id="btn-clear" type="button">清空</button>
      <button class="r-btn btn-save" id="btn-save" type="button">保存日志</button>
      <button class="r-btn btn-open-export" id="btn-open-export" type="button">打开导出</button>
      <button class="r-btn btn-choose-export" id="btn-choose-export" type="button">选择目录</button>
      <button class="r-btn btn-menu-wheel" id="btn-menu" type="button">菜单图谱</button>
    </div>
    <div class="export-hint" id="export-hint"></div>
  </div>
</div>

<script>(() => {
  const state = {
    busy: false,
    exportDir: "",
    lastReport: null,
    menuLoadedForPath: "",
    avatarName: "",
    wheelMenus: {},
    menuIcons: {},
    wheelRootId: null,
    wheelStack: [],
    wheelCurId: null,
    wheelCurLabel: "主菜单",
    wheelHover: -2,
    wheelPressed: -2,
    wheelSelectedCtl: null,
    wheelSiblings: [],
    activeGuide: null,
    guideStepIdx: 0,
    guideWarning: "",
  };

  const $ = id => document.getElementById(id);
  const txtVrca = $("txt-vrca");
  const txtOutput = $("txt-output");
  const candBar = $("cand-bar");
  const progFill = $("prog-fill");
  const lblStatus = $("lbl-status");
  const elapsedTag = $("elapsed-tag");
  const pnlWheel = $("pnl-wheel");
  const lblWheelStatus = $("lbl-wheel-status");
  const btnWheelReset = $("btn-wheel-reset");

  function ipcSend(cmd, payload = {}) {
    if (window.ipc && window.ipc.postMessage) {
      window.ipc.postMessage(JSON.stringify({ cmd, ...payload }));
    }
  }

  function escHtml(s) {
    return String(s ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;");
  }

  function setStatus(text, color = "var(--warn)") {
    lblStatus.textContent = text;
    lblStatus.style.color = color;
  }

  function setBusy(flag, msg, pct, color = "var(--magenta)") {
    state.busy = flag;
    ["btn-browse", "btn-scan", "btn-unlock", "btn-clear", "btn-save",
     "btn-open-export", "btn-choose-export", "btn-menu"].forEach(id => {
      $(id).disabled = flag;
    });
    txtVrca.readOnly = flag;
    if (msg) setStatus(msg, color);
    if (typeof pct === "number") progFill.style.width = pct + "%";
  }

  function appendLog(htmlLine) {
    txtOutput.insertAdjacentHTML("beforeend", "\n" + htmlLine);
    txtOutput.scrollTop = txtOutput.scrollHeight;
  }

  function fileBaseName(p) {
    const clean = (p || "").replace(/^"+|"+$/g, "").trim();
    const idx = Math.max(clean.lastIndexOf("\\"), clean.lastIndexOf("/"));
    return idx >= 0 ? clean.slice(idx + 1) : clean;
  }

  function resetForNewPath(newPath) {
    const norm = (newPath || "").trim();
    if (norm !== state.menuLoadedForPath) {
      state.menuLoadedForPath = "";
      state.wheelMenus = {};
      state.menuIcons = {};
      state.wheelRootId = null;
      state.wheelCurId = null;
      state.wheelStack = [];
      state.activeGuide = null;
      state.wheelSelectedCtl = null;
      state.wheelSiblings = [];
      pnlWheel.classList.remove("visible");
    }
    candBar.innerHTML = "";
    progFill.style.width = "0%";
    elapsedTag.textContent = "";
    if (!norm) {
      setStatus("请选择或拖入 .vrca 文件，然后选择对应操作", "var(--warn)");
    } else {
      setStatus(`已选择: ${fileBaseName(norm)}，可点击「SCAN 分析密码」、「UNLOCK 移除密码锁」或「菜单图谱」`, "var(--cyan)");
    }
  }

  txtVrca.addEventListener("input", () => resetForNewPath(txtVrca.value));

  txtOutput.addEventListener("click", ev => {
    const sel = window.getSelection();
    if (sel && sel.toString().length > 0) return;
    const text = txtOutput.innerText || "";
    const m = text.match(/[A-Za-z]:\\[^\r\n<]+/g);
    if (m && m.length > 0) {
      const lastPath = m[m.length - 1].trim();
      navigator.clipboard?.writeText(lastPath);
      setStatus("✓ 已复制路径到剪贴板: " + lastPath, "rgb(120, 230, 140)");
    }
  });

  $("btn-browse").addEventListener("click", () => ipcSend("browse_vrca"));
  $("btn-choose-export").addEventListener("click", () => ipcSend("choose_export_dir"));
  $("btn-open-export").addEventListener("click", () => {
    ipcSend("open_export_dir", { path: txtVrca.value.trim(), exportDir: state.exportDir });
  });
  $("btn-save").addEventListener("click", () => {
    ipcSend("save_report", { report: state.lastReport, logText: txtOutput.innerText });
  });
  $("btn-clear").addEventListener("click", () => {
    candBar.innerHTML = "";
    txtOutput.innerHTML = "";
    progFill.style.width = "0%";
    elapsedTag.textContent = "";
  });

  $("btn-scan").addEventListener("click", () => {
    const p = txtVrca.value.trim();
    if (!p) {
      setStatus("请先选择或拖入 .vrca 文件", "var(--warn)");
      return;
    }
    pnlWheel.classList.remove("visible");
    candBar.innerHTML = "";
    txtOutput.innerHTML = `<span class="log-cyan">=======================================================</span>\n  文件: ${escHtml(fileBaseName(p))}\n<span class="log-cyan">=======================================================</span>`;
    setBusy(true, "阶段 1/2：正在流式读取模型并识别封锁终点…", 35);
    ipcSend("scan_vrca", { path: p });
  });

  $("btn-unlock").addEventListener("click", () => {
    const p = txtVrca.value.trim();
    if (!p) {
      setStatus("请先选择或拖入 .vrca 文件", "var(--warn)");
      return;
    }
    pnlWheel.classList.remove("visible");
    appendLog(`\n<span class="log-green">=======================================================</span>`);
    appendLog(`  <span class="log-green">正在对全部核心封锁层执行无损去锁写回与独立复解析校验…</span>`);
    setBusy(true, "正在写入等长补丁并执行二次复解析与第 0 帧稳态校验…", 55);
    ipcSend("unlock_vrca", { path: p, exportDir: state.exportDir });
  });

  function openWheelOverlay() {
    const p = txtVrca.value.trim();
    if (!p) {
      setStatus("请先选择或拖入 .vrca 文件，再打开菜单图谱", "var(--warn)");
      return;
    }
    pnlWheel.classList.add("visible");
    if (state.menuLoadedForPath === p && state.wheelRootId && state.wheelMenus[state.wheelRootId]) {
      requestAnimationFrame(() => {
        updateWheelStatusText();
        drawWheel();
      });
      return;
    }
    lblWheelStatus.textContent = "正在规范化提取 VRChat 菜单…";
    setBusy(true, "正在提取 VRCExpressionsMenu 轮盘图谱…", 40);
    ipcSend("load_menu", { path: p });
  }

  $("btn-menu").addEventListener("click", openWheelOverlay);
  $("btn-wheel-back").addEventListener("click", () => {
    pnlWheel.classList.remove("visible");
  });
  btnWheelReset.addEventListener("click", () => {
    if (state.activeGuide) startWheelGuide(state.activeGuide);
  });

  function renderCandidateBanner(cands) {
    if (!cands || !cands.length) {
      candBar.innerHTML = "";
      return;
    }
    const c = cands[0];
    const confLabel = c.confidence === "high" ? "高可信 · 帧级验证通过" : "参考候选 · 含前置条件";
    candBar.innerHTML = `
      <div class="cand-banner">
        <div>
          <div style="font-size:12px;color:var(--cyan);font-weight:700;">[${confLabel}]  菜单路径: ${escHtml(c.menu_route)}</div>
          <div class="cand-code">${escHtml(c.display_code)}</div>
          <div class="cand-sub">${escHtml(c.method)} · 错码拒绝校验 ${c.verified_negative_rejections} 项</div>
        </div>
        <div class="cand-btns">
          <button class="cand-btn" id="btn-copy-pw" type="button">复制密码</button>
          <button class="cand-btn gold" id="btn-guide-pw" type="button">打开轮盘引导 →</button>
        </div>
      </div>`;
    $("btn-copy-pw").addEventListener("click", ev => {
      navigator.clipboard?.writeText(c.display_code);
      ev.currentTarget.textContent = "已复制 ✓";
      setTimeout(() => { if ($("btn-copy-pw")) $("btn-copy-pw").textContent = "复制密码"; }, 1200);
    });
    $("btn-guide-pw").addEventListener("click", () => {
      startWheelGuide(c);
      pnlWheel.classList.add("visible");
      requestAnimationFrame(drawWheel);
    });
  }

  const canvas = $("wheel-canvas");
  const ctx = canvas.getContext("2d");
  const GAP_DEG = 0.8;

  function visibleLabel(raw) {
    if (!raw) return "";
    return String(raw).replace(/<\/?[A-Za-z][^<>]*>/g, "").replace(/\s+/g, " ").trim();
  }

  function baseParam(p) {
    if (!p) return "";
    let s = String(p);
    const slash = s.lastIndexOf("/");
    if (slash >= 0) s = s.slice(slash + 1);
    const dollar = s.indexOf("$");
    if (dollar >= 0) s = s.slice(0, dollar);
    return s;
  }

  function fmtVal(v) {
    if (Math.abs(v - Math.round(v)) < 1e-6) return String(Math.round(v));
    return Number(v).toFixed(3).replace(/\.?0+$/, "");
  }

  function isSubmenuCtl(ctl) {
    if (!ctl) return false;
    return ctl.control_type === 103 || (ctl.submenu_id && ctl.submenu_id !== "0");
  }

  function ctlKindName(ctl) {
    if (!ctl) return "";
    if (isSubmenuCtl(ctl)) return "SubMenu";
    if (ctl.control_type === 101) return "Button";
    if (ctl.control_type === 102) return "Toggle";
    if (ctl.control_type >= 200) return "RadialPuppet";
    return "Button";
  }

  function iconBadgeKind(ctl) {
    if (!ctl) return "";
    if (isSubmenuCtl(ctl)) {
      return (ctl.submenu_id && state.wheelMenus[String(ctl.submenu_id)]) ? "submenu" : "broken";
    }
    if (ctl.control_type === 101) return "button";
    if (ctl.control_type === 102) return "toggle";
    return "";
  }

  function siblingGroup(curMenu, ctl) {
    if (!curMenu || !ctl || isSubmenuCtl(ctl) || !ctl.parameter) return [];
    const bp = baseParam(ctl.parameter);
    if (!bp) return [];
    return (curMenu.controls || []).filter(k => !isSubmenuCtl(k) && baseParam(k.parameter) === bp);
  }

  function startWheelGuide(cand) {
    state.activeGuide = cand || null;
    state.guideStepIdx = 0;
    state.guideWarning = "";
    state.wheelStack = [];
    state.wheelCurId = state.wheelRootId;
    state.wheelCurLabel = "主菜单";
    state.wheelSelectedCtl = null;
    state.wheelSiblings = [];
    btnWheelReset.classList.toggle("show", !!state.activeGuide);
    updateWheelStatusText();
    drawWheel();
  }

  function findForwardStepToMenu(fromMenuId, targetMenuId) {
    if (!fromMenuId || !targetMenuId || String(fromMenuId) === String(targetMenuId)) return null;
    const q = [[String(fromMenuId), null]];
    const seen = new Set([String(fromMenuId)]);
    while (q.length > 0) {
      const [curId, firstHopIdx] = q.shift();
      const m = state.wheelMenus[curId];
      if (!m || !m.controls) continue;
      for (let i = 0; i < m.controls.length; i++) {
        const ctl = m.controls[i];
        if (!isSubmenuCtl(ctl) || !ctl.submenu_id || ctl.submenu_id === "0") continue;
        const subId = String(ctl.submenu_id);
        if (!state.wheelMenus[subId]) continue;
        const hop = firstHopIdx === null ? i : firstHopIdx;
        if (subId === String(targetMenuId)) return hop;
        if (!seen.has(subId)) {
          seen.add(subId);
          q.push([subId, hop]);
        }
      }
    }
    return null;
  }

  function expectedGuideAction() {
    if (!state.activeGuide || !state.wheelCurId) return { kind: "none", index: -1 };
    const steps = state.activeGuide.steps || [];
    if (state.guideStepIdx >= steps.length) return { kind: "done", index: -1 };
    const step = steps[state.guideStepIdx];
    const curId = String(state.wheelCurId);
    const targetId = String(step.menu_path_id);
    if (curId === targetId) {
      return { kind: "press_key", index: step.control_index, label: step.label };
    }
    const forwardIdx = findForwardStepToMenu(curId, targetId);
    if (forwardIdx !== null) {
      const curMenu = state.wheelMenus[curId];
      const ctl = curMenu?.controls?.[forwardIdx];
      const nm = visibleLabel(ctl?.name) || state.wheelMenus[String(ctl?.submenu_id)]?.name || "子菜单";
      return { kind: "enter_menu", index: forwardIdx, label: nm };
    }
    if (state.wheelStack.length > 0) {
      return { kind: "back", index: -1, label: "返回上一页" };
    }
    return { kind: "unresolved", index: -1, label: "未定位到目标菜单" };
  }

  function guideStatusPhrase() {
    if (!state.activeGuide) return "";
    const steps = state.activeGuide.steps || [];
    if (state.guideStepIdx >= steps.length) {
      return `✓ 引导已完成（密码: ${state.activeGuide.display_code}）`;
    }
    if (state.guideWarning) return state.guideWarning;
    const act = expectedGuideAction();
    const pos = `${state.guideStepIdx + 1}/${steps.length}`;
    if (act.kind === "back") return `密码引导 [${pos}]：请点击中心「⟵ 返回」`;
    if (act.kind === "enter_menu") return `密码引导 [${pos}]：请先进入「${act.label}」`;
    if (act.kind === "press_key") return `密码引导 [${pos}]：请点击金色高亮项「${act.label}」`;
    return `引导提示：${act.label || ""}`;
  }

  function updateWheelStatusText() {
    const curMenu = state.wheelCurId ? state.wheelMenus[String(state.wheelCurId)] : null;
    if (!curMenu) {
      lblWheelStatus.textContent = "该模型未包含可显示的 VRCExpressionsMenu 轮盘菜单";
      return;
    }
    const crumbs = state.wheelStack.map(f => f.label).concat([state.wheelCurLabel]);
    const n = (curMenu.controls || []).length;
    let txt = `${crumbs.join("  ›  ")}      (${n} 项)`;
    const gp = guideStatusPhrase();
    if (gp) txt += `      ·      ${gp}`;
    lblWheelStatus.textContent = txt;
  }

  function roundRectPath(ctx, x, y, w, h, r) {
    const rr = Math.max(1, Math.min(r, w / 2, h / 2));
    ctx.beginPath();
    ctx.moveTo(x + rr, y);
    ctx.arcTo(x + w, y, x + w, y + h, rr);
    ctx.arcTo(x + w, y + h, x, y + h, rr);
    ctx.arcTo(x, y + h, x, y, rr);
    ctx.arcTo(x, y, x + w, y, rr);
    ctx.closePath();
  }

  function drawFallbackGlyph(ctx, ctl, rx, ry, rw, rh) {
    const kind = ctlKindName(ctl);
    const stroke = Math.max(1.5, rw * 0.05);
    ctx.save();
    ctx.strokeStyle = "rgba(255,255,255,0.93)";
    ctx.fillStyle = "rgba(255,255,255,0.93)";
    ctx.lineWidth = stroke;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    if (kind === "RadialPuppet") {
      ctx.beginPath();
      ctx.arc(rx + rw * 0.5, ry + rh * 0.5, rw * 0.28, 0, Math.PI * 2);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(rx + rw * 0.5, ry + rh * 0.16);
      ctx.lineTo(rx + rw * 0.5, ry + rh * 0.84);
      ctx.moveTo(rx + rw * 0.16, ry + rh * 0.5);
      ctx.lineTo(rx + rw * 0.84, ry + rh * 0.5);
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(rx + rw * 0.5, ry + rh * 0.5, rw * 0.06, 0, Math.PI * 2);
      ctx.fill();
    } else if (kind === "Button") {
      ctx.beginPath();
      ctx.moveTo(rx + rw * 0.34, ry + rh * 0.24);
      ctx.lineTo(rx + rw * 0.76, ry + rh * 0.50);
      ctx.lineTo(rx + rw * 0.34, ry + rh * 0.76);
      ctx.closePath();
      ctx.fill();
    } else if (kind === "Toggle") {
      ctx.beginPath();
      ctx.arc(rx + rw * 0.5, ry + rh * 0.52, rw * 0.27, -Math.PI * 0.28, Math.PI * 1.28, false);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(rx + rw * 0.5, ry + rh * 0.14);
      ctx.lineTo(rx + rw * 0.5, ry + rh * 0.48);
      ctx.stroke();
    } else {

      const px = rx + rw * 0.34;
      ctx.beginPath();
      ctx.arc(px, ry + rh * 0.25, rw * 0.09, 0, Math.PI * 2);
      ctx.fill();
      ctx.beginPath();
      ctx.moveTo(px, ry + rh * 0.38); ctx.lineTo(px, ry + rh * 0.68);
      ctx.moveTo(px - rw * 0.14, ry + rh * 0.46); ctx.lineTo(px + rw * 0.14, ry + rh * 0.46);
      ctx.moveTo(px, ry + rh * 0.68); ctx.lineTo(px - rw * 0.11, ry + rh * 0.84);
      ctx.moveTo(px, ry + rh * 0.68); ctx.lineTo(px + rw * 0.11, ry + rh * 0.84);
      ctx.stroke();
      const lx = rx + rw * 0.60;
      for (let k = 0; k < 3; k++) {
        const ly = ry + rh * (0.46 + 0.14 * k);
        ctx.beginPath();
        ctx.arc(lx, ly, stroke * 0.8, 0, Math.PI * 2);
        ctx.fill();
        ctx.beginPath();
        ctx.moveTo(lx + stroke * 2.4, ly);
        ctx.lineTo(rx + rw * 0.84, ly);
        ctx.stroke();
      }
    }
    ctx.restore();
  }

  function drawTypeBadge(ctx, ctl, rx, ry, rw, rh) {
    const kind = iconBadgeKind(ctl);
    if (!kind) return;
    const sz = Math.max(13, rw * 0.38);
    const bx = rx + rw - sz, by = ry + rh - sz;
    ctx.save();
    roundRectPath(ctx, bx, by, sz, sz, sz * 0.18);
    ctx.fillStyle = "rgba(8, 25, 28, 0.88)";
    ctx.fill();
    const col = kind === "broken" ? "rgb(140,140,140)" : "#fff";
    ctx.strokeStyle = col;
    ctx.fillStyle = col;
    ctx.lineWidth = Math.max(1.4, sz * 0.09);
    if (kind === "submenu") {
      for (let row = 0; row < 3; row++) {
        const y = by + sz * (0.25 + row * 0.25);
        ctx.beginPath();
        ctx.arc(bx + sz * 0.16, y, sz * 0.055, 0, Math.PI * 2);
        ctx.fill();
        ctx.beginPath();
        ctx.moveTo(bx + sz * 0.32, y);
        ctx.lineTo(bx + sz * 0.88, y);
        ctx.stroke();
      }
    } else if (kind === "button") {
      ctx.beginPath();
      ctx.moveTo(bx + sz * 0.30, by + sz * 0.22);
      ctx.lineTo(bx + sz * 0.78, by + sz * 0.50);
      ctx.lineTo(bx + sz * 0.30, by + sz * 0.78);
      ctx.closePath();
      ctx.stroke();
    } else if (kind === "toggle") {
      ctx.beginPath();
      ctx.arc(bx + sz * 0.50, by + sz * 0.53, sz * 0.28, -Math.PI * 0.25, Math.PI * 1.25, false);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(bx + sz * 0.50, by + sz * 0.14);
      ctx.lineTo(bx + sz * 0.50, by + sz * 0.50);
      ctx.stroke();
    } else {
      ctx.beginPath();
      ctx.moveTo(bx + sz * 0.25, by + sz * 0.25); ctx.lineTo(bx + sz * 0.75, by + sz * 0.75);
      ctx.moveTo(bx + sz * 0.25, by + sz * 0.75); ctx.lineTo(bx + sz * 0.75, by + sz * 0.25);
      ctx.stroke();
    }
    ctx.restore();
  }

  function drawIconCard(ctx, ctl, rx, ry, rw, rh) {
    ctx.save();
    roundRectPath(ctx, rx, ry, rw, rh, Math.max(5, rw * 0.18));
    const g = ctx.createLinearGradient(rx, ry, rx, ry + rh);
    g.addColorStop(0, "rgba(26, 61, 65, 0.74)");
    g.addColorStop(1, "rgba(7, 28, 32, 0.84)");
    ctx.fillStyle = g;
    ctx.fill();
    ctx.lineWidth = 1.2;
    ctx.strokeStyle = "rgba(5, 31, 35, 0.65)";
    ctx.stroke();
    const iconKey = ctl && ctl.icon_id && ctl.icon_id !== "0" ? String(ctl.icon_id) : "";
    const iconImg = iconKey ? state.menuIcons[iconKey] : null;
    if (iconImg && iconImg.complete && iconImg.naturalWidth > 0) {
      ctx.save();
      roundRectPath(ctx, rx + 2, ry + 2, rw - 4, rh - 4, Math.max(4, rw * 0.14));
      ctx.clip();
      const pad = Math.max(2, rw * 0.06);
      const boxW = Math.max(4, rw - pad * 2);
      const boxH = Math.max(4, rh - pad * 2);
      const iw = iconImg.naturalWidth;
      const ih = iconImg.naturalHeight;
      const scale = Math.min(boxW / iw, boxH / ih);
      const dw = iw * scale;
      const dh = ih * scale;
      ctx.drawImage(iconImg, rx + (rw - dw) / 2, ry + (rh - dh) / 2, dw, dh);
      ctx.restore();
    } else {
      drawFallbackGlyph(ctx, ctl, rx, ry, rw, rh);
    }
    if (iconBadgeKind(ctl) === "broken") {
      roundRectPath(ctx, rx, ry, rw, rh, Math.max(5, rw * 0.18));
      ctx.fillStyle = "rgba(8, 18, 21, 0.58)";
      ctx.fill();
    }
    ctx.restore();
    drawTypeBadge(ctx, ctl, rx, ry, rw, rh);
  }

  function drawDetailPanel(ctx, w, h) {
    const c = state.wheelSelectedCtl;
    if (!c) return;
    const sibs = state.wheelSiblings || [];
    const rows = sibs.length;
    const shown = Math.min(rows, 10);
    const boxW = 268;
    const boxH = 88 + (rows > 1 ? 20 + shown * 19 + (rows > 10 ? 18 : 0) : 0);
    const x0 = 10, y0 = Math.max(8, h - boxH - 10);

    ctx.save();
    ctx.fillStyle = "rgba(8, 26, 30, 0.94)";
    ctx.fillRect(x0, y0, boxW, boxH);
    ctx.strokeStyle = "rgb(57, 172, 177)";
    ctx.lineWidth = 1.4;
    ctx.strokeRect(x0, y0, boxW, boxH);

    let y = y0 + 18;
    const nm = visibleLabel(c.name) || "(图标项)";
    ctx.fillStyle = "rgb(91, 229, 224)";
    ctx.font = 'bold 12.5px "Microsoft YaHei UI"';
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    ctx.fillText(`${ctlKindName(c)} · ${nm}`.slice(0, 26), x0 + 12, y);
    y += 22;

    ctx.fillStyle = "rgb(150, 200, 200)";
    ctx.font = '11.5px "Microsoft YaHei UI"';
    ctx.fillText("参数", x0 + 12, y);
    ctx.fillStyle = "#fff";
    ctx.font = "bold 11.5px Consolas";
    ctx.fillText((c.parameter || "(无)").slice(0, 26), x0 + 50, y);
    y += 20;

    ctx.fillStyle = "rgb(150, 200, 200)";
    ctx.font = '11.5px "Microsoft YaHei UI"';
    ctx.fillText("设值", x0 + 12, y);
    ctx.fillStyle = "rgb(255, 220, 120)";
    ctx.font = "bold 11.5px Consolas";
    ctx.fillText(fmtVal(c.value ?? 0), x0 + 50, y);
    y += 22;

    if (rows > 1) {
      ctx.fillStyle = "rgb(150, 200, 200)";
      ctx.font = '11.5px "Microsoft YaHei UI"';
      ctx.fillText(`同组选项 (${rows}):`, x0 + 12, y);
      y += 18;
      for (let i = 0; i < shown; i++) {
        const s = sibs[i];
        const isSel = s === c;
        const snm = visibleLabel(s.name) || "(图标项)";
        ctx.fillStyle = isSel ? "rgb(91, 229, 224)" : "rgb(200, 215, 215)";
        ctx.font = "bold 11.5px Consolas, 'Microsoft YaHei UI'";
        ctx.fillText(`${isSel ? "●" : "○"} ${snm} = ${fmtVal(s.value ?? 0)}`.slice(0, 28), x0 + 16, y);
        y += 19;
      }
      if (rows > 10) {
        ctx.fillStyle = "rgb(140, 180, 180)";
        ctx.font = '11px "Microsoft YaHei UI"';
        ctx.fillText(`… 其余 ${rows - 10} 项`, x0 + 16, y);
      }
    }
    ctx.restore();
  }

  function wheelGeometry(w, h, ctlCount) {
    const cx = w / 2, cy = h / 2;
    const rOut = Math.max(64, Math.min(w, h) / 2 - 18);
    const rIn = rOut * 0.41;
    const slots = Math.max(1, ctlCount);
    const segDeg = 360 / slots;
    const startDeg = -90 - 180 / slots;
    return { cx, cy, rOut, rIn, slots, segDeg, startDeg };
  }

  function drawWheel() {
    const rect = canvas.parentElement.getBoundingClientRect();
    if (rect.width < 20 || rect.height < 20) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.floor(rect.width * dpr);
    canvas.height = Math.floor(rect.height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const w = rect.width, h = rect.height;
    ctx.fillStyle = "rgb(5, 17, 21)";
    ctx.fillRect(0, 0, w, h);

    ctx.strokeStyle = "rgba(91, 229, 224, 0.036)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let x = -h; x < w; x += 14) {
      ctx.moveTo(x, 0);
      ctx.lineTo(x + h, h);
    }
    ctx.stroke();

    const curMenu = state.wheelCurId ? state.wheelMenus[String(state.wheelCurId)] : null;
    if (!curMenu) return;

    const controls = curMenu.controls || [];
    const { cx, cy, rOut, rIn, slots, segDeg, startDeg } = wheelGeometry(w, h, controls.length);
    const guideAct = expectedGuideAction();

    ctx.beginPath();
    ctx.arc(cx, cy, rOut, 0, Math.PI * 2);
    ctx.strokeStyle = "rgba(91, 229, 224, 0.08)";
    ctx.lineWidth = 13;
    ctx.stroke();

    for (let i = 0; i < slots; i++) {
      const ctl = i < controls.length ? controls[i] : null;
      const a0Deg = startDeg + i * segDeg + GAP_DEG / 2;
      const sweepDeg = segDeg - GAP_DEG;
      const a0 = (a0Deg * Math.PI) / 180;
      const a1 = ((a0Deg + sweepDeg) * Math.PI) / 180;
      const midRad = ((startDeg + (i + 0.5) * segDeg) * Math.PI) / 180;
      const ux = Math.cos(midRad), uy = Math.sin(midRad);

      const hov = state.wheelHover === i;
      const guided = (guideAct.kind === "press_key" || guideAct.kind === "enter_menu") && guideAct.index === i;
      const pressed = state.wheelPressed === i;
      const pressInset = pressed ? (rOut - rIn) * 0.04 : 0;

      ctx.beginPath();
      ctx.arc(cx, cy, rOut - pressInset, a0, a1, false);
      ctx.arc(cx, cy, rIn + pressInset, a1, a0, true);
      ctx.closePath();

      const grad = ctx.createLinearGradient(
        cx + ux * rIn, cy + uy * rIn,
        cx + ux * rOut, cy + uy * rOut
      );
      if (guided) {
        grad.addColorStop(0, hov ? "rgba(95, 82, 30, 0.85)" : "rgba(73, 64, 26, 0.72)");
        grad.addColorStop(1, hov ? "rgba(155, 122, 32, 0.92)" : "rgba(128, 96, 26, 0.82)");
      } else if (hov) {
        grad.addColorStop(0, "rgb(36, 107, 116)");
        grad.addColorStop(1, "rgb(26, 88, 96)");
      } else {
        grad.addColorStop(0, "rgb(10, 42, 48)");
        grad.addColorStop(1, ctl ? "rgb(19, 77, 83)" : "rgb(13, 48, 52)");
      }
      ctx.fillStyle = grad;
      ctx.fill();

      ctx.lineWidth = guided ? 3 : (hov ? 2 : 1.4);
      ctx.strokeStyle = guided ? "rgb(255, 205, 76)" : (hov ? "rgb(91, 229, 224)" : "rgb(5, 31, 35)");
      ctx.stroke();

      if (!ctl) continue;

      const midR = (rIn + rOut) / 2;
      const ix = cx + ux * midR;
      const iy = cy + uy * midR;
      const iconSz = Math.max(24, Math.min(72, (rOut - rIn) * 0.46));
      const iconX = ix - iconSz / 2;
      const iconY = iy - iconSz * 0.68;
      drawIconCard(ctx, ctl, iconX, iconY, iconSz, iconSz);

      const label = visibleLabel(ctl.name);
      if (label) {
        const fontPx = Math.max(10.5, Math.min(13.5, rOut / 19));
        ctx.font = `bold ${fontPx}px "Microsoft YaHei UI"`;
        ctx.textAlign = "center";
        ctx.textBaseline = "top";
        const disp = label.length > 12 ? label.slice(0, 11) + "…" : label;
        ctx.fillStyle = "rgb(5, 15, 18)";
        ctx.fillText(disp, ix + 1, iconY + iconSz + 4);
        ctx.fillStyle = iconBadgeKind(ctl) === "broken" ? "rgb(150,150,150)" : "#fff";
        ctx.fillText(disp, ix, iconY + iconSz + 3);
      }

      if (guided) {
        const badgeD = Math.max(20, Math.min(28, rOut * 0.095));
        const badgeR = rOut - badgeD / 2 - 5;
        const bx = cx + ux * badgeR, by = cy + uy * badgeR;
        ctx.beginPath();
        ctx.arc(bx, by, badgeD / 2, 0, Math.PI * 2);
        ctx.fillStyle = "rgb(255, 205, 76)";
        ctx.fill();
        ctx.lineWidth = 1.2;
        ctx.strokeStyle = "rgba(255,255,255,0.9)";
        ctx.stroke();
        ctx.fillStyle = "rgb(25, 25, 18)";
        ctx.font = `bold ${Math.max(11, badgeD * 0.52)}px Consolas`;
        ctx.textAlign = "center";
        ctx.textBaseline = "middle";
        ctx.fillText(String(state.guideStepIdx + 1), bx, by + 0.5);
      }
    }

    ctx.beginPath();
    ctx.arc(cx, cy, rOut, 0, Math.PI * 2);
    ctx.strokeStyle = "rgba(91, 229, 224, 0.86)";
    ctx.lineWidth = 2.4;
    ctx.stroke();

    ctx.beginPath();
    ctx.arc(cx, cy, rOut - 5, 0, Math.PI * 2);
    ctx.strokeStyle = "rgba(255, 255, 255, 0.45)";
    ctx.lineWidth = 0.8;
    ctx.stroke();

    const guidedBack = guideAct.kind === "back";
    ctx.beginPath();
    ctx.arc(cx, cy, rIn, 0, Math.PI * 2);
    ctx.fillStyle = guidedBack ? "rgba(73, 64, 26, 0.88)" : "rgb(7, 26, 30)";
    ctx.fill();
    ctx.lineWidth = guidedBack ? 3 : (state.wheelHover === -1 ? 2.4 : 1.6);
    ctx.strokeStyle = guidedBack
      ? "rgb(255, 205, 76)"
      : (state.wheelHover === -1 ? "rgb(91, 229, 224)" : "rgb(57, 172, 177)");
    ctx.stroke();

    ctx.strokeStyle = "rgba(91, 229, 224, 0.21)";
    ctx.lineWidth = 1.5;
    for (let k = 1; k <= 4; k++) {
      ctx.beginPath();
      ctx.arc(cx, cy, rIn * (0.22 + 0.16 * k), 0, Math.PI * 2);
      ctx.stroke();
    }

    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    const hubFontPx = Math.max(12, Math.min(15, rIn / 6.5));
    const subFontPx = Math.max(11, Math.min(12.5, rIn / 8));

    if (state.activeGuide) {
      let topTxt = "点击引导";
      let botTxt = "";
      let topCol = "rgb(255, 205, 76)";
      if (guideAct.kind === "done") {
        topTxt = "✓ 已完成";
        botTxt = state.activeGuide.display_code;
        topCol = "rgb(105, 235, 150)";
      } else if (guideAct.kind === "back") {
        botTxt = "⟵ 返回上一页";
      } else if (guideAct.kind === "enter_menu") {
        botTxt = "进入 " + guideAct.label;
      } else if (guideAct.kind === "press_key") {
        botTxt = "下一步  " + guideAct.label;
      } else {
        topTxt = "引导提示";
        botTxt = guideAct.label || "";
      }
      ctx.fillStyle = topCol;
      ctx.font = `bold ${hubFontPx}px "Microsoft YaHei UI"`;
      ctx.fillText(topTxt, cx, cy - 10);
      ctx.fillStyle = "#fff";
      ctx.font = `${subFontPx}px "Microsoft YaHei UI", Consolas`;
      ctx.fillText(botTxt.slice(0, 14), cx, cy + 12);
    } else if (state.wheelStack.length === 0) {
      ctx.fillStyle = "#fff";
      ctx.font = `bold ${hubFontPx}px "Microsoft YaHei UI"`;
      ctx.fillText((state.avatarName || "主菜单").slice(0, 12), cx, cy - 9);
      ctx.fillStyle = "rgb(150, 210, 210)";
      ctx.font = `${subFontPx}px "Microsoft YaHei UI"`;
      ctx.fillText("主菜单", cx, cy + 12);
    } else {
      ctx.fillStyle = state.wheelHover === -1 ? "rgb(91, 229, 224)" : "#fff";
      ctx.font = `bold ${hubFontPx}px "Microsoft YaHei UI"`;
      ctx.fillText("⟵ 返回", cx, cy - 9);
      ctx.fillStyle = "rgb(150, 210, 210)";
      ctx.font = `${subFontPx}px "Microsoft YaHei UI"`;
      ctx.fillText((state.wheelCurLabel || "子菜单").slice(0, 12), cx, cy + 12);
    }

    if (!state.activeGuide || guideAct.kind === "done") {
      drawDetailPanel(ctx, w, h);
    }
  }

  function hitTestWheel(ev) {
    const curMenu = state.wheelCurId ? state.wheelMenus[String(state.wheelCurId)] : null;
    if (!curMenu) return -2;
    const rect = canvas.getBoundingClientRect();
    const mx = ev.clientX - rect.left;
    const my = ev.clientY - rect.top;
    const controls = curMenu.controls || [];
    const { cx, cy, rOut, rIn, slots, segDeg, startDeg } = wheelGeometry(rect.width, rect.height, controls.length);
    const dist = Math.hypot(mx - cx, my - cy);
    if (dist < rIn) return -1;
    if (dist > rOut || controls.length === 0) return -2;
    const ang = (Math.atan2(my - cy, mx - cx) * 180) / Math.PI;
    const rel = ((ang - startDeg) % 360 + 360) % 360;
    const inside = rel % segDeg;
    if (inside < GAP_DEG / 2 || inside > segDeg - GAP_DEG / 2) return -2;
    const seg = Math.floor(rel / segDeg);
    return (seg >= 0 && seg < controls.length) ? seg : -2;
  }

  canvas.addEventListener("mousemove", ev => {
    const h = hitTestWheel(ev);
    if (h !== state.wheelHover) {
      state.wheelHover = h;
      drawWheel();
    }
  });
  canvas.addEventListener("mouseleave", () => {
    if (state.wheelHover !== -2 || state.wheelPressed !== -2) {
      state.wheelHover = -2;
      state.wheelPressed = -2;
      drawWheel();
    }
  });
  canvas.addEventListener("mousedown", ev => {
    if (ev.button === 0) {
      state.wheelPressed = hitTestWheel(ev);
      drawWheel();
    }
  });
  canvas.addEventListener("mouseup", () => {
    if (state.wheelPressed !== -2) {
      state.wheelPressed = -2;
      drawWheel();
    }
  });
  canvas.addEventListener("click", ev => {
    const curMenu = state.wheelCurId ? state.wheelMenus[String(state.wheelCurId)] : null;
    if (!curMenu) return;
    const h = hitTestWheel(ev);
    const act = expectedGuideAction();

    if (h === -1) {
      if (state.wheelStack.length > 0) {
        const prev = state.wheelStack.pop();
        state.wheelCurId = prev.id;
        state.wheelCurLabel = prev.label;
        state.wheelHover = -2;
        state.wheelSelectedCtl = null;
        state.wheelSiblings = [];
        state.guideWarning = "";
        updateWheelStatusText();
        drawWheel();
      }
      return;
    }

    if (h >= 0 && h < (curMenu.controls || []).length) {
      const ctl = curMenu.controls[h];
      const badge = iconBadgeKind(ctl);
      if (badge === "broken") {
        lblWheelStatus.textContent = "该子菜单引用为空，无法展开";
        return;
      }
      if (badge === "submenu") {
        const nextId = String(ctl.submenu_id);
        const subMenu = state.wheelMenus[nextId];
        if (subMenu) {
          if (state.activeGuide && act.kind === "press_key" && act.index === h) {
            state.guideStepIdx++;
          }
          state.wheelStack.push({ id: state.wheelCurId, label: state.wheelCurLabel });
          state.wheelCurId = nextId;
          state.wheelCurLabel = visibleLabel(ctl.name) || visibleLabel(subMenu.name) || "子菜单";
          state.wheelHover = -2;
          state.wheelSelectedCtl = null;
          state.wheelSiblings = [];
          state.guideWarning = "";
          updateWheelStatusText();
          drawWheel();
        }
        return;
      }

      if (state.activeGuide && act.kind !== "done") {
        if (act.kind === "press_key" && act.index === h) {
          state.guideStepIdx++;
          state.guideWarning = "";
        } else {
          state.guideWarning = `提示：当前步骤请先按金色高亮项操作（仍可自由浏览菜单）`;
        }
      }
      state.wheelSelectedCtl = ctl;
      state.wheelSiblings = siblingGroup(curMenu, ctl);
      updateWheelStatusText();
      drawWheel();
    }
  });

  window.addEventListener("resize", () => {
    if (pnlWheel.classList.contains("visible")) drawWheel();
  });

  window.__fromRust = function(msg) {
    switch (msg.event) {
      case "file_selected": {
        txtVrca.value = msg.path;
        $("drop-mask").classList.remove("show");
        resetForNewPath(msg.path);
        break;
      }
      case "drag_hover": {
        $("drop-mask").classList.toggle("show", !!msg.hover);
        break;
      }
      case "export_dir_selected": {
        state.exportDir = msg.dir;
        $("export-hint").textContent = "导出目录: " + msg.dir;
        setStatus("已设置去锁模型导出目录: " + msg.dir, "var(--cyan)");
        break;
      }
      case "menu_loaded": {
        setBusy(false, "✓ 已载入模型表达式菜单轮盘", 100, "rgb(144, 238, 144)");
        elapsedTag.textContent = `${msg.elapsed_ms} ms`;
        state.menuLoadedForPath = txtVrca.value.trim();
        state.avatarName = msg.avatar_name || "";
        state.wheelMenus = msg.menus || {};
        state.menuIcons = {};
        state.wheelRootId = msg.root_menu_id || null;
        state.wheelStack = [];
        state.wheelCurId = state.wheelRootId;
        state.wheelCurLabel = "主菜单";
        state.wheelSelectedCtl = null;
        state.wheelSiblings = [];
        updateWheelStatusText();
        requestAnimationFrame(drawWheel);
        break;
      }
      case "menu_icons_loaded": {
        const curPath = txtVrca.value.trim().toLowerCase();
        const msgPath = String(msg.path || "").trim().toLowerCase();
        if (msgPath && curPath && msgPath !== curPath) break;
        const icons = msg.icons || {};
        let redrawScheduled = false;
        for (const [id, dataUrl] of Object.entries(icons)) {
          const img = new Image();
          img.onload = () => {
            if (!redrawScheduled && pnlWheel.classList.contains("visible")) {
              redrawScheduled = true;
              requestAnimationFrame(() => {
                redrawScheduled = false;
                drawWheel();
              });
            }
          };
          img.src = dataUrl;
          state.menuIcons[String(id)] = img;
        }
        if (pnlWheel.classList.contains("visible")) {
          requestAnimationFrame(drawWheel);
        }
        break;
      }
      case "menu_error": {
        setBusy(false, "菜单解析失败: " + msg.error, 0, "rgb(255, 92, 92)");
        lblWheelStatus.textContent = "菜单解析失败: " + msg.error;
        break;
      }
      case "scan_done": {
        const hasPw = msg.candidates && msg.candidates.length > 0;
        setBusy(false, msg.summary, 100, hasPw ? "rgb(144, 238, 144)" : "var(--warn)");
        elapsedTag.textContent = `${msg.elapsed_ms} ms`;
        state.lastReport = msg;
        state.menuLoadedForPath = txtVrca.value.trim();
        state.avatarName = msg.avatar_name || "";
        state.wheelMenus = msg.menus || {};
        state.menuIcons = {};
        state.wheelRootId = msg.root_menu_id || null;
        state.wheelStack = [];
        state.wheelCurId = state.wheelRootId;
        state.wheelCurLabel = "主菜单";
        state.wheelSelectedCtl = null;
        state.wheelSiblings = [];

        const firstCand = (msg.candidates && msg.candidates[0]) || null;
        startWheelGuide(firstCand);
        renderCandidateBanner(msg.candidates || []);
        for (const line of (msg.trace_lines || [])) {
          appendLog(line);
        }
        break;
      }
      case "unlock_done": {
        setBusy(false, "✓ 已生成永久去锁模型并通过独立复解析与第 0 帧稳态校验！", 100, "rgb(144, 238, 144)");
        elapsedTag.textContent = `${msg.elapsed_ms} ms`;
        for (const line of (msg.trace_lines || [])) {
          appendLog(line);
        }
        break;
      }
      case "op_error": {
        setBusy(false, "操作未完成: " + msg.error, 0, "rgb(255, 92, 92)");
        appendLog(`<span class="log-red">  [错误] ${escHtml(msg.error)}</span>`);
        break;
      }
      case "toast": {
        setStatus(msg.text, "var(--cyan)");
        break;
      }
    }
  };

  const I18N_DICT = {
    "松开鼠标载入 .vrca 模型文件": { en: "Drop .vrca avatar file here", ja: ".vrca ファイルをドロップして読込", ko: ".vrca 아바타 파일을 여기에 놓으세요" },
    "仅供自有/已授权模型使用  |  高置信度识别与安全移除  |  纯本机无损离线引擎": {
      en: "Authorized avatars only  |  High-confidence solver & safe removal  |  100% offline engine",
      ja: "所有・許諾済みアバター専用  |  高精度解析＆安全ロック解除  |  完全オフライン動作",
      ko: "소유·허가된 아바타 전용  |  고신뢰 분석 및 안전 잠금 해제  |  100% 오프라인 엔진"
    },
    "开源免卡密": { en: "Open Source", ja: "オープンソース", ko: "오픈 소스" },
    ".vrca 支持头像密码分析、菜单轮盘预览与一键无损移除密码锁": {
      en: "Supports .vrca password analysis, radial menu wheel preview, and lossless lock removal",
      ja: ".vrca のパスワード解析・ラジアルメニュー表示・無劣化ロック解除に対応",
      ko: ".vrca 비밀번호 분석, 라디얼 메뉴 휠 미리보기 및 무손실 잠금 해제 지원"
    },
    "拖入 .vrca 文件到此窗口，或点击右侧「浏览文件」…": {
      en: "Drag & drop a .vrca file here, or click Browse...",
      ja: ".vrca ファイルをドラッグ＆ドロップ、または「参照」をクリック...",
      ko: ".vrca 파일을 드래그 앤 드롭하거나 우측 「파일 찾기」를 클릭하세요..."
    },
    "浏览文件": { en: "Browse", ja: "参照", ko: "파일 찾기" },
    "SCAN  分析密码": { en: "SCAN  Analyze", ja: "SCAN  パスワード解析", ko: "SCAN  비밀번호 분석" },
    "UNLOCK  移除密码锁": { en: "UNLOCK  Remove Lock", ja: "UNLOCK  ロック解除", ko: "UNLOCK  잠금 해제" },
    "请选择或拖入 .vrca 文件，然后选择对应操作": {
      en: "Select or drop a .vrca file, then choose an action",
      ja: ".vrca ファイルを選択またはドロップしてください",
      ko: ".vrca 파일을 선택하거나 드래그한 뒤 작업을 선택하세요"
    },
    "← 返回结果": { en: "← Back", ja: "← 結果へ戻る", ko: "← 결과로 돌아가기" },
    "正在解析菜单…": { en: "Parsing menu...", ja: "メニュー解析中...", ko: "메뉴 분석 중..." },
    "重置引导": { en: "Reset Guide", ja: "ガイドリセット", ko: "가이드 초기화" },
    "清空": { en: "Clear", ja: "クリア", ko: "지우기" },
    "保存日志": { en: "Save Log", ja: "ログ保存", ko: "로그 저장" },
    "打开导出": { en: "Open Output", ja: "出力を開く", ko: "출력 폴더 열기" },
    "选择目录": { en: "Output Dir", ja: "出力先選択", ko: "출력 폴더 선택" },
    "菜单图谱": { en: "Menu Wheel", ja: "メニュー図譜", ko: "메뉴 휠" },
    "复制密码": { en: "Copy Code", ja: "コピー", ko: "비밀번호 복사" },
    "轮盘引导": { en: "Wheel Guide", ja: "ホイール案内", ko: "휠 가이드" },
    "✓ 已生成永久去锁模型并通过独立复解析与第 0 帧稳态校验！": {
      en: "✓ Unlocked avatar saved and verified via independent re-parse & frame-0 check!",
      ja: "✓ ロック解除済みファイルを生成し、独立再パースと 0 フレーム検証を通過しました！",
      ko: "✓ 영구 잠금 해제 아바타가 생성되었으며 독립 재파싱 및 0프레임 검증을 통과했습니다!"
    }
  };

  const I18N_PREFIXES = [
    ["欢迎使用 VRChat Avatar 密码分析工具（纯 Rust 反向切片开源版）。", {
      en: "Welcome to VRCA Reverse Unlocker (Pure Rust Open-Source Edition).",
      ja: "VRCA Reverse Unlocker（Pure Rust オープンソース版）へようこそ。",
      ko: "VRCA Reverse Unlocker (Pure Rust 오픈소스 에디션)에 오신 것을 환영합니다."
    }],
    ["请选择或拖入 .vrca 模型文件，点击「SCAN 分析密码」或「UNLOCK 移除密码锁」。", {
      en: "Drop or browse a .vrca file, then click SCAN or UNLOCK.",
      ja: ".vrca ファイルを選択し、「SCAN」または「UNLOCK」をクリックしてください。",
      ko: ".vrca 파일을 선택하거나 드롭한 뒤 SCAN 또는 UNLOCK을 클릭하세요."
    }],
    ["高可信密码", { en: "High-Confidence Code", ja: "高信頼パスワード", ko: "고신뢰 비밀번호" }],
    ["参考候选", { en: "Candidate", ja: "候補", ko: "후보" }],
    ["菜单解析失败:", { en: "Menu parse failed:", ja: "メニュー解析失敗:", ko: "메뉴 분석 실패:" }],
    ["操作未完成:", { en: "Operation failed:", ja: "処理失敗:", ko: "작업 실패:" }],
    ["导出目录:", { en: "Output Dir:", ja: "出力先:", ko: "출력 폴더:" }]
  ];

  function detectLang() {
    try {
      const s = localStorage.getItem("vrca_unlocker_lang");
      if (s && ["zh", "en", "ja", "ko"].includes(s)) return s;
    } catch (e) {}
    const n = (navigator.language || "en").toLowerCase();
    if (n.startsWith("zh")) return "zh";
    if (n.startsWith("ja")) return "ja";
    if (n.startsWith("ko")) return "ko";
    return "en";
  }

  let curLang = detectLang();
  let trBusy = false;

  function trText(raw) {
    if (!raw || curLang === "zh") return raw;
    const trimmed = raw.trim();
    if (!trimmed) return raw;
    const hit = I18N_DICT[trimmed];
    if (hit && hit[curLang]) return raw.replace(trimmed, hit[curLang]);
    let out = raw;
    let changed = false;
    for (const [k, m] of I18N_PREFIXES) {
      if (out.includes(k) && m[curLang]) {
        out = out.split(k).join(m[curLang]);
        changed = true;
      }
    }
    return changed ? out : raw;
  }

  function applyI18n(root) {
    if (!root) return;
    trBusy = true;
    try {
      const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, null);
      let node;
      while ((node = w.nextNode())) {
        const p = node.parentElement;
        if (!p) continue;
        const tag = p.tagName;
        if (tag === "SCRIPT" || tag === "STYLE" || tag === "CODE") continue;
        if (p.closest && p.closest("#lang-bar")) continue;
        if (node._zhText === undefined) node._zhText = node.nodeValue;
        const nextVal = curLang === "zh" ? node._zhText : trText(node._zhText);
        if (node.nodeValue !== nextVal) node.nodeValue = nextVal;
      }
      root.querySelectorAll("input[placeholder]").forEach(el => {
        if (el._zhPh === undefined) el._zhPh = el.getAttribute("placeholder") || "";
        const nextPh = curLang === "zh" ? el._zhPh : trText(el._zhPh);
        if (el.getAttribute("placeholder") !== nextPh) el.setAttribute("placeholder", nextPh);
      });
    } finally {
      trBusy = false;
    }
  }

  function setLang(lang) {
    if (!["zh", "en", "ja", "ko"].includes(lang)) return;
    curLang = lang;
    try { localStorage.setItem("vrca_unlocker_lang", lang); } catch (e) {}
    document.querySelectorAll("#lang-bar .hdr-lang-btn").forEach(b => {
      b.classList.toggle("active", b.dataset.lang === lang);
    });
    document.documentElement.lang = lang === "zh" ? "zh-CN" : lang;
    applyI18n(document.body);
  }

  document.querySelectorAll("#lang-bar .hdr-lang-btn").forEach(b => {
    b.addEventListener("click", () => setLang(b.dataset.lang));
  });

  let i18nQueued = false;
  new MutationObserver(() => {
    if (trBusy || curLang === "zh" || i18nQueued) return;
    i18nQueued = true;
    Promise.resolve().then(() => {
      i18nQueued = false;
      if (!trBusy && curLang !== "zh") applyI18n(document.body);
    });
  }).observe(document.body, { childList: true, subtree: true, characterData: true });

  setLang(curLang);
})();
</script>
</body>
</html>
"##;
