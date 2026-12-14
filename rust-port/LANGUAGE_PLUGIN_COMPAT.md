# 8번 언어·플러그인 실사용 호환 검증

> 0.1.12의 검증 기록이다. 2026-12-15부터 플러그인과 외부 렉서 DLL은 지원하지 않으며,
> 여기 나오는 C++ 시험 파일은 저장소에서 지웠다.

2026-11-28, NoteX **0.1.12**, Windows x64 MSVC 정적 런타임.
이번 요청 범위의 구현과 로컬 검증을 완료했다. GNU 외부 렉서 DLL은 제외한다.
실제 ARM64 실행과 전체 빌드 행렬 검증은 기존 9·10번 범위로 유지한다.

## 보완한 동작

- `NPPM_MSGTOPLUGIN`의 null 통신 구조체를 콜백 호출 전에 거부한다.
  없는 대상은 false, 존재하는 대상은 `messageProc`의 반환값과 별개로 true라는
  원본 의미를 유지한다. 대소문자 없는 DLL 이름과 콜백 안의 호스트 조회도 확인했다.
- 플러그인의 Unicode·이름·초기화·명령 목록·명령 실행·알림·메시지와 외부 렉서의
  개수·이름·팩토리 호출에 C++ 예외 경계를 추가했다. 예외가 Rust FFI를 넘어오지
  않도록 네이티브 어댑터에서 종료하고 오류 상태와 디버그 진단을 반환한다.
- `setInfo` 도중 실패한 모듈도 종료 알림 후 프로세스 수명 동안 유지한다.
  부분 초기화된 콜백이 해제된 DLL을 가리키는 것을 방지한다.
- 외부 렉서의 음수 개수를 잘못된 데이터로 거부한다. 팩토리의 null·예외 실패 시
  문서 바이트·수정 상태·Undo·공유 문서를 보존하고 성공 알림을 보내지 않는다.
  이 경우 일반 텍스트로 폴백하며, 이후 내장 언어를 다시 선택할 수 있다.
- 원본 `PluginInterface.h`의 Win64 구조체 크기를 빌드 시 확인한다.
  `NPPM_DESTROYSCINTILLAHANDLE_DEPRECATED`는 원본과 같이 성공을 반환하면서
  종료까지 창을 유지한다. 테스트는 렉서를 먼저 분리한 뒤 이 동작을 확인한다.

`engine/plugin_callbacks.cxx`는 ABI·예외 연결용이다. 렉서 알고리즘을 C++ 원본으로
되돌리지 않았으며 `scintilla/`, `lexilla/`를 변경하지 않았다.
이 경계는 임의 네이티브 포인터·메모리 손상·SEH 접근 위반을 격리하는 샌드박스가
아니다. 이번 예외 검증은 MSVC C++ DLL을 대상으로 했다.

## 내장 언어와 원본 비교

다음 **14개 조합**을 실제 앱에서 열고 양쪽 편집기에 같은 문서를 연결한 뒤,
편집·Undo를 수행했다. 스타일·접기·줄 상태를 현재 원본 C++ 렉서 DLL과 비교한
**42개 상태, 126개 벡터가 모두 일치**했다.

| 조합 | 확인한 내용 |
| --- | --- |
| C/C++ | 전처리 조건, 비활성 영역, 접기 |
| HTML | JavaScript·CSS·PHP 혼합 |
| HTML embedded | VBScript·Python 스크립트 |
| HTML Django | 템플릿 태그와 스크립트 |
| HTML Mako | 템플릿 구문과 접기 |
| XML scripts off | 스크립트 비활성 및 CDATA |
| XML scripts on | 스크립트 활성 및 CDATA |
| PHP | HTML, heredoc, 보간 |
| Python | 함수, 들여쓰기, f-string |
| JavaScript | 템플릿 문자열·정규식 |
| TypeScript | interface·타입·문자열 |
| JSON | 키워드·수치·이스케이프 |
| SQL | 키워드·주석 |
| CSS/SCSS | CSS를 명시적으로 선택한 SCSS 설정·중첩·의사 클래스 |

설치된 구버전 원본 **8.4.6**에서도 같은 14개 사례를 실행했다. XML의 CDATA
구분자와 JavaScript·JSON의 스타일에는 원본 버전 차이가 있었다. 이를 일치로
기록하지 않았다. 각 사례는 별도로 현재 저장소의 수정하지 않은 C++ 원본과
엄격하게 비교해 통과했다. `.scss` 자동 감지는 두 앱 모두 제공하지 않으므로
이 검사는 명시적 CSS 선택이며 확장자 자동 감지 구현을 주장하지 않는다.

원본 DLL은 `tests/native_html_reference_plugin.cxx`와 `lexilla/lexers/`의
LexHTML·LexCPP·LexPython·LexCSS·LexSQL·LexJSON 및 필요한 원본 lexlib 소스로
만든 테스트 전용 DLL이다. 제품 빌드나 설치 패키지에 포함하지 않는다.
두 렉서에는 동일한 키워드와 실제 앱의 속성값을 제공한다.

## 실제 DLL·API·오류 검증

설치된 플러그인의 사본을 개인 테스트 프로필에서 사용했다. 원본 설치와 사용자
프로필은 변경하지 않았고, 제삼자 DLL에는 서명하지 않았다.

| 실제 플러그인 | 버전 | 실행 검증 |
| --- | --- | --- |
| mimeTools | 2.8 | Base64 인코딩·디코딩·Undo. 이 버전의 패딩 생략도 허용 |
| NppConverter | 4.4 | ASCII → HEX → ASCII |
| NppExport | 0.4.0 Unicode | 실제 HTML 파일 내보내기, 태그와 `&amp;` 확인 |

DLL SHA-256:

- mimeTools: `3E0D1536D575516516BFBC99C03EFE912CBB1432CCE501B3CEB31BBD756A40C7`
- NppConverter: `9F1B78071C9B16C3703331B51DA4F11D4B9F718D594637EC8F73BAFF1A86BF92`
- NppExport: `F5381D3BA9D3B03662288B1E857C5CD99CC4D08D3124ACA29340FCB5887DE27F`

통합 하네스는 **48개 실사용 사례**다: 초기화·메타데이터·외부 팩토리 오류 13개,
API·콜백 예외·원본/포트 알림 비교 4개, 실제 플러그인 3개, 언어 비교 28개.
명령·알림 예외 후에도 정상 플러그인과 편집기가 계속 동작함을 확인했다.
이 결과가 모든 플러그인·모든 버전에 대한 호환 보장을 뜻하지는 않는다.
ComparePlugin은 이번 실제 DLL 검사 대상에 포함하지 않았다.

NUL 포함 삽입·삭제 알림, 추가 알림 플래그, 콜백 중 호스트 조회와 포인터 내용의
수명을 확인했다. `SCN_MODIFIED` 안의 재귀 편집은 원본 Scintilla와 같이 거부된다.
8.4.6은 새 `NPPM_ADDSCNMODIFIEDFLAGS`가 없으므로 원본 비교에서는 동일한
Scintilla 알림 마스크를 직접 설정했고, NoteX에서는 새 API 자체를 확인했다.

기존 원본 헤더 API 쿼리, 파일·저장·복제·닫기·정상 종료 알림 및 실제 MSVC
`ILexer5` DLL 검사도 통과했다. 외부 DLL은 XML 설정 우선순위, 스타일·키워드·접기,
들여쓰기 API의 잘못된 입력, 공유 문서, 언어 선택·재시작과 최종 인스턴스 해제
0개까지 확인했다. 기존 캐시 DLL 대신 현재 테스트 소스로 새로 빌드했다.

## 빌드·검사 재현

x64 MSVC 개발 환경과 정적 CRT 설정에서 실행한다.

```powershell
cargo build --locked --release --manifest-path rust-port/Cargo.toml
cargo test --locked --release --manifest-path rust-port/Cargo.toml --bin NoteX -- --test-threads=1
```

릴리스 빌드와 **230개 단위 검사 통과, 실패 0개, 기존 1개 무시**.
무시된 항목은 이전에 실제 UAC로 확인했던 1 GiB 초과 저장 반복 검사이며 이번
언어·플러그인 검사와 무관하다. 빌드의 기존 경고 43개는 10번 품질 작업에 남긴다.

검증 폴더는 `target/verification/language-plugin-compat-x64`다.
테스트 DLL은 MSVC `cl /EHsc /MT /LD /DUNICODE /D_UNICODE`와 원본
`PluginInterface.h`, `scintilla/include`, 필요한 lexilla 헤더로 빌드한다.
다음 파일이 각각 CompatProbe·Throwing·NativeExternal·NativeReference DLL의 소스다:
`tests/language_plugin_probe.cxx`, `tests/throwing_plugin.cxx`,
`tests/native_external_lexer_plugin.cxx`, `tests/native_html_reference_plugin.cxx`.
일반 DLL의 여섯 진입점은 `tests/native_encoding_plugin.def`, 외부 렉서 진입점은
`tests/native_external_lexer_plugin.def`로 내보낸다. 참조 DLL에는 위 원본 lexers와
DefaultLexer·LexerBase·LexerModule·LexerSimple·LexAccessor·Accessor·PropSetSimple·
WordList·StyleContext·CharacterSet·CharacterCategory·InList를 함께 컴파일한다.

```powershell
python rust-port/tests/language_plugin_acceptance.py --root rust-port/target/verification/language-plugin-compat-x64 --reference-root rust-port/target/verification/document-file-session-x64 --notex rust-port/target/release/NoteX.exe --mode all
python rust-port/tests/native_plugin_query_smoke.py rust-port/target/release/NoteX.exe rust-port/target/verification/language-plugin-compat-x64/Query.dll --workspace rust-port/target/verification/language-plugin-compat-x64
python rust-port/tests/native_plugin_lifecycle_smoke.py rust-port/target/release/NoteX.exe rust-port/target/verification/language-plugin-compat-x64/Lifecycle.dll
python rust-port/tests/native_external_lexer_smoke.py rust-port/target/release/NoteX.exe rust-port/target/verification/language-plugin-compat-x64/NativeExternal.dll
```

개인 프로필·파일·DLL 사본만 사용한다. 시간 초과 시 해당 검사 프로세스만
종료한다. GUI 검사는 순차 실행한다. `all-acceptance.json`에는 실제 실행파일
해시, 각 사례의 로그와 버전 차이를 기록한다.

## 서명·설치 결과

최종 제품은 `rust-port/target/release/NoteX.exe`다. Seizia Azure로 앱·설치 스크립트·
설치 EXE에 SHA-256 서명과 Microsoft 타임스탬프를 붙였고 검증을 통과했다.
서명자는 `CN=Seizia, O=Seizia, L=Cheongju-si, S=North Chungcheong, C=KR`다.
세부 결과와 해시는
아래 릴리스의 `RELEASE.json` 및 검증 폴더의 `acceptance.json`에 기록한다.

- 릴리스: `target/dist/azure/notex-release-db755ed831dc422ca5a3dac96661235a`
- 설치파일: [notex-0.1.12-windows-x64-setup.exe](target/dist/azure/notex-release-db755ed831dc422ca5a3dac96661235a/notex-0.1.12-windows-x64-setup.exe)
- 최종 검사: 서명 후 위 48개 사례와 기존 API·수명·외부 렉서 회귀 재실행.
- 설치 수명: 0.1.11 → 0.1.12 업데이트, 재설치, 설치 앱 CLI 실행, 반복 제거와
  개인 사용자 파일 보존. 상세는 `package-acceptance.json`.
- 최종 앱 SHA-256: `40DDE73F3D7B3704C493DDA16163A440DB1A3A03A6E0437C7497ADF77A2E54FE`
- 설치 EXE SHA-256: `166427B177014F3D10B7C3120D58533CA0FA71465BBDA96A6C3587AEBB4EF8C1`

공개 업로드·배포는 수행하지 않았다. ARM64 릴리스 구성은 유지했고 x86은
빌드·패키징·검증하지 않았다. UNC 실검증 보류와 자동 업데이트 서버 미정은
각각 기존 7번·5번 상태를 유지한다.
