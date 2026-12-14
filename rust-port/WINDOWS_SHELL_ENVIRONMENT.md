# 9번 Windows 셸·실환경 검증

> 아래는 당시의 검증 기록이다. 여기 나오는 C++ 시험 파일, 그것을 쓰던 스크립트와 기능
> `native-lexer-reference-tests`는 2026-12-15에 저장소에서 지웠다([CPP_REMOVAL_PLAN.md](CPP_REMOVAL_PLAN.md) 단계 7 결과).

2026-11-28, **NoteX 0.1.13**, Windows x64 MSVC 정적 런타임.
요청한 로컬 창 모드·트레이·항상 위·테마·클립보드 검증은 완료했다.
장비·접근성 세션·OS 재시작 검증은 아래 표처럼 별도로 보류한다.

## 변경한 기능

원본 `config.xml`의 `GUIConfig name="TrayIcon"`을 가져오지 않던 문제를 수정했다.
`no`·`0`은 끄기, `yes`·`1`은 최소화, `2`는 닫기, `3`은 최소화와 닫기를 트레이로
보낸다. 매핑 근거는 원본 `PowerEditor/src/Parameters.cpp`의 `TrayIcon` 처리다.

처음 가져오기와 일부 필드만 있는 기존 JSON 설정 모두에 적용한다. JSON에 이미
`tray_mode`가 있으면 사용자의 선택을 우선한다. XML 원본은 변경하지 않는다.
일곱 값의 단위 검사와 실제 최소화·닫기·부분 JSON·명시적 JSON 우선순위를 확인했다.

변경 파일:

- `src/legacy_settings.rs`: 원본 트레이 설정 파싱과 검사.
- `src/editor_settings.rs`: 최초 로딩과 누락 필드 보충에 연결.
- `Cargo.toml`, `Cargo.lock`: 버전 0.1.13.
- `tests/windows_shell_probe.cxx`, `tests/windows_shell_acceptance.py`: 실제 앱 비교.
- 이 문서, `README.md`, `PARITY.md`, `REMAINING.md`: 증거와 보류 범위.

`scintilla/`, `lexilla/`와 관련 없는 UI 디자인은 변경하지 않았다.

## 확인한 환경

| 항목 | 관찰 결과 |
| --- | --- |
| OS | Windows 11 Pro x64, 10.0.26300 / 빌드 26300 |
| 앱 툴체인 | MSVC x64, 정적 CRT |
| 활성 화면 | 1개, 3840×2160 |
| 작업 영역 | (0, 0)–(3840, 2088) |
| 앱 DPI | 144, 150% |
| 고대비 | 꺼짐 |
| 키보드 레이아웃 | 활성 환경에서 1개. 실제 IME 조합은 검증하지 않음 |
| 프린터 | OneNote, XPS, Microsoft Print to PDF, Fax만 등록됨 |

## 완료한 검사

원본 헤더로 빌드한 개인 검증 DLL을 별도 프로필의 NoteX와 원본 **8.4.6**에서
실행했다. 최종 서명 실행파일에서 **18개 실행 사례, 193개 내부 확인**을 통과했다.
소스 문서 파일은 모든 사례에서 그대로 유지됐다.

| 분야 | 통과한 동작 |
| --- | --- |
| 창 모드 | 전체 화면 진입·복원, Post-It·전체 화면 조합, 집중 모드의 다른 토글 차단과 복원, 정상·최대화 상태 복원 |
| 항상 위 | 켜기·끄기, Post-It 종료 시 이전 항상 위 상태 보존 |
| 작업표시줄 | 최대화된 클라이언트가 작업 영역을 벗어나지 않음. 연결된 화면에서 전체 화면·복원·최대화 반복 |
| 표시 API | 메뉴·툴바·상태 표시줄·탭 숨기기/표시와 상태 조회 |
| 트레이 | 일반 최소화, 최소화 시 숨기기·복원, 닫기 시 숨기기·복원, 문서 보존 |
| 셸 아이콘 | 실제 `Shell_NotifyIconGetRect`로 등록 확인. `TaskbarCreated` 메시지 후 재등록과 복원 |
| 설정 호환 | XML 값, 부분 JSON의 누락 필드 보충, 명시적 JSON이 XML보다 우선함 |
| 테마 | 라이트·다크 시작, 앱 내 라이트·다크·Windows 따르기 전환, 플러그인 테마 알림 |
| 테마 메시지 | `WM_THEMECHANGED`·`WM_SYSCOLORCHANGE`·`WM_SETTINGCHANGE` 후 명시적 테마·문서·버퍼 ID·Undo 보존 |
| 클립보드 | Unicode·이모지, 잘라내기·Undo, 읽기 전용 붙여넣기, 줄·열 선택 붙여넣기와 단일 Undo, 바이너리 NUL |
| 입력창 초점 | NoteX에서 일반 Win32 입력창에 초점이 있을 때 메뉴 복사·붙여넣기가 문서를 바꾸지 않음 |

클립보드의 Unicode·줄·열·NUL 결과는 두 앱에서 바이트 단위로 같았다. 사용자의
기존 클립보드 형식은 메모리에 복제한 뒤 검사 종료 시 복원했고, 두 앱 모두 복원
성공을 확인했다. 원래 클립보드 내용은 로그에 출력하지 않았다. 일반 입력창의
메뉴 초점 라우팅은 구버전 원본과 다르므로 NoteX의 별도 확인으로 기록한다.

원본 8.4.6의 최소화 설정은 `yes/no`로 비교했다. 이 버전은 숫자 `1`과 닫기 모드
`2/3`에 현재 원본과 같은 동작을 제공하지 않아, 해당 값은 현재 저장소의 원본
파싱 코드와 NoteX 실행으로 확인했다. 구버전에서 통과했다고 기록하지 않았다.
원본 앱은 자체 생성한 완전한 기본 설정을 사용하며 사용자 프로필은 사용하지 않는다.

computer-use로 개인 NoteX 창의 라이트·다크 표시와 실제 F11 진입·복원을 추가로
확인했다. 원본 창의 화면 자동화는 도구가 앱 소유자를 같은 식별자로 충돌 처리해
중단했고, 원본 동작 비교는 위 DLL 검사로 수행했다. 사용자가 열어 둔 원본 창은
조작하지 않았다. 검증용 NoteX 창은 변경 없이 닫았다.

## 보류 항목과 필요한 조건

| 보류 항목 | 현재 가능한 범위 / 보류 이유 |
| --- | --- |
| 실제 OS 재부팅·자동 재시작 | 현재 Windows 작업 세션을 중단하므로 미실행. 재부팅 가능한 별도 검증 세션 필요 |
| 실제 Explorer 종료·재시작 | `TaskbarCreated` 메시지와 실제 아이콘 재등록은 통과. Explorer 프로세스 자체 재시작은 미실행 |
| 다중 모니터·서로 다른 DPI·핫플러그 | 활성 화면이 1개뿐임. 150% 단일 화면은 통과했으며 추가 화면과 서로 다른 배율 필요 |
| 고대비 전환·스크린 리더 | 이 PC에서 소프트웨어 검증은 가능하나 OS 전역 접근성 모드와 실제 읽기 세션은 미실행. 별도 접근성 세션으로 확인 필요 |
| 한국어·일본어 IME 조합·후보·재변환 | Unicode 클립보드와 파일은 확인. 현재 레이아웃 조건에서는 실제 조합 입력·후보창을 확인하지 못함 |
| 실물 프린터 | 실물 장치가 등록되지 않음. PDF 출력은 기존 7번 검사 결과를 유지하며 종이 출력으로 간주하지 않음 |
| 최소 지원 Windows | 별도 OS 환경 없음. 현재 Windows 11 결과를 이전 Windows 버전 검증으로 간주하지 않음 |
| ARM64 실제 설치·실행·제거 | x64 PC만 사용함. ARM64 장비 필요. 64비트 릴리스 구성은 유지 |

OS 전역 라이트/다크 전환도 실행하지 않았다. 앱 내 테마 변경과 현재 OS 값을 읽는
Windows 따르기, 테마 알림 메시지 처리를 확인했으며 실제 OS 토글과 구분한다.
위 보류는 구현 실패나 통과로 바꾸지 않고 9번의 실환경 검증 대기로 유지한다.
GNU 외부 렉서는 기존 정책대로 제외했고 x86 빌드·패키징·검증은 하지 않았다.

## 빌드·재현·설치

```powershell
cargo build --locked --release --manifest-path rust-port/Cargo.toml
cargo test --locked --release --manifest-path rust-port/Cargo.toml --bin NoteX -- --test-threads=1
```

릴리스 빌드 및 **231개 단위 검사 통과, 실패 0개, 기존 1개 무시**.
무시 항목은 이전에 실제 UAC로 검사한 대용량 저장 반복 검사다.
기존 빌드 경고 43개는 10번에서 처리한다.

검증 출력은 `target/verification/windows-shell-environment-x64`에 있다.
x64 MSVC 개발 환경에서 테스트 DLL을 만든 뒤 실행한다.

```powershell
$qa = 'rust-port/target/verification/windows-shell-environment-x64'
New-Item -ItemType Directory -Force $qa
cl /nologo /std:c++17 /EHsc /MT /LD /DUNICODE /D_UNICODE /D_WIN32_WINNT=0x0A00 /I PowerEditor/src/MISC/PluginsManager /I scintilla/include rust-port/tests/windows_shell_probe.cxx /Fe:$qa/ShellProbe.dll /Fo:$qa/ /link /DEF:rust-port/tests/native_encoding_plugin.def user32.lib gdi32.lib ole32.lib shell32.lib
python rust-port/tests/windows_shell_acceptance.py --root $qa --reference-root rust-port/target/verification/document-file-session-x64 --notex rust-port/target/release/NoteX.exe --mode all
```

GUI 검사는 순차 실행한다. 기존 클립보드를 손실 없이 복제할 수 없으면 수정 전에
중단한다. `all-acceptance.json`에는 실제 앱 해시와 각 사례의 로그를 기록한다.
`acceptance.json`은 최종 서명·설치 해시와 일치 여부를 포함한 통합 결과다.

최종 앱 `target/release/NoteX.exe`, 설치 스크립트와 설치 EXE는 Seizia Azure
서명과 Microsoft 타임스탬프 검증을 통과했다. 서명 후 18개 사례를 다시 통과했고,
**0.1.12 → 0.1.13 업데이트·재설치·설치 앱 CLI 실행·반복 제거·사용자 파일 보존**도
통과했다. 공개 업로드나 배포는 하지 않았다.

- [NoteX 0.1.13 x64 설치파일](target/dist/azure/notex-release-7ea940df0ce74a66842d67690ee7046b/notex-0.1.13-windows-x64-setup.exe)
- 앱 SHA-256: `08F641AFA52F9BCC51C10C5595E5838E791D85062413C60C863BD4D6BD9B1046`
- 설치 EXE SHA-256: `574788B779E6EC89ABF6153E57C83785D1818B39A0C463FEBA3593AA3936CAE5`
- 서명·파일 목록: 같은 릴리스의 `RELEASE.json`.

다음 활성 묶음은 **5번 자동 업데이트 서버 결정과 10번 빌드·품질·릴리스 검증**이다.
9번 실환경 보류와 기존 7번 UNC 보류는 별도로 유지한다.
