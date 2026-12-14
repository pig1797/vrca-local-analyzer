<p align="center">
  <a href="README.zh-CN.md"><img src="assets/badges/lang-zh.svg" alt="简体中文" height="32" /></a>&nbsp;
  <a href="README.md"><img src="assets/badges/lang-en.svg" alt="English" height="32" /></a>&nbsp;
  <a href="README.ja.md"><img src="assets/badges/lang-ja-active.svg" alt="日本語" height="32" /></a>&nbsp;
  <a href="README.ko.md"><img src="assets/badges/lang-ko.svg" alt="한국어" height="32" /></a>
</p>

<p align="center">
  <a href="https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe"><img src="assets/badges/download-exe-ja.svg" alt="Download .EXE" height="48" /></a>
</p>

> [!TIP]
> 上のボタンから .exe を直接ダウンロードして起動してください（右上の緑色 Code → Download ZIP はソースコードです）· [全リリース一覧](https://github.com/pig1797/vrca-local-analyzer/releases)
# VRCA Reverse Unlocker v3.1

完全ローカル・オフラインで動作する VRChat アバター (`.vrca`) 向けパスワード解析＆無劣化ロック解除ツールです。単一実行ファイル（Pure Rust + WebView2）、ライセンスキー・ログイン・通信不要、元ファイルは一切変更しません。**日本語・英語・簡体字中国語・韓国語のリアルタイム言語切替**に対応しています。

## ダウンロード（Windows x64）

単一ファイル直リンク：**[VRCA-ReverseUnlocker.exe（約 2.6 MiB）](https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe)** · [全リリース一覧](https://github.com/pig1797/vrca-local-analyzer/releases)

- 動作環境：Windows 10 / 11 x64（OS 内蔵の Microsoft Edge WebView2 Runtime を使用、Python や外部 DLL 不要）
- 4 言語切替：起動時にシステム言語を自動判別し、右上の切替バーから再起動なしで `中文 / EN / 日本語 / 한국어` を切り替えられます。

## 主な機能

- **AjisaiFlow 暗号化保護のオフライン解除対応（v3.1 新機能）**：AjisaiFlow のマテリアル・メッシュ暗号化を自動検出し、動的ロード型の軽量 OpenCL GPU スキャンで 32-bit テクスチャ鍵（`TK`）をオフライン復元（VRAM 使用量約 4 KB、TDR 防止バッチ実行、一般的な dGPU で約 0.3 秒、GPU ドライバ未導入環境でも通常ロック解析に影響なし）。テクスチャ再圧縮やシェーダー再コンパイルなしで 4 層等長パッチ（マテリアル `_AR_TK0..3` 静的書き込み・ロック済み `SkinnedMeshRenderer` 復元シェイプキー `100.0` 設定・FX 上書きレイヤーミュート・表示/形状アンロック層固定）を完了します。
- **汎用シンボリック解析エンジン（v3）**：遮蔽メッシュ・Unity 組み込みプリミティブ・Locomotion/Tracking ロック・遅延トラップ・多層サブメニュー迷路・Contact パルス幅ゲートを逆方向スライシングで解析し、誤入力拒否検証まで実施します。
- **インタラクティブ・ラジアルメニュー**：Unity `Texture2D`（DXT1/DXT5/BC7/ETC/ASTC/Crunch/RGBA32）アイコンを Pure Rust でデコードし、手順をステップごとにガイド表示します。
- **無劣化ロック解除**：ロック層のみを等長パッチし、独立再パースと 0 フレーム定常状態検証を通過したコピーを別名保存します。

## ソースからのビルド

Windows x64 Rust（`x86_64-pc-windows-msvc`）が必要です：

```powershell
cargo build --release
```

出力：`target/release/vrca-reverse-unlocker.exe`

## ライセンス

[GNU AGPL v3.0](LICENSE)（`AGPL-3.0-only`）。ご自身が所有または正当な権限を持つアバターファイルのみに使用してください。
