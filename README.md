# VRCA Reverse Unlocker v2.0

纯本地运行的 VRChat Avatar (.vrca) 密码分析与无损去锁桌面工具。单文件原生 EXE，无卡密、无登录、不联网、不修改原始文件。

## 下载使用（Windows x64）

直接下载单文件版：[VRCA-ReverseUnlocker.exe（约 2.17 MiB）](https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe) · [查看所有版本](https://github.com/pig1797/vrca-local-analyzer/releases)

- 当前版本：2.0.0
- SHA-256：8DC0D280BE981904A86B8BBC17E2F4DD7F2383C5697C333195C78D31775BF355
- 运行环境：Windows 10 / 11 x64（调用系统内置 Microsoft Edge WebView2 Runtime，无需安装 Python 或额外 DLL）

### 基本步骤

1. 双击打开 VRCA-ReverseUnlocker.exe。
2. 将 .vrca 文件拖入窗口，或点击 **浏览文件** 选择。
3. 选择操作：
   - **逆向分析密码**：定位封锁状态机并反推解锁序列，支持在交互轮盘中查看真实菜单图标并逐步引导。
   - **菜单图谱**：直接预览模型表达式菜单结构、参数绑定与真实贴图图标。
   - **移除密码锁**：原位等长修改封锁状态层并阻断回锁边，保留未改动资源块，经独立二次复解析及第 0 帧稳态校验后另存为 *_已去锁.vrca。

## 从源码编译

需要 Rust 工具链（MSVC x86_64-pc-windows-msvc）：

```powershell
cargo build --release
```

编译产物位于 	arget/release/vrca-reverse-unlocker.exe。

## 许可证

本项目源码采用 [GNU AGPL v3.0](LICENSE)（AGPL-3.0-only）开源发布。请仅对本人拥有或已获合法授权的模型文件使用本工具。