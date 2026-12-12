<p align="center">
  <a href="README.zh-CN.md"><img src="https://img.shields.io/badge/%F0%9F%87%A8%F0%9F%87%B3_%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-E53935?style=for-the-badge" alt="简体中文" /></a>
  <a href="README.md"><img src="https://img.shields.io/badge/%F0%9F%87%BA%F0%9F%87%B8_English-1E88E5?style=for-the-badge" alt="English" /></a>
  <a href="README.ja.md"><img src="https://img.shields.io/badge/%F0%9F%87%AF%F0%9F%87%B5_%E6%97%A5%E6%9C%AC%E8%AA%9E-8E24AA?style=for-the-badge" alt="日本語" /></a>
  <a href="README.ko.md"><img src="https://img.shields.io/badge/%F0%9F%87%B0%F0%9F%87%B7_%ED%95%9C%EA%B5%AD%EC%96%B4-00897B?style=for-the-badge" alt="한국어" /></a>
</p>

<p align="center">
  <a href="https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe">
    <img src="https://img.shields.io/badge/%E2%AC%87%EF%B8%8F_.EXE_%EB%B0%94%EB%A1%9C_%EB%8B%A4%EC%9A%B4%EB%A1%9C%EB%93%9C-Windows_x64_%EB%8B%A8%EC%9D%BC_%ED%8C%8C%EC%9D%BC-2ea44f?style=for-the-badge" alt="Direct Download EXE" />
  </a>
</p>

> 👆 **위 초록색 버튼을 눌러 `.exe` 를 바로 다운로드해 실행하세요 (우측 상단 `Code → Download ZIP` 은 소스 코드입니다).**

# VRCA Reverse Unlocker v3.0

100% 로컬 오프라인으로 동작하는 VRChat 아바타(`.vrca`) 비밀번호 분석 및 무손실 잠금 해제 도구입니다. 단일 실행 파일(Pure Rust + WebView2)이며 라이선스 키·로그인·네트워크 통신이 없고 원본 파일을 수정하지 않습니다. **한국어 / 영어 / 중국어 / 일본어 실시간 언어 전환**을 지원합니다.

## 다운로드 (Windows x64)

단일 파일 바로 받기: **[VRCA-ReverseUnlocker.exe (약 2.5 MiB)](https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe)** · [전체 릴리스 보기](https://github.com/pig1797/vrca-local-analyzer/releases)

- 실행 환경: Windows 10 / 11 x64 (시스템 내장 Microsoft Edge WebView2 Runtime 사용, Python 및 외부 DLL 불필요)
- 4개 국어 지원: 실행 시 시스템 언어를 자동 감지하며 우측 상단에서 재시작 없이 `中文 / EN / 日本語 / 한국어` 를 즉시 전환할 수 있습니다.

## 주요 기능

- **범용 심볼릭 잠금 분석 엔진 (v3)**: 가림 메시, Unity 내장 프리미티브, Locomotion/Tracking 잠금, 지연 자가잠금 트랩, 다층 서브메뉴 미로, Contact 펄스 게이트를 역방향 슬라이싱으로 추적하고 오답 거부 검증을 수행합니다.
- **인터랙티브 라디얼 메뉴 휠**: Unity `Texture2D`(DXT1/DXT5/BC7/ETC/ASTC/Crunch/RGBA32) 아이콘을 순수 Rust로 디코딩하여 단계별 가이드를 제공합니다.
- **무손실 잠금 해제**: 잠금 레이어만 동일 길이 패치로 안전하게 비활성화하고 독립 재파싱 및 0프레임 정상 상태 검증 후 별도 파일로 저장합니다.

## 소스에서 빌드

Windows x64 Rust(`x86_64-pc-windows-msvc`)가 필요합니다:

```powershell
cargo build --release
```

빌드 산출물: `target/release/vrca-reverse-unlocker.exe`

## 라이선스

[GNU AGPL v3.0](LICENSE) (`AGPL-3.0-only`). 본인이 소유하거나 정당한 권한이 있는 아바타 파일에만 사용하세요.
