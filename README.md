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
> - **中文：** 直接点上方蓝色按钮下载 **.exe** 双击即用（**不要点**右上角绿色 **Code → Download ZIP** 下载源码）· [中文说明](README.zh-CN.md)
> - **EN:** Click the blue button above to download **.exe** directly (do **not** click green **Code → Download ZIP**).
> - **日本語：** 上の青いボタンから **.exe** を直接ダウンロードしてください（右上の **Code → Download ZIP** ではありません）· [日本語](README.ja.md)
> - **한국어：** 위 파란색 버튼을 눌러 **.exe** 를 바로 다운로드하세요 (**Code → Download ZIP** 아님) · [한국어](README.ko.md)

# VRCA Reverse Unlocker v3.1

A 100% local, offline, single-file Rust + WebView2 desktop tool for analyzing VRChat Avatar (`.vrca`) password locks, previewing expression menus with real decoded Unity textures, and performing surgical lossless lock removal. No license key, no login, no network traffic, and original files are never modified.

## Download (Windows x64)

Direct single-file download: **[VRCA-ReverseUnlocker.exe (~2.6 MiB)](https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe)** · [All Releases](https://github.com/pig1797/vrca-local-analyzer/releases)

- Requirements: Windows 10 / 11 x64 (uses built-in Microsoft Edge WebView2 Runtime; zero Python or external DLL dependencies)
- **Built-in 4-Language Live UI**: Auto-detects system language and supports instant switching between `中文 / EN / 日本語 / 한국어` in the top-right header without restarting.

## Features

- **AjisaiFlow Encryption Offline Decoupling (New in v3.1)**: Automatically detects AjisaiFlow material/mesh encryption, recovers the 32-bit texture key (`TK`) offline via lightweight dynamically loaded OpenCL GPU scanning (~4 KB VRAM, batched to prevent TDR, ~0.3s on mid/high-end GPUs, zero static DLL dependency on machines without GPU drivers), and performs 4-layer equal-length surgical unlocking (static material `_AR_TK0..3` write-back, locked `SkinnedMeshRenderer` built-in restore BlendShape set to `100.0`, FX overwrite layer muting, and renderer/shape unlock state pinning) without recompressing textures or recompiling shaders.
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

<details>
<summary>Multilingual Summary (简体中文 / 繁體中文 / 日本語 / 한국어)</summary>

- **简体中文**：VRChat 模型（.vrca）离线密码锁分析、密码查找、交互式表情轮盘预览与无损解锁/移除密码锁工具（纯 Rust 单文件，内置中英日韩切换）。
- **繁體中文**：VRChat 模型（.vrca）離線密碼鎖分析、互動輪盤預覽與無損解鎖/移除密碼鎖工具（純 Rust 單檔案）。
- **日本語**：VRChat アバター（.vrca）向けオフライン パスワード ロック解析・アンロック・無劣化ロック解除・ラジアルメニュー図譜ツール（Pure Rust 単一ファイル、日本語 UI 内蔵）。
- **한국어**：VRChat 아바타(.vrca) 오프라인 비밀번호 잠금 분석, 비밀번호 찾기, 라디얼 메뉴 휠 미리보기 및 무손실 잠금 해제 도구 (Pure Rust 단일 파일, 한국어 UI 내장).

</details>
