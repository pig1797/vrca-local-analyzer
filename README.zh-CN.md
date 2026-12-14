<p align="center">
  <a href="README.zh-CN.md"><img src="assets/badges/lang-zh-active.svg" alt="简体中文" height="32" /></a>&nbsp;
  <a href="README.md"><img src="assets/badges/lang-en.svg" alt="English" height="32" /></a>&nbsp;
  <a href="README.ja.md"><img src="assets/badges/lang-ja.svg" alt="日本語" height="32" /></a>&nbsp;
  <a href="README.ko.md"><img src="assets/badges/lang-ko.svg" alt="한국어" height="32" /></a>
</p>

<p align="center">
  <a href="https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe"><img src="assets/badges/download-exe-zh.svg" alt="Download .EXE" height="48" /></a>
</p>

> [!TIP]
> 直接点上方蓝色渐变按钮下载 .exe 双击即用（**不要点**右上角绿色 Code → Download ZIP，那个是源码）· [查看所有版本](https://github.com/pig1797/vrca-local-analyzer/releases)
# VRCA Reverse Unlocker v3.1

纯本地运行的 VRChat Avatar (`.vrca`) 密码分析与无损去锁桌面工具。单文件原生 Rust + WebView2 EXE，无卡密、无登录、不联网、不修改原始文件，**内置中 / 英 / 日 / 韩四语实时自由切换**。

## 下载使用（Windows x64）

直接下载单文件版：**[VRCA-ReverseUnlocker.exe（约 2.6 MiB）](https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe)** · [查看所有版本](https://github.com/pig1797/vrca-local-analyzer/releases)

- 运行环境：Windows 10 / 11 x64（调用系统内置 Microsoft Edge WebView2 Runtime，无需安装 Python 或额外 DLL）
- 多语言支持：启动自动识别系统语言，右上角随时一键切换 `中文 / EN / 日本語 / 한국어`，免重启即时生效。

## 核心能力

- **AjisaiFlow 加密保护离线解耦适配（v3.1 新增）**：自动识别 AjisaiFlow 材质与网格加密，通过动态加载的轻量 OpenCL GPU 扫描离线恢复 32-bit 贴图密钥 `TK`（显存仅占约 4 KB、小批次防 TDR 黑屏重置、主流独显约 0.3 秒完成，无显卡驱动机器零依赖兼容常规密码锁），并执行四层原位等长无损去锁（静态写入材质 `_AR_TK0..3` + 还原锁定 `SkinnedMeshRenderer` 内置形态键权重至 `100.0` + 静音 FX 贴图覆写层 + 切换渲染/形态解锁层并阻断回锁边），无需重压贴图或重编 Shader。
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
