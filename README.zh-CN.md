<p align="center">
  <a href="README.zh-CN.md"><img src="https://img.shields.io/badge/%F0%9F%87%A8%F0%9F%87%B3_%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-E53935?style=for-the-badge" alt="简体中文" /></a>
  <a href="README.md"><img src="https://img.shields.io/badge/%F0%9F%87%BA%F0%9F%87%B8_English-1E88E5?style=for-the-badge" alt="English" /></a>
  <a href="README.ja.md"><img src="https://img.shields.io/badge/%F0%9F%87%AF%F0%9F%87%B5_%E6%97%A5%E6%9C%AC%E8%AA%9E-8E24AA?style=for-the-badge" alt="日本語" /></a>
  <a href="README.ko.md"><img src="https://img.shields.io/badge/%F0%9F%87%B0%F0%9F%87%B7_%ED%95%9C%EA%B5%AD%EC%96%B4-00897B?style=for-the-badge" alt="한국어" /></a>
</p>

<p align="center">
  <a href="https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe">
    <img src="https://img.shields.io/badge/%E2%AC%87%EF%B8%8F_%E7%82%B9%E6%AD%A4%E7%9B%B4%E6%8E%A5%E4%B8%8B%E8%BD%BD_.EXE-Windows_x64_%E5%8D%95%E6%96%87%E4%BB%B6-2ea44f?style=for-the-badge" alt="点此直接下载 EXE" />
  </a>
</p>

> 👆 **点上方绿色大按钮直接下载 `.exe` 双击即用（不要点右上角绿色 `Code → Download ZIP`，那个是源码！）** · [查看历史版本](https://github.com/pig1797/vrca-local-analyzer/releases)

# VRCA Reverse Unlocker v3.0

纯本地运行的 VRChat Avatar (`.vrca`) 密码分析与无损去锁桌面工具。单文件原生 Rust + WebView2 EXE，无卡密、无登录、不联网、不修改原始文件，**内置中 / 英 / 日 / 韩四语实时自由切换**。

## 下载使用（Windows x64）

直接下载单文件版：**[VRCA-ReverseUnlocker.exe（约 2.5 MiB）](https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe)** · [查看所有版本](https://github.com/pig1797/vrca-local-analyzer/releases)

- 运行环境：Windows 10 / 11 x64（调用系统内置 Microsoft Edge WebView2 Runtime，无需安装 Python 或额外 DLL）
- 多语言支持：启动自动识别系统语言，右上角随时一键切换 `中文 / EN / 日本語 / 한국어`，免重启即时生效。

## 核心能力

- **零名称黑名单通用符号求解引擎（v3）**：从遮挡网格/内置几何体/粘性 Locomotion & Tracking 锁/延时自锁陷阱/多层子菜单迷宫/Contact 脉冲门禁反向因果切片，并执行全键盘/兄弟项错码拦截验证。
- **交互式表情轮盘 + 真实贴图图标**：纯 Rust 解码 Unity `Texture2D`（DXT1/DXT5/BC7/ETC/ASTC/Crunch/RGBA32）图标，支持金色高亮逐步引导点击。
- **原位等长无损去锁**：精准改写封锁状态层并阻断回锁边，保留未改动资源块，经独立二次复解析及第 0 帧稳态校验后另存为 `*_已去锁.vrca`。

### 基本步骤

1. 双击打开 `VRCA-ReverseUnlocker.exe`。
2. 将 `.vrca` 文件拖入窗口，或点击 **浏览文件** 选择。
3. 选择操作：
   - **SCAN 分析密码**：定位封锁状态机并反推解锁序列，支持在交互轮盘中查看真实菜单图标并逐步引导。
   - **菜单图谱**：直接预览模型表达式菜单结构、参数绑定与真实贴图图标。
   - **UNLOCK 移除密码锁**：原位等长修改封锁状态层并阻断回锁边，验证后另存新文件。

## 从源码编译

需要 Rust 工具链（MSVC `x86_64-pc-windows-msvc`）：

```powershell
cargo build --release
```

编译产物位于 `target/release/vrca-reverse-unlocker.exe`。

## 许可证

本项目源码采用 [GNU AGPL v3.0](LICENSE)（`AGPL-3.0-only`）开源发布。请仅对本人拥有或已获合法授权的模型文件使用本工具。
