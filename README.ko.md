<p align="center">
  <a href="README.zh-CN.md"><img src="assets/badges/lang-zh.svg" alt="简体中文" height="32" /></a>&nbsp;
  <a href="README.md"><img src="assets/badges/lang-en.svg" alt="English" height="32" /></a>&nbsp;
  <a href="README.ja.md"><img src="assets/badges/lang-ja.svg" alt="日本語" height="32" /></a>&nbsp;
  <a href="README.ko.md"><img src="assets/badges/lang-ko-active.svg" alt="한국어" height="32" /></a>
</p>

<p align="center">
  <a href="https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe"><img src="assets/badges/download-exe-ko.svg" alt="Download .EXE" height="48" /></a>
</p>

> [!TIP]
> 위 버튼을 눌러 .exe 를 바로 다운로드해 실행하세요 (우측 상단 초록색 Code → Download ZIP 은 소스 코드입니다) · [전체 릴리스](https://github.com/pig1797/vrca-local-analyzer/releases)
# VRCA Reverse Unlocker v3.1

100% 로컬 오프라인으로 동작하는 VRChat 아바타(`.vrca`) 비밀번호 분석 및 무손실 잠금 해제 도구입니다. 단일 실행 파일(Pure Rust + WebView2)이며 라이선스 키·로그인·네트워크 통신이 없고 원본 파일을 수정하지 않습니다. **한국어 / 영어 / 중국어 / 일본어 실시간 언어 전환**을 지원합니다.

## 다운로드 (Windows x64)

단일 파일 바로 받기: **[VRCA-ReverseUnlocker.exe (약 2.6 MiB)](https://github.com/pig1797/vrca-local-analyzer/releases/latest/download/VRCA-ReverseUnlocker.exe)** · [전체 릴리스 보기](https://github.com/pig1797/vrca-local-analyzer/releases)

- 실행 환경: Windows 10 / 11 x64 (시스템 내장 Microsoft Edge WebView2 Runtime 사용, Python 및 외부 DLL 불필요)
- 4개 국어 지원: 실행 시 시스템 언어를 자동 감지하며 우측 상단에서 재시작 없이 `中文 / EN / 日本語 / 한국어` 를 즉시 전환할 수 있습니다.

## 주요 기능

- **AjisaiFlow 암호화 보호 오프라인 해제 지원 (v3.1 신규)**: AjisaiFlow 머티리얼/메시 암호화를 자동 감지하고 동적 로드 경량 OpenCL GPU 스캔으로 32-bit 텍스처 키(`TK`)를 오프라인 복구합니다(VRAM 점유 약 4 KB, TDR 방지 배치 처리, 일반 외장 GPU 기준 약 0.3초, GPU 드라이버 미설치 환경에서도 기존 잠금 분석에 영향 없음). 텍스처 재압축이나 셰이더 재컴파일 없이 4계층 동일 길이 무손실 패치(머티리얼 `_AR_TK0..3` 정적 기록, 잠긴 `SkinnedMeshRenderer` 복원 블렌드셰이프 `100.0` 설정, FX 덮어쓰기 레이어 음소거, 렌더러/형태 잠금 해제 상태 고정)를 수행합니다.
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
