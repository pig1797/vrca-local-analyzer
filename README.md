<p align="center">
  <a href="README.zh-CN.md"><img src="https://img.shields.io/badge/%F0%9F%87%A8%F0%9F%87%B3_%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-E53935?style=for-the-badge" alt="简体中文" /></a>
  <a href="README.md"><img src="https://img.shields.io/badge/%F0%9F%87%BA%F0%9F%87%B8_English-1E88E5?style=for-the-badge" alt="English" /></a>
  <a href="README.ja.md"><img src="https://img.shields.io/badge/%F0%9F%87%AF%F0%9F%87%B5_%E6%97%A5%E6%9C%AC%E8%AA%9E-8E24AA?style=for-the-badge" alt="日本語" /></a>
  <a href="README.ko.md"><img src="https://img.shields.io/badge/%F0%9F%87%B0%F0%9F%87%B7_%ED%95%9C%EA%B5%AD%EC%96%B4-00897B?style=for-the-badge" alt="한국어" /></a>
</p>

<p align="center">
  <a href="https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe">
    <img src="https://img.shields.io/badge/%E2%AC%87%EF%B8%8F_Download_.EXE_(%E7%82%B9%E6%AD%A4%E7%9B%B4%E6%8E%A5%E4%B8%8B%E8%BD%BD)-Windows_x64_%E5%8D%95%E6%96%87%E4%BB%B6-2ea44f?style=for-the-badge" alt="Direct Download EXE" />
  </a>
</p>

> 🇨🇳 **不会用 GitHub？直接点上方绿色大按钮下载 `.exe` 双击即用（不要点右上角绿色 `Code → Download ZIP` 下载源码！）** · [点此看中文说明](README.zh-CN.md)  
> 🇺🇸 **Click the green button above to download the `.exe` directly (do NOT use `Code → Download ZIP`).**  
> 🇯🇵 **上の緑ボタンから `.exe` を直接ダウンロードしてください（右上の `Code` ではありません）。** · [日本語ガイド](README.ja.md)  
> 🇰🇷 **위 초록색 버튼을 눌러 `.exe` 를 바로 다운로드하세요 (`Code → Download ZIP` 아님).** · [한국어 안내](README.ko.md)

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
