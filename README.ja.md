<p align="center">
  <a href="README.zh-CN.md"><img src="https://img.shields.io/badge/%F0%9F%87%A8%F0%9F%87%B3_%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-E53935?style=for-the-badge" alt="简体中文" /></a>
  <a href="README.md"><img src="https://img.shields.io/badge/%F0%9F%87%BA%F0%9F%87%B8_English-1E88E5?style=for-the-badge" alt="English" /></a>
  <a href="README.ja.md"><img src="https://img.shields.io/badge/%F0%9F%87%AF%F0%9F%87%B5_%E6%97%A5%E6%9C%AC%E8%AA%9E-8E24AA?style=for-the-badge" alt="日本語" /></a>
  <a href="README.ko.md"><img src="https://img.shields.io/badge/%F0%9F%87%B0%F0%9F%87%B7_%ED%95%9C%EA%B5%AD%EC%96%B4-00897B?style=for-the-badge" alt="한국어" /></a>
</p>

<p align="center">
  <a href="https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe">
    <img src="https://img.shields.io/badge/%E2%AC%87%EF%B8%8F_.EXE_%E3%82%92%E7%9B%B4%E6%8E%A5%E3%83%80%E3%82%A6%E3%83%B3%E3%83%AD%E3%83%BC%E3%83%89-Windows_x64_%E5%8D%98%E4%B8%80%E3%83%95%E3%82%A1%E3%82%A4%E3%83%AB-2ea44f?style=for-the-badge" alt="Direct Download EXE" />
  </a>
</p>

> 👆 **上の緑ボタンから `.exe` を直接ダウンロードして起動してください（右上の `Code → Download ZIP` はソースコードです）。**

# VRCA Reverse Unlocker v3.0

完全ローカル・オフラインで動作する VRChat アバター (`.vrca`) 向けパスワード解析＆無劣化ロック解除ツールです。単一実行ファイル（Pure Rust + WebView2）、ライセンスキー・ログイン・通信不要、元ファイルは一切変更しません。**日本語・英語・簡体字中国語・韓国語のリアルタイム言語切替**に対応しています。

## ダウンロード（Windows x64）

単一ファイル直リンク：**[VRCA-ReverseUnlocker.exe（約 2.5 MiB）](https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe)** · [全リリース一覧](https://github.com/pig1797/vrca-local-analyzer/releases)

- 動作環境：Windows 10 / 11 x64（OS 内蔵の Microsoft Edge WebView2 Runtime を使用、Python や外部 DLL 不要）
- 4 言語切替：起動時にシステム言語を自動判別し、右上の切替バーから再起動なしで `中文 / EN / 日本語 / 한국어` を切り替えられます。

## 主な機能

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
