<p align="center">
  <a href="README.zh-CN.md"><img src="assets/badges/lang-zh.svg" alt="简体中文" height="32" /></a>&nbsp;
  <a href="README.md"><img src="assets/badges/lang-en-active.svg" alt="English" height="32" /></a>&nbsp;
  <a href="README.ja.md"><img src="assets/badges/lang-ja.svg" alt="日本語" height="32" /></a>&nbsp;
  <a href="README.ko.md"><img src="assets/badges/lang-ko.svg" alt="한국어" height="32" /></a>
</p>

<p align="center">
  <a href="https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe"><img src="assets/badges/download-exe-en.svg" alt="Download .EXE" height="48" /></a>
</p>

> [!TIP]
> **中文：** 直接点上方蓝色按钮下载 `.exe` 双击即用（**不要点**右上角绿色 `Code → Download ZIP` 下载源码）· [中文说明](README.zh-CN.md)  
> **EN:** Click the blue button above to download `.exe` directly (do **not** click green `Code → Download ZIP`).  
> **日本語：** 上の青いボタンから `.exe` を直接ダウンロードしてください（右上の `Code → Download ZIP` ではありません）· [日本語](README.ja.md)  
> **한국어：** 위 파란색 버튼을 눌러 `.exe` 를 바로 다운로드하세요 (`Code → Download ZIP` 아님) · [한국어](README.ko.md)

# VRCA Reverse Unlocker v3.0

A 100% local, offline, single-file Rust + WebView2 desktop tool for analyzing VRChat Avatar (`.vrca`) password locks, previewing expression menus with real decoded Unity textures, and performing surgical lossless lock removal. No license key, no login, no network traffic, and original files are never modified.

## Download (Windows x64)

Direct single-file download: **[VRCA-ReverseUnlocker.exe (~2.5 MiB)](https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe)** · [All Releases](https://github.com/pig1797/vrca-local-analyzer/releases)

- Requirements: Windows 10 / 11 x64 (uses built-in Microsoft Edge WebView2 Runtime; zero Python or external DLL dependencies)
- **Built-in 4-Language Live UI**: Auto-detects system language and supports instant switching between `中文 / EN / 日本語 / 한국어` in the top-right header without restarting.

## Features

- **Zero-Blacklist Symbolic Lock Solver (v3 Engine)**: Traces backward from lock sinks (occlusion meshes, built-in Unity primitives, sticky Locomotion/Tracking locks, delayed irreversible traps, submenu mazes, contact pulse-width gates) and verifies candidates against sibling wrong-code rejection.
- **Interactive Radial Menu Wheel**: Previews real Unity `Texture2D` menu icons (DXT1/DXT5/BC7/ETC/ASTC/Crunch/RGBA32 decoded in pure Rust) with step-by-step golden highlight guidance.
- **Lossless Surgical Lock Removal**: Performs in-place equal-length patching of lock layers while preserving untouched blocks, verified via independent re-parse and frame-0 steady-state checks, saving to `*_已去锁.vrca`.

### Quick Steps

1. Double-click `VRCA-ReverseUnlocker.exe`.
2. Drag and drop a `.vrca` file into the window, or click **Browse**.
3. Choose an operation:
   - **SCAN**: Locate lock state machines, solve unlock sequences, and step through the interactive radial wheel.
   - **Menu Wheel**: Directly inspect expression menus, parameter bindings, and real texture icons.
   - **UNLOCK**: Surgically disable lock layers and save a verified unlocked copy without touching the original file.

## Build from Source

Requires Windows x64 Rust (`x86_64-pc-windows-msvc`):

```powershell
cargo build --release
```

Output binary: `target/release/vrca-reverse-unlocker.exe` (statically linked `/MT`).

## License

Licensed under [GNU AGPL v3.0](LICENSE) (`AGPL-3.0-only`). Use only on avatar files you own or are legally authorized to inspect.
