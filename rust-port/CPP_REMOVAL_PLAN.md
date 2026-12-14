# 남은 C++ 목록과 제거 계획

상태: **단계 7까지 했다(2026-12-15). 제품도 저장소도 C++ 파일이 없다.** 원본 C++ 글은 저장소 밖(`notex-upstream`)에 있고,
빌드가 유니코드 표·키 표·렉서 목록을 만들 때 데이터로만 읽는다. 1절부터는 지우기 전에 쓴 조사와 계획이라 지금은 없는 파일과
명령(`--features cpp-engine`, `native-lexer-reference-tests`)이 나온다. 단계 8(출하 툴체인)은 사용자가 정할 일로 남아 있다.
이 문서는 완료 기록이 아니다. 진행 상태의 기준은 계속 `REMAINING.md`다.
결정과 진행 기록은 0절에 둔다.

## 0. 결정과 진행 기록

### 결정 (2026-12-12)

- 목표 수준: 제품(`NoteX.exe`)에 C++ 번역 단위가 하나도 없는 Rust 기반.
  플러그인 C ABI와 외부 렉서(`ILexer5`/`IDocument`) 바이너리 호환은 Rust vtable로 지킨다.
- 진행 방식: 계층별로 Rust 구현을 C++ 옆에 세우고 원본 C++과 비교 검증한 뒤 교체한다.
  렉서는 하나씩 교체할 수 있으므로 렉서 단위로 바로 C++ 어댑터를 지운다.
- 원본 비교용 opt-in 테스트(`native-lexer-reference-tests`)는 원본 C++을 오라클로
  계속 컴파일한다. 제품 빌드의 C++만 0으로 만든다.
- 플러그인 예외 처리(5.4절): x64는 Rust로 대체했다(`src/plugin_ffi.rs`). 어셈블리 프레임
  하나에 구조적 예외 처리기를 달고, MSVC(0xE06D7363)·GCC(0x20474343) C++ 예외이면
  `RtlUnwindEx`로 그 프레임까지 되감아 0을 돌려준다. 접근 위반 같은 다른 SEH 예외는
  예전처럼 그대로 올라간다. 차이: 예외 객체를 C++ 런타임이 해제하지 않으므로 객체 하나만큼
  메모리가 남고, 플러그인 런타임의 `std::uncaught_exceptions()` 값이 줄지 않는다
  (콜백 밖으로 예외를 던지는 플러그인 버그에서만 생긴다). ARM64는 실기 검증 전까지
  `plugin_callbacks.cxx`를 계속 컴파일한다.
  **확인 범위: x64의 GNU와 MSVC. MSVC 제품과 MSVC로 빌드한 플러그인·외부 렉서의 예외도 통과했다(2026-12-15).**
- 진행 방식(9절 질문 3): 사용자가 고르지 않았으므로 권장안대로 Rust 엔진을 옆에 만들고
  단계 6에서 한 번에 바꿨다. 단계 6은 사용자가 2026-12-13에 승인했다(이 브랜치에서만,
  푸시·배포 없이). 질문 6(출하 툴체인)은 사용자에게 물은 뒤에 한다.
- COM 바인딩(질문 5): 사용자가 2026-12-13에 Microsoft `windows` 크레이트로 정했다.
  `windows-sys` 0.61.2와 같은 세대로 `windows-link`를 함께 쓰는 0.62.2를 쓴다. COM이 필요한
  곳에서만 쓰고 나머지 Win32 호출은 그대로 `windows-sys`다.
- 렌더링 범위(질문 4): 사용자가 따로 정하지 않아 GDI와 DirectWrite 계열을 모두 유지한다.
- 목표 수준(질문 1): 최소 (가)로 정해졌다. (나)·(다)까지인지는 미정이다.

### 렉서 계층의 이관 방식

- `src/lexlib/`가 Lexilla `lexlib`의 Rust 판이다: `IDocument` 호출(`document.rs`),
  `LexAccessor`/`Accessor`/`PropSetSimple`(`accessor.rs`), `StyleContext`,
  `WordList`, `OptionSet`, `SubStyles`/`WordClassifier`, `LexerModule`/`LexerSimple`(`module.rs`),
  그리고 Scintilla와 플러그인이 받는 `ILexer5` 객체(`lexer.rs`, 28개 항목 vtable,
  `extern "system-unwind"`).
- `src/lexlib/support.rs`는 `crate::lexer_support`와 같은 API를 Rust 런타임 위에 구현한다.
  렉서는 `use` 한 줄을 바꾸면 C++ `engine/lexer_support.cxx` 대신 이것을 쓴다.
- 렉서 하나를 옮기는 순서: C++ 어댑터의 최상위(`LexX`/`FoldX`, 메타데이터, 클래스)를
  Rust로 옮겨 `pub static MODULE: LexerModule`을 만든다 → `src/lexlib/registry.rs`와
  `engine/rust_lexer_modules.txt`에 같은 순서로 등록한다 → C++ 어댑터를 지운다.
  빌드는 목록에 있는 모듈을 C++ 카탈로그에서 빼고, Rust 카탈로그가
  `lexilla/src/Lexilla.cxx` 순서대로 합친다.
- 검증: `native_lexer_reference` 테스트가 `CreateLexer`로 얻은 Rust 렉서를 원본 C++과
  메타데이터·스타일·접기까지 비교한다.

### 진행

| 날짜 | 내용 | 남은 C++ 어댑터 |
| --- | --- | --- |
| 2026-12-12 | 기준선 빌드(GNU, 4분 41초), 기준 EXE를 `target/verification/cpp-removal/baseline/`에 보관 | 117 |
| 2026-12-12 | `src/lexlib` 런타임, Rust 카탈로그 병합, TOML·COBOL 전환 | 115 |
| 2026-12-12 | x64 플러그인 예외 가드를 Rust로 교체. MinGW로 빌드한 `Throwing.dll`의 실제 C++ 예외 10개 사례 통과(`language_plugin_acceptance.py`의 콜백 실패 사례와 같은 절차) | 115 |
| 2026-12-12 | 렉서 4묶음(모듈 133개) 전환. 135개 모듈이 Rust 런타임, C++ 브리지(cpp·html·python·rust)만 남음. 제품 C++ 단위 188 → 66(x64). 출력 폴더를 비운 빌드에서 원본 비교 410개·단위 243개·Clippy 통과(x64 GNU). 어댑터 대조 케이스는 지운 어댑터만큼 제거하고 원본 Lexilla 렉서 비교는 유지. 카탈로그 비교는 Rust 팩토리가 만든 렉서의 이름·식별자·버전·속성·키워드 설명을 원본과 비교 | 0 (브리지 4) |
| 2026-12-12 | C++·HTML·Python·Rust 브리지 전환으로 142개 모듈 모두 Rust 런타임. Lexilla 지원 단위(카탈로그, 속성, 키워드 목록, 문자 분류, LexerBase, LexAccessor)와 렉서 변환 파이프라인 제거. 카탈로그는 Rust만(`AddStaticLexerModule`은 EXE 안 C++ 정적 링크용이라 함께 제거, 플러그인 노출 없음). 지운 어댑터만 대조하던 시험 26개 제거, 카탈로그·WordList·PropSet·문자 분류 시험은 Rust 런타임 대상으로 전환. 그 과정에서 `PropSet::get_int`가 NUL로 시작하는 값을 원본과 다르게 읽던 차이를 고침. 제품 C++ 단위 55(x64). 원본 비교 389개·단위 243개·Clippy(debug·release)·렉서 GUI 스모크(66개 ID, 198 스냅샷) 통과(x64 GNU). **단계 2 완료** | 0 |
| 2026-12-12 | 단계 3 일부: `src/sci/`(6,609줄)에 SplitVector·Partitioning·RunStyles·SparseVector·CellBuffer(줄 벡터, UTF-16/32 줄 인덱스)·UndoHistory·ChangeHistory·PerLine(마커·접기 수준·줄 상태·주석·탭 정지)·Decoration·ContractionState·CharClassify·CaseFolder·DBCS를 Rust로. 제품에는 연결하지 않음(진행 방식 미정). 원본 C++를 대조군으로 한 무작위 차등 시험(CellBuffer 16구성×1500단계, 문서 계층 24시드×최대 2500단계, DBCS 전수)을 포함해 원본 비교 443개·단위 284개 통과(x64 GNU). 원본에서 정의되지 않은 동작(이동하는 슬롯 참조, 유니코드 줄 끝 결합 누락 등)은 Rust 쪽에서 정의된 동작으로 처리. 남은 단계 3: Document 본체(Document.cxx 3,656줄) | 0 |
| 2026-12-12 | **단계 3 완료(제품 미연결)**: `src/sci/document/`에 Scintilla `Document` 전체(편집·알림·Undo 묶음·스타일 지정·접기·마커·주석·지시자·단어/문자 이동·괄호 짝·검색·줄 끝 변환·들여쓰기·DBCS 932/949/936·대용량 모드)와 IDocument/ILoader/IDocumentEditable 테이블, 내장 정규식(RESearch), CharacterType·CharacterCategoryMap. `src/sci` 합계 12,200줄. 원본 Document를 대조군으로 24시드×2500단계(6만 단계, 비교 128,702회) 무작위 차등 시험에서 알림까지 일치, Rust C++ 렉서를 양쪽 IDocument에 돌려 스타일·접기 일치. 원본 비교 456개·단위 294개·Clippy 통과(x64 GNU). 남은 것: 제품 정규식은 이미 Rust(`native_regex_controller`·`boost_regex_engine`)이고 C++는 82줄 브리지(`engine/rust_regex_search.cxx`)뿐이다. Rust `Document`에는 아직 잇지 않아 `Document::set_regex_search` 이음매만 있다. 원본 결함 중 **`ConvertLineEnds`가 읽기 전용 문서에서 끝나지 않는 문제**는 엔진 전환 때 막아야 함 | 0 |
| 2026-12-12 | 단계 4b(제품 미연결): `src/sci/`에 Selection(직렬화 포함)·KeyMap·CaseConvert·EditModel. 원본을 대조군으로 Selection 96,000단계, KeyMap 32,000단계, EditModel 48,000단계와 모든 코드 포인트의 대소문자 변환이 일치. 원본에서 정의되지 않은 직렬화 선택 917건은 원본과 비교하지 못하고 Rust가 정한 결과만 확인. 원본 비교 474개·단위 305개·Clippy(debug·release) 통과(x64 GNU). 엔진 전환 때 고칠 원본 결함: **`CaseConvertString`이 결과가 정확히 3배로 늘 때(예: U+0390 대문자) 빈 문자열을 돌려줌**(제품의 `SCI_UPPERCASE`도 같은 코드라 그런 글자만 선택하면 지워질 수 있음. NoteX 메뉴의 대문자 변환은 다른 경로), 잘못된 문자열을 준 `SCI_SETSELECTIONSERIALIZED`의 범위 밖 접근 | 0 |
| 2026-12-12 | 단계 4a(제품 미연결): `src/sci/`에 그리기 표면 트레이트(Surface·Font·IScreenLine)·Geometry·Style·Indicator·LineMarker·XPM·ViewStyle·PositionCache(LineLayout·BreakFinder·캐시)·UniqueString. 원본과 Rust에 글꼴 치수를 고정한 같은 가짜 표면을 주고 그리기 호출과 배치 결과를 비교(약 206,900단계 일치). 4a·4b가 따로 정의한 선택·좌표·표면 모드 타입을 하나로 합친 뒤 다시 검증: 원본 비교 503개·단위 325개·Clippy(debug·release) 통과, 제품 C++ 단위 55(x64 GNU). 비교하지 못한 것: `Refresh` 중 표면 호출 순서(원본이 글꼴을 주소 순으로 돈다), 사용자 지정 마커 그리기, 코드 페이지 1361, MSVC 전용 해시·clamp 분기 | 0 |
| 2026-12-12 | 단계 4c(제품 미연결): 제품이 쓰는 Rust 정규식 엔진을 C++ 브리지 없이 Rust `Document`에 연결(`src/sci/document/regex.rs`). 제품 브리지와 140,000단계 일치(두 쪽이 같은 매처를 쓰므로 연결만 확인), 원본 Boost와 150,000단계 일치(**알려진 차이를 만드는 패턴은 제외**). 4a·4b와 합친 트리: 원본 비교 511개·단위 331개·Clippy(debug·release) 통과, 제품 C++ 단위 55(x64 GNU). GUI 정규식 스모크와 MSVC는 실행하지 않음. 비교에서 찾은 **현재 제품 결함(미수정)**: UTF-8 문서의 깨진 바이트 위에서 `.*z`처럼 되돌아오는 패턴이 `boost_regex_engine/vm.rs`의 `unwrap`에서 프로세스를 중단시킴(브리지로 재현, 앱 화면에서는 미확인), 캡처가 없을 때 `$^N`이 찾은 전체를 삽입, 너무 복잡한 패턴의 반환값이 -2가 아닌 -3. 나머지 Boost와의 차이 목록은 `tests/sci_regex_oracle_reference.rs`에 있다 | 0 |
| 2026-12-12 | 단계 4d·4e(제품 미연결): `src/sci/`에 EditView·MarginView(배치·위치 계산·본문·여백·인쇄)와 AutoComplete·CallTip 및 창·목록 상자 트레이트. 원본과 4d 514,624단계, 4e 424,388단계가 일치. 합친 트리: 원본 비교 549개·단위 360개·Clippy(debug·release) 통과, 제품 C++ 단위 55(x64 GNU). 비교하지 못한 것: 실제 글꼴과 Win32 표면, 여러 스레드로 배치할 때 측정 호출 순서, 목록 상자의 재진입 호출, MSVC. 원본 결함: 글자별 스타일 주석이 비었거나 줄바꿈으로 끝나면 스타일 1바이트 초과 읽기, 제어 문자 표현을 지운 뒤 2,000바이트 초과 줄에서 충돌(제품 어댑터는 막는 것으로 읽힘), 양방향 모드에서 첫 줄 위 위치 계산의 범위 밖 읽기(셋 다 원본에서 실행 확인, 제품에서는 미확인), `SCI_AUTOCSETSEPARATOR(0)` 뒤 정렬의 범위 밖 읽기(코드로만 확인) | 0 |
| 2026-12-12 | 단계 5a(제품 미연결): `src/sci/win32/`에 PlatWin·ListBox(창, 목록 상자, 메뉴, 커서, DPI, 비트맵, Platform 값). 표면·글꼴·Direct2D 대상은 외부에서 넣는 트레이트로 두었다. 숨긴 데스크톱에서 실제 창으로 원본과 비교해 목록 상자 26,000단계, 창 24,000단계, 그리기 125개 구성의 픽셀, DPI 960개 구성이 일치. 500회 생성·파괴 뒤 GDI·USER 개수 원상 복귀. 합친 트리: 원본 비교 575개·단위 375개·Clippy(debug·release) 통과, 제품 C++ 단위 55(x64 GNU). 미확인: 실제 다중 모니터 이동, 메뉴 항목 선택, 실제 Direct2D, MSVC·ARM64, GUI 스모크. **전환 때 할 일**: 목록 상자 창 클래스 이름 `NoteXListBoxX`를 원래 이름 `ListBoxX`로 되돌린다. 원본 결함: 창이 없는 목록 상자에서 다시 그리기를 켜면 바탕 화면 전체를 다시 그림(실행 확인, Rust에서는 하지 않음) | 0 |
| 2026-12-12 | 단계 4f(제품 미연결): `src/sci/editor/`에 `Editor.h`·`Editor.cxx` 전부(27개 파일 약 10,700줄). 원본의 가상 함수는 `EditorHost` 트레이트, 문서 참조는 `DocumentRef`. 모든 메서드는 `&self`이고, 앱에 닿을 수 있는 호출 동안 빌림을 유지하지 않는다(어기면 미정의 동작이 아니라 패닉). 원본과 2,164개 시나리오 418,120단계, 원본이 처리하는 메시지 721개 전부 일치. 변형 30개 중 29개 검출(나머지 1개는 읽기로 도달 불가 판단; 마지막 수정 뒤 변형 시험은 다시 돌리지 않음). 합친 트리: 원본 비교 593개·단위 388개·Clippy(debug·release) 통과, 제품 C++ 단위 55(x64 GNU). 미확인: MSVC·ARM64, GUI, 제품 사용. 원본이 멈추거나 잘못된 메모리를 읽는 경우(알림 안에서의 일부 편집, 사각형 선택 중 중첩 변경 등)는 비교에서 뺐고, 목록은 `tests/sci_editor_application_reference.rs`에 있다. **의도적 차이**: 끝나지 않던 반복(읽기 전용 문서의 `SCI_CONVERTEOLS`, 문단 이동, `SCI_LINESSPLIT`, DBCS 단어 검색 등)은 끝나고, 범위를 벗어난 번호는 무시하거나 제한한다. **전환 때 할 일**: 새 문서의 기본 정규식은 `BuiltinRegex`이므로 문서를 만들 때마다 제품의 `RustRegexSearch`를 `Document::set_regex_search`로 넣는다 | 0 |
| 2026-12-12 | 단계 4g(제품 미연결): `src/sci/scintilla_base/`에 `ScintillaBase`와 `LexState` 전부(약 1,340줄). 플랫폼이 채울 부분은 `ScintillaBaseHost` 트레이트. 원본과 2,700개 시나리오 약 505,000단계, 이 층의 메시지 84개 전부, 기록용 `ILexer5`와 실제 C++·Python 렉서로 비교해 일치. 변형 48개 중 47개 검출. 이 비교로 4f의 `SCI_SETDOCPOINTER`가 이전 문서를 놓는 시점 오류를 찾아 고쳤다. 합친 트리: 원본 비교 614개·단위 405개·Clippy(debug·release) 통과, 제품 C++ 단위 55(x64 GNU). 미확인: MSVC·ARM64, GUI, 제품 사용. 비교에서 뺀 것: 스타일링 중 렉서 교체, 문서 밖 `SCI_COLOURISE`, 널 문자열 등. **의도적 차이**: 스타일링 중 교체된 렉서는 끝난 뒤 해제, 같은 렉서를 다시 설정하면 무시, `SCI_COLOURISE` 범위를 본문으로 제한. 5a의 목록 상자 누수 검사가 작업 브랜치에서 한 번 USER 개체 1개 증가로 실패했다(500회 중 1개, 원인 미상, 이후 재현되지 않음). 늘어나면 최대 세 번 다시 재도록 바꿔, 아주 드문 누수는 잡지 못한다 | 0 |
| 2026-12-13 | 단계 5b(제품 미연결): `src/sci/win32/scintilla_win/`에 `ScintillaWin`·`ScintillaDLL` 중 COM이 필요 없는 부분 전부(시험 코드 제외 약 4,100줄): 창 프로시저, 키보드·마우스·IME·클립보드·스크롤·타이머·캐럿·GDI 그리기 경로·직접 호출. COM이 필요한 Direct2D 대상·한자 사전·OLE 끌어놓기는 `seam.rs`의 `PlatformServices` 트레이트로 남겼고, 그 안의 판단 논리는 일반 함수로 옮겼다. 원본과 약 264만 조작 비교 일치(클립보드·키보드·IME·타이머·설정·OLE는 양쪽이 함께 쓰는 모의 환경). 변형 44개 중 41개 검출, 3개는 읽기로 동등 판단. 합친 트리: 원본 비교 642개·단위 420개·Clippy(debug·release) 통과, 제품 C++ 단위 55(x64 GNU). 미확인: 실제 IME·OLE·Direct2D, MSVC·ARM64, GUI. 알림 안에서의 창 파괴·렌더링 방식 변경은 Rust 단위 테스트만 있음. 의도적 차이 목록은 `scintilla_win/mod.rs`. 별도로 추가한 사각형 선택 범위 위에 입력할 때 결과가 다르며, 원본이 없어진 범위를 가리키는 것으로 보여 비교에서 뺐다(원인은 추정). **전환 때 할 일**: `PlatformServices` 구현, 창 클래스 이름 `NoteXScintilla`→`Scintilla`, `NoteXCallTip`→`CallTip`, `load_reverse_arrow_cursor`에 Direct2D 그리기 연결, Direct2D 해제 | 0 |
| 2026-12-13 | 단계 5c(제품 미연결): `src/sci/win32/surface_gdi.rs`와 `surface_gdi/`에 `SurfaceGDI`·`FontGDI` 전부(시험 코드 제외 약 890줄). 원본과 그리기 상태 약 47만 개(비트맵 전체와 DC 상태), 인쇄용 메타파일 기록 약 53만 개, 글꼴 210개의 글자 폭, 편집기 창 그리기 5,000회 비교 일치. 변형 49개 모두 검출. 속도는 원본과 비슷하고 5,000바이트 글자열 폭 재기만 약 12% 느림. 합친 트리: 원본 비교 675개(속도 시험 1개 제외)·단위 436개·Clippy(debug·release) 통과, 제품 C++ 단위 55(x64 GNU). 미확인: 실제 인쇄, 4·8비트 비트맵의 반투명 그리기(원본도 매번 같지 않음), MSVC·ARM64, GUI. 의도적 차이 목록은 `surface_gdi.rs`(원본이 인쇄할 때 줄마다 잃는 펜·브러시를 지우는 것 포함). **전환 때 할 일**: `Technology::Default`에서 `SurfaceFactory::allocate`는 `surface_gdi::allocate`를, `Win32Platform`은 `surface_gdi::font::allocate`를 쓴다 | 0 |
| 2026-12-13 | 단계 5e(제품 미연결): `src/sci/win32/hanja.rs`에 한자 사전, `src/sci/win32/ole.rs`에 OLE 끌어놓기(`IDropTarget`·`IDropSource`·`IDataObject`·`IEnumFORMATETC`). `windows` 크레이트 0.62.2를 처음 쓴다. 원본과 OLE 무작위 조작 순서 5,000개, 가짜 사전 20,000회, 이 PC에 설치된 실제 사전(`imkrhjd.hanjadic`)으로 UTF-16 단위 65,536개 전부 비교 일치. 변형 41개 모두 검출. 합친 트리: 원본 비교 694개(속도 시험 1개 제외)·단위 448개·Clippy(debug·release) 통과, 제품 C++ 단위 55(x64 GNU). 미확인: 마우스로 하는 실제 끌어놓기(`DoDragDrop`은 가짜로 비교), `mshjdic.hanjadic`, MSVC·ARM64, GUI. 의도적 차이 목록은 각 파일 머리말. **전환 때 할 일**: `PlatformServices`의 `hanja_dictionary`는 `ImeHanjaDictionary`를, `drag_and_drop`은 `OleDragAndDrop`을 돌려준다 | 0 |
| 2026-12-13 | 단계 5d(제품 미연결): `src/sci/win32/surface_d2d.rs`와 `surface_d2d/`에 `SurfaceD2D`·`FontDirectWrite`·양방향 줄 배치·창별 렌더 대상(HWND·DC·스왑 체인)·역방향 화살표 커서, `surfaces.rs`에 GDI와 Direct2D 선택. 원본과 그리기 스크립트 3,000개, 글자 폭 16,000건, 글꼴 2,010개, 양방향 줄 1,825개, DirectWrite 방식 4가지의 편집기 창 비교 일치. 원본도 글자 가장자리 픽셀 몇 개는 다시 그릴 때 달라져서, 그림이 다르면 새 팩토리로 최대 3번 다시 그려 완전히 같은지 본다. 변형 57개 중 54개 검출(2개는 보이는 차이 없음, 1개는 화면에서만 드러남). 속도: 폭 재기 약 5%·글꼴 만들기 약 8% 느림, 도형 약 9% 빠름. 합친 트리: 원본 비교 720개(속도 시험 2개 제외)·단위 462개·Clippy(debug·release) 통과, 제품 C++ 단위 55(x64 GNU). 미확인: 실제 화면 표시(`Present`·수직 동기·내용 유지), 그래픽 장치 손실 뒤 복구(읽기만 함), MSVC·ARM64, GUI. 의도적 차이 목록은 `surface_d2d.rs`. **전환 때 할 일**: `PlatformServices`는 `surfaces::Win32Surfaces`와 창마다 새 `targets::WindowTargets`를 돌려주고, `Win32Platform`에는 `surfaces::allocate_font`를 준다. 창을 모두 없앤 뒤 `platform_finalise(false)`를 부른다. **이것으로 단계 5가 끝났고 남은 것은 단계 6(사용자 확인 필요)부터다** | 0 |
| 2026-12-13 | **단계 6 전환(x64 GNU에서만 확인, 수락 조건 일부 남음)**: 제품 엔진을 Rust `src/sci`로 바꿨다. 연결은 `src/editing_engine.rs`, C++ 엔진에만 필요한 Rust 모듈 261개는 `src/cpp_engine_modules.rs`. C++ 엔진은 기본으로 꺼진 기능 `cpp-engine`(원본 비교 기능이 함께 켠다)으로만 빌드한다. **제품 C++ 단위 55 → 0(x64)**, ARM64는 `plugin_callbacks.cxx` 1개. EXE 41.69MB → 37.80MB. 정규식 깨진 바이트 결함 수정(3559c2bca)도 들어 있다. 전환 뒤 잰 속도에서 찾은 결함: 큰 문서의 흩어진 편집이 편집 간격 버퍼의 빈 공간 크기에 비례해 느렸다(100MiB에서 한 번에 1.9ms → 10.1ms). `SplitVector::gap_to`를 고쳐 C++와 같은 수준이 됐고, 줄 끝 찾기도 빠르게 해 문서 읽기가 C++보다 빨라졌다. 원본 비교 727개(속도 시험 2개 제외)·단위 469개·Clippy(debug·release) 통과. 자세한 결과는 아래 "단계 6 확인 결과" | 0 |

### 단계 6 확인 결과 (x64 GNU 로컬 2026-12-13, MSVC x64·ARM64 CI 2026-12-14)

같은 트리로 만든 두 EXE(기본, `--features cpp-engine`)를 실제 창으로 비교했다.

- GUI 스모크 통과: 편집기 표시, 찾기, 스트리밍 열기, 인코딩, 플러그인 수명·질의, 끌어다 놓기(셸 메시지),
  도킹, 비교, 작업 공간, 언어 설정, 스타일 설정, 렉서 66개 ID, 정규식 310건·자동 완성 360건(두 엔진 일치).
- 두 엔진에서 똑같이 실패하는 스모크 5개(전환과 무관, 고치지 않음): `native_app_smoke`(창 제목 기대값),
  `native_document_sidebar_smoke`, `native_workbench_smoke`, `native_markdown_preview_smoke`, `native_toolbar_smoke`.
- 화면: 대화 상자 34개와 편집기 9개 상태 × 그리기 방식 4가지. GDI는 픽셀까지 같고, Direct2D는 C++ 엔진을
  두 번 찍었을 때와 같은 정도(최대 28픽셀)만 다르다.
- 실제 플러그인 ComparePlugin 2.0.2(이 PC의 Notepad++에 설치된 공개 빌드): 비교 명령 뒤 두 편집기의 마커 8줄과 주석 수가 같다.
- 인쇄: "지금 인쇄"를 Microsoft Print to PDF로 보내 6쪽의 픽셀과 글자가 같다. 인쇄 대화 상자를 거치는
  경로(범위·선택 인쇄)는 두 엔진 모두 자동 조작이 되지 않아 확인하지 못했다.
- 속도(C++ 엔진 대비, 중앙값): 100MiB 열기 −15%, 글자 검색 −28%, 정규식 −2~−13%, 저장·메모리 같음. 10MiB 안팎 문서의
  편집 작업 29가지(접기, 줄바꿈, 여러 캐럿, 들여쓰기, 실행 취소 등)는 같거나 빠르다. 느린 쪽은 대문자 변환과 그 실행 취소(0.1ms 이하 차이)뿐이다.
- CI(2026-12-13, 커밋 bf7b12b6f): MSVC x64·MSVC ARM64·GNU가 debug·release Clippy를 경고 없이 통과했다. 디버그 단위 테스트는
  `main`에서도 실패하는 4개와, MSVC에서만 기대값이 틀렸던 `cpp_helpers_follow_the_original_conversions`(시험만 고침) 때문에
  실패해, 그 뒤의 원본 비교·릴리스 테스트·패키지·설치 검사는 실행되지 않았다. 이 단위 테스트는 C++ 엔진을 켠 빌드다.
- CI(2026-12-14, 커밋 bb648b750, 실행 49307409564): **MSVC x64·MSVC ARM64·GNU x64가 모든 단계를 통과했다.** Clippy, 원본 비교와 제품
  엔진의 테스트(debug·release), 릴리스 빌드, 패키지 검사이고, x64 두 대상은 서명 정책과 실제 설치·제거(`native_setup_smoke.ps1`)까지다.
  설치 검사는 설치한 앱의 창을 띄우지 않는다(`-SkipLaunch`). ARM64 작업에는 설치 단계가 없다. 서명하지 않은 패키지다.
- MSVC에서 처음 돌린 비교가 찾은 포트의 결함(fd56a39dc에서 수정). 모두 정수에 들어가지 않는 좌표나 뒤집힌 범위에서만 나온다:
  `std::clamp`의 비교 순서와 `std::lround`의 범위 밖 결과(0)가 Microsoft 라이브러리와 달랐고, ARM64의 정수 변환(포화)을 x64 방식으로
  하고 있었다. 비교 시험 쪽 잘못도 둘 있었다(한자 사전의 가상 함수 순서 기대값, 원본이 버퍼 앞을 읽는 빈 대체 문자열).
- 디버그 빌드에서 원본이 허용하는 호출을 포트의 단언이 막던 곳과 뺄셈 넘침 하나를 고쳤다(c4a7a7b00). 릴리스 동작은 같다.
- GNU CI(MSYS2 MINGW64)는 msvcrt.dll을 쓴다. 범위를 넘는 숫자를 `atoi`가 음수로 바꾸므로 렉서 속성값이 런타임에 따라 달랐다.
  포트가 C 런타임 없이 읽게 고쳤다(d28f68836, MSVC 동작은 같음). 비교용 원본도 문자 판별과 숫자 읽기를 런타임과 무관하게 빌드한다
  (`tests/native_lexer_characters.h`). 원본 Modula 렉서는 msvcrt에서 깨진 UTF-8을 만나면 끝나지 않는다.
- 목록 상자의 메모리 시험이 MSVC x64에서 한 번 실패했다(500회에 25,760바이트 감소). 원인은 찾지 못했고, 벗어나면 세 번까지 다시 잰다.
- MSVC 제품(2026-12-15, 이 PC에서 출하 설정 `+crt-static`으로 빌드, 제품 소스는 bb648b750과 같음): MSVC로 빌드한 외부 렉서 DLL의
  우선순위·메타데이터·두 보기·해제·재시작, 플러그인과 렉서의 예외·null·음수 13가지, GUI 스모크 15개, C++ 엔진 빌드(GNU)와의 비교
  (렉서 66개 ID, 우선 렉서·Python, 정규식 310건, 자동 완성 360건)가 통과했다. 위의 스모크 5개는 같은 지점에서 실패한다.
  `callback-name-null`은 첫 실행에서 한 번 실패했고, 그 뒤 두 빌드에서 60번씩 통과했다(문서가 열리기 전에 검사한 시간차로 본다).
- 이 PC에서 MSVC로 빌드하는 법: 주 체크아웃의 `rust-port/target/verification/external-lexer-msvc/env-x64.ps1`을 읽어 들이고
  `cargo +1.99.1-x86_64-pc-windows-msvc`를 쓴다(`stable` MSVC 도구 모음에는 rustc가 없다). 정규식·자동 완성 스모크에는
  `--compiler cl.exe`를 준다. 이 PC의 g++로 만든 DLL은 `libwinpthread-1.dll`을 찾지 못해 멈춘다.
- 미확인: 공식 플러그인(mimeTools·NppConverter·NppExport), ARM64 기기에서의 화면과 조작, MSVC 제품의 속도, 실제 IME, 마우스로 하는 끌어놓기, 실물 프린터, 그래픽 장치 손실, 서명된 설치본, `scripts/deploy.ps1`의 실행.

### 단계 7 결과 (2026-12-15)

지운 것: `engine/`의 C++와 그 생성기, C++ 엔진에만 필요하던 Rust 모듈 261개(`src/cpp_engine_modules.rs`), 원본 비교 테스트와 그 C++,
테스트용 플러그인·렉서 DLL의 C++와 그것을 쓰던 스모크, 기능 `cpp-engine`·`native-lexer-reference-tests`, 빌드 의존성 `cc`,
C++만 부르던 `extern "C"` 함수. Git 이력은 그대로다(마지막으로 비교가 있던 커밋은 b74f12f6e).

대신 남긴 것: **기록한 기대값**(`tests/engine/`, 값은 `tests/engine/expected/*.txt`). 원본과 나란히 돌리던 시나리오를 씨앗까지 그대로
Rust 엔진에만 돌리고, 답 전체의 개수와 해시를 비교한다. 문서·편집 모델·뷰·편집기·자동 완성·정규식과 렉서(묶음 84,480개 시나리오 포함)가
대상이다. 원본과 일치함은 지우기 전에 727개 비교로 확인했다(bb648b750).

알아 둘 점:

- 기대값은 원본이 계산한 값이 아니라, 원본과 같다고 확인된 시나리오에 Rust 엔진이 낸 값이다.
- 문서·편집기 시나리오의 정규식 검색은 예외다. 원본 비교 때는 Scintilla의 기본 정규식(RESearch)을 썼고, 기록은 제품의
  Boost 호환 엔진으로 했다. 기본 정규식을 넣고 돌리면 연산 통계가 원본 비교 때와 90줄 중 88줄 같고(두 줄은 정규식 시나리오의
  개수 1씩 차이), 기록과 다른 값은 정규식 검색에서만 나온다. 제품의 정규식은 `tests/engine/regex.rs`가 따로 본다.
- 지우기 전의 포트는 원본이 컴파일러마다 다르게 동작하던 곳을 `cfg!(target_env)`로 따라 했다: 정규식의 문자 분류와 대소문자,
  측정 캐시의 해시, `std::clamp`·`std::lround`의 범위 밖 결과, ARM64의 정수 변환. 그래서 GNU에서 만든 첫 기록이 MSVC에서 19개
  어긋났다. 이제 모든 빌드가 **출하 구성인 MSVC x64의 동작 하나**로 움직이고, 기대값은 바꾸기 전의 MSVC x64 빌드로 기록했다.
  바꾼 코드를 GNU로 돌려 그 값과 모두 같음을 확인했다. MSVC x64 제품의 동작은 그대로이고, GNU와 ARM64 빌드만 달라졌다.
- 정규식의 문자 분류는 사용자의 Windows 언어를 따르므로, 시험에서는 영어(0x409)로 고정한다.
- 실제 Windows 객체를 원본과 나란히 만들어 보던 비교는 기록으로 바꿀 수 없어 없어졌다: 창과 목록 상자, GDI·Direct2D 픽셀,
  편집기 창 프로시저, OLE, 한자 사전, 인코딩 검출기 68,008개 비교. 각 모듈의 단위 테스트는 남아 있다.
- 플러그인·외부 렉서 DLL을 실제로 불러 보는 검사도 없어졌다. 지금은 플러그인을 지원하지 않는다(`plugins::PLUGINS_SUPPORTED`).
  다시 지원할 때는 시험용 DLL을 Rust(`cdylib`)로 만든다.
- Scintilla·Lexilla 새 버전을 따라가려면 원본을 보고 손으로 옮기고 기대값을 다시 기록해야 한다.

## 1. 결론

- NoteX 빌드는 지금도 **C++ 번역 단위 188개(42,235줄)** 를 컴파일해 `NoteX.exe`에 넣는다.
  헤더까지 합치면 약 6만 줄이다. `NATIVE_ENGINE_MIGRATION.md`의 "완료"는
  "알고리즘과 정책을 Rust로 옮겼다"는 뜻이고, C++ 제거를 뜻하지 않는다
  (같은 문서 7행과 `UPSTREAM.md` 9행이 이를 명시한다).
- 남은 C++의 본질은 **상태를 누가 갖고 있느냐**다. 편집기 객체(`Editor`, `Document`,
  `CellBuffer`, `ScintillaWin`, `SurfaceD2D` …)와 그 안의 컨테이너는 모두 C++ 객체이고,
  Rust 쪽 276개 `scintilla_*.rs`(34,980줄)는 그 객체를 번호 붙은 콜백으로 읽고 쓰는
  "제어 흐름"이다. 그래서 C++만 지우면 Rust 쪽이 다룰 대상이 사라진다.
- 플러그인·외부 렉서 호환 때문에 **반드시 지켜야 하는 것은 ABI이지 C++가 아니다.**
  `ILexer5`, `IDocument`, `ILoader`, Scintilla 직접 함수, `Scintilla` 창 클래스와
  `SCI_*` 메시지는 모두 Rust로 같은 바이너리 모양을 만들 수 있다(4절).
- C++ 없이는 그대로 재현하기 어려운 것은 **하나**다. 플러그인이나 외부 렉서가 던진
  C++ 예외를 호스트가 잡는 동작(`engine/plugin_callbacks.cxx`, 48줄). 결정이 필요하다(9절 질문 2).
- C++를 0으로 만들려면 Scintilla 편집기 객체 모델과 Win32 플랫폼 계층을 Rust로
  다시 가져야 한다. 새로 쓰거나 고쳐야 하는 Rust는 대략 **3만 5천~5만 5천 줄**로 본다.
  이전 10번(엔진 알고리즘 이관, 24개 배치)과 같거나 더 큰 일이다.
- **MSVC 컴파일러 문제는 이 계획으로 빨리 풀리지 않는다.** 제품 빌드에서 C++
  컴파일이 사라지는 시점은 마지막 단계다. 그 뒤에도 `x86_64-pc-windows-msvc` 타깃은
  `link.exe`와 CRT·SDK 라이브러리가 필요하므로 Visual Studio Build Tools 설치는
  여전히 필요하다(7절). 0.1.17 릴리스는 이 계획과 별개로 Build Tools 설치로 푸는 것이 맞다.

## 2. 조사 방법

| 근거 | 내용 |
| --- | --- |
| `rust-port/build.rs`, `rust-port/engine/mod.rs` | `cc::Build`에 넘기는 파일(630~949행), 원본 코어 `.cxx` 제외 목록과 단언(679~716행), Win32 원본 4개를 복사해 고치는 부분(759~802행) |
| `OUT_DIR/notex_product_sources.txt` | 빌드 스크립트가 직접 쓰는 "실제 제품 소스 목록"(`engine/mod.rs` 947행). 2026-12-12 01:03 GNU 릴리스 빌드 산출물을 읽었다 |
| `g++ -std=c++17 -MM` | 위 188개 단위를 빌드와 같은 포함 경로·정의로 전처리해 실제로 포함되는 헤더 252개를 뽑았다(실패 0건) |
| 원본과 생성물의 줄 단위 비교 | 생성된 단위에 원본 C++ 줄이 얼마나 남았는지 셌다(공백·주석·`#include` 제외) |
| `engine/native_*_abi_review.json`, `native_editor_ownership.json` | 이전 작업이 "남겨도 되는 네이티브 경계"로 분류한 함수 목록 |
| 원본 헤더 `ILexer.h`, `ILoader.h`, `Scintilla.h`, `PluginInterface.h` | 플러그인과 외부 렉서가 보는 ABI |

이 조사에서는 Cargo 빌드를 새로 돌리지 않았다. 목록은 주 체크아웃
(HEAD `aad6b322f`)의 빌드 산출물 기준이고, 이 문서를 쓴 HEAD(`077e979e5`)와 `engine/`의
차이는 `localization.rs` 한 줄뿐이라 C++ 목록에는 영향이 없다. MSVC 빌드의 단위 목록은
같다고 문서에 기록돼 있으나(`NATIVE_ENGINE_MIGRATION.md` 17행) 이 PC에서는 다시 확인하지 못했다.

## 3. 인벤토리

### 3.1 `cc`에 넘어가는 번역 단위

`engine::build()`는 하나의 정적 라이브러리 `notex_editor_engines`를 만든다
(`-std=c++17`, `-O3`, MSVC는 `/utf-8 /EHsc`, GNU는 `libstdc++` 정적 링크).

| 그룹 | 단위 | 줄 | 구성 | 대표 파일 |
| --- | ---: | ---: | --- | --- |
| A. 플러그인 콜백 | 1 | 48 | `engine/` 원본 그대로 | `plugin_callbacks.cxx` |
| B. 내장 렉서 | 127 | 15,713 | 렉서별 C++ 클래스·`LexerModule` + Rust 호출 다리, 카탈로그 | `*_lexer.cxx`, `lexer_support.cxx`, `notex_lexer_catalogue.cxx` |
| C. Lexilla 지원 | 5 | 542 | `PropSetSimple`, `WordList`, `LexerBase`, `LexAccessor` 등의 ABI 껍데기 | `lexilla_support.cxx`, `notex_lexer_base.cxx` |
| D. 정규식 연결 | 1 | 82 | `RegexSearchBase`·`DocWatcher` 상속 클래스 | `rust_regex_search.cxx` |
| E. 문서·저장소 | 26 | 7,993 | `CellBuffer`, `Document`, `PerLine`, `UndoHistory`, `ChangeHistory`, `RunStyles`, `Decoration` … | `notex_scintilla_document.cxx`(3,157), `notex_scintilla_cell_buffer.cxx`(1,645) |
| F. 뷰·배치·스타일 | 17 | 4,658 | `EditView`, `MarginView`, `PositionCache`, `ViewStyle`, `Selection`, `LineMarker`, `Indicator` … | `notex_scintilla_edit_view.cxx`(1,452) |
| G. 편집기·보조 창 | 5 | 5,752 | `Editor`, `ScintillaBase`, `KeyMap`, `CallTip`, `AutoComplete` | `notex_scintilla_editor.cxx`(4,262) |
| H. Win32 플랫폼 | 6 | 7,447 | `ScintillaWin`, `PlatWin`, `SurfaceGDI`, `SurfaceD2D`, `ListBox`, 한자 변환 | `notex_scintilla_windows.cxx`(4,297) |
| **합계** | **188** | **42,235** | | |

188개 중 12개는 `rust-port/engine/`의 파일을 그대로 컴파일하고, 176개는 빌드 스크립트가
`OUT_DIR`에 생성한다. 생성 방식은 두 가지다.

- **원본 텍스트를 읽어 메서드 본문을 바꿔 쓰기.** `engine/*_sources.rs`가 체크아웃 밖
  원본 `.cxx`를 문자열로 읽고, 서명을 찾아 본문을 Rust 호출로 바꾼다. 서명이 달라지면
  빌드가 실패한다. 대상은 `Editor.cxx`, `Document.cxx`, `CellBuffer.cxx`, `EditView.cxx`,
  `PositionCache.cxx`, `PerLine.cxx`, `UndoHistory.cxx`, `Selection.cxx`, `ViewStyle.cxx`,
  `MarginView.cxx`, `LineMarker.cxx`, `EditModel.cxx`, `KeyMap.cxx`, `ScintillaBase.cxx`,
  `ScintillaWin.cxx`, `HanjaDic.cxx`, `ListBox.cxx`, `PlatWin.cxx`, `SurfaceD2D.cxx`,
  `SurfaceGDI.cxx` 등이다.
- **`engine/`의 어댑터에 생성 조각을 끼워 넣기.** 렉서 단위가 대부분 이렇다. 일부 렉서
  (`LexCPP`, `LexHTML`, `LexPython`, `LexRust` 등)는 원본 `.cxx`의 앞부분(클래스 선언,
  옵션 이름, 키워드 목록)을 그대로 가져온다.

외부 트리의 `.cxx`를 **손대지 않고 그대로 컴파일하는 단위는 0개**다. 다만 큰 생성
단위에는 원본 C++ 줄이 그대로 남아 있다.

| 생성 단위 | 코드 줄 | 원본과 같은 줄 | Rust 호출 수 | 원본 코드 줄 |
| --- | ---: | ---: | ---: | ---: |
| `notex_scintilla_editor.cxx` | 2,748 | 483 | 324 | 6,469 |
| `notex_scintilla_document.cxx` | 2,345 | 365 | 197 | 2,436 |
| `notex_scintilla_cell_buffer.cxx` | 1,261 | 213 | 91 | 860 |
| `notex_scintilla_edit_view.cxx` | 1,110 | 47 | 97 | 1,915 |
| `notex_scintilla_windows.cxx` | 3,358 | 740 | 214 | 2,746 |
| `notex_windows_SurfaceD2D.cxx` | 526 | 339 | 101 | 1,178 |
| `notex_windows_SurfaceGDI.cxx` | 352 | 215 | 77 | 575 |
| `notex_windows_PlatWin.cxx` | 509 | 164 | 28 | 498 |
| `notex_windows_ListBox.cxx` | 303 | 202 | 34 | 666 |

같은 줄로 남은 것은 대부분 클래스 선언, 생성자·소멸자, 단순 접근자, OS·COM 호출이다
(`native_*_abi_review.json`이 함수 단위로 분류해 둔 것과 일치한다). 나머지 줄은
Rust를 부르기 위한 접착 코드다.

### 3.2 실제로 포함되는 헤더 (252개)

| 출처 | 개수 | 줄 | 내용 |
| --- | ---: | ---: | --- |
| 외부 트리의 원본 헤더(수정 없음) | 40 | 9,403 | 아래 목록 |
| `OUT_DIR`에 생성한 `.h` | 108 | 7,165 | 원본 헤더를 고쳐 쓴 것 34개(`Editor.h`, `Document.h`, `CellBuffer.h`, `SplitVector.h`, `Partitioning.h`, `Selection.h`, `PlatWin.h`, `OptionSet.h`, `StyleContext.h` …)와 Rust 함수 선언 헤더 74개 |
| `OUT_DIR`에 생성한 `.inc` | 99 | 2,365 | Rust 제어기가 부르는 콜백 본문(C++ 상태 접근) |
| `rust-port/engine/`의 헤더 | 5 | 108 | `scintilla_ffi_exceptions.h` 등 |

수정 없이 쓰는 원본 헤더 40개:

- 공개 ABI(계속 지켜야 하는 것): `scintilla/include/ILexer.h`, `ILoader.h`, `Sci_Position.h`,
  `Scintilla.h`, `ScintillaMessages.h`, `ScintillaStructures.h`, `ScintillaTypes.h`,
  `BoostRegexSearch.h`, `lexilla/include/SciLexer.h`,
  `PowerEditor/src/MISC/PluginsManager/PluginInterface.h`, `Notepad_plus_msgs.h`
- Scintilla 내부: `AutoComplete.h`, `CaseConvert.h`, `CaseFolder.h`, `ContractionState.h`,
  `Debugging.h`, `Decoration.h`, `EditModel.h`, `EditView.h`, `MarginView.h`, `PerLine.h`,
  `Platform.h`, `Position.h`, `RunStyles.h`, `ScintillaBase.h`, `XPM.h`
- Win32 계층: `HanjaDic.h`, `ListBox.h`, `ScintillaWin.h`, `SurfaceD2D.h`, `SurfaceGDI.h`, `WinTypes.h`
- Lexilla 내부: `Accessor.h`, `DefaultLexer.h`, `InList.h`, `LexerBase.h`, `LexerSimple.h`,
  `PropSetSimple.h`, `StringCopy.h`, `WordList.h`

`boostregex/` 헤더는 제품 단위에 하나도 포함되지 않는다(포함 경로에만 남아 있다).

### 3.3 `rust-port/engine/` 폴더의 C++ (체크인된 것)

| 종류 | 파일 | 줄 |
| --- | ---: | ---: |
| `.cxx` | 161 | 17,719 |
| `.h` | 89 | 1,658 |
| `.inc` | 195 | 7,337 |
| 이를 조립하는 Rust 빌드 모듈(`*_sources.rs`, 렉서 생성기 등) | 319 | 23,443 |

`.cxx` 중 3개(`original_encoding_detector.cxx`, `regex_utf16_iterator.cxx`,
`scintilla_document_find.cxx`)는 빌드 모듈 어디에서도 참조하지 않는다. 제품에는 들어가지 않는다.

### 3.4 Rust 쪽 절반

| 묶음 | 파일 | 줄 | 역할 |
| --- | ---: | ---: | --- |
| `src/scintilla_*.rs` | 276 | 34,980 | 편집기·문서·플랫폼 제어기. C++ 객체를 콜백으로 조작 |
| `src/*_lexer.rs` | 126 | 47,566 | 렉서 알고리즘. C++ `StyleContext`·`Accessor`를 `extern "C"`로 호출 |
| `src/lexer_*.rs`, `native_*.rs`, `lexilla*.rs` | 32 | 4,832 | 렉서 공용 정책, 카탈로그 |

경계의 크기: C++에서 부르는 Rust 함수(`#[no_mangle]`) 1,203개, Rust에서 C++ 기호를
가져오는 `extern` 블록 117개, `"C-unwind"` 사용 392곳.

제어기의 모양은 다음과 같다(`src/scintilla_editor_clipboard.rs`).

```rust
fn line(&self, allow_protected: bool) -> Result<bool, ()> {
    let line = self.q(2, self.q(1, 0, 0)?, 0)?;   // 번호 = C++ 콜백의 연산
    let start = self.q(3, line, 0)?;
    ...
```

`self.q(번호, …)`가 `engine/editor_clipboard_callback.inc`의 `switch`로 들어가 C++ 객체를
읽거나 고친다. 즉 Rust 코드는 **상태가 없는 제어 흐름**이고, 이것만으로는 편집기가 되지 않는다.

### 3.5 제품 밖에서 컴파일되는 C++

| 항목 | 언제 | 비고 |
| --- | --- | --- |
| 원본 비교 테스트 | `--features native-lexer-reference-tests`일 때만 | `tests/`의 `.cxx` 346개와 원본 Scintilla·Lexilla 단위를 컴파일해 Rust 결과와 비교한다. CI의 테스트 단계는 이 기능을 켠다 |
| GUI 스모크용 DLL | 스크립트가 필요할 때 `cl`/`g++`로 빌드 | 제삼자 플러그인·외부 렉서를 흉내 내는 것이므로 C++인 것이 맞다 |
| `vswhom-sys`의 `ext/vswhom.cpp` | **MSVC 타깃 빌드 때마다** | `embed-resource` → `vswhom` → `vswhom-sys` 의존. 제품에 들어가지 않지만 빌드 스크립트가 `cl.exe`를 부른다. NoteX 소스에 C++가 없어도 남는 숨은 의존이다 |
| 설치 런처(`setup/`) | — | C++ 없음. `rustc` 직접 호출과 `rc.exe`/`windres`만 쓴다 |

### 3.6 "C++ 컴파일"과 별개인 원본 의존

빌드 스크립트는 원본 C++ **텍스트를 데이터로도** 읽는다. C++ 컴파일을 없애도 남는다.

- `CaseConvert.cxx`, `CharacterCategoryMap.cxx`에서 유니코드 표를 추출(`unicode_search_table.rs`, `word_boundary_table.rs`)
- `KeyMap.cxx`에서 기본 키 표를 추출(`scintilla_keymap.rs`)
- `Lex*.cxx` 앞부분에서 옵션 이름·키워드 목록·스타일 번호를 가져옴
- `PowerEditor/`의 `langs.model.xml`, `stylers.model.xml`, 테마, `nativeLang`, `ScintillaEditView.cpp`의 언어 이름 표, `menuCmdID.h`, `Parameters.cpp`

## 4. 왜 아직 C++인가

`NATIVE_ENGINE_MIGRATION.md`가 든 범주를 "외부가 의존하는 제약"과 "내부 편의"로 나눈다.

| 범주 | 실제 내용 | 판정 |
| --- | --- | --- |
| 플러그인 C API | `NppData`, `FuncItem`, `ShortcutKey`, `setInfo`/`beNotified`/`messageProc` 등 | **지켜야 하는 ABI이지만 순수 C 모양.** Rust가 이미 직접 다룬다. C++는 예외 포착 48줄뿐 |
| `ILexer5` (가상 함수 28개) | 외부 렉서 DLL과 플러그인이 구현해 `SCI_SETILEXER`로 넘긴다. 반대로 NoteX 내장 렉서를 `NPPM_CREATELEXER`로 플러그인에 내준다 | **지켜야 하는 ABI.** 모든 인자와 반환이 정수·포인터라 Rust `#[repr(C)]` vtable로 같은 모양을 만들 수 있다. 가상 소멸자와 오버로드가 없다(`Release()`로 해제) |
| `IDocument` (가상 함수 24개) | 편집기가 구현하고 렉서가 호출한다 | 위와 같음 |
| `ILoader` (가상 함수 3개) | `SCI_CREATELOADER`가 돌려준다 | 위와 같음 |
| Scintilla 직접 함수 | `SciFnDirect(sptr_t, unsigned, uptr_t, sptr_t)` | **지켜야 하는 ABI.** 평범한 C 함수 포인터 |
| `Scintilla` 창과 메시지 | 창 클래스 이름, `SCI_*` 메시지 721개 경로, `SCN_*` 알림(`WM_NOTIFY`), 플러그인의 서브클래싱 | **지켜야 하는 계약.** Win32 메시지라 언어와 무관 |
| 버퍼 포인터 의미 | `SCI_GETCHARACTERPOINTER`, `SCI_GETRANGEPOINTER`, `SCI_GETGAPPOSITION`, `IDocument::BufferPointer` (NoteX 자신도 `auto_indent.rs`, `clipboard_formats.rs` 등에서 쓴다) | **지켜야 하는 계약.** 연속 메모리를 돌려줘야 하므로 Rust 문서 저장소도 갭 버퍼여야 한다 |
| 문서 포인터 | `SCI_GETDOCPOINTER`, `SCI_CREATEDOCUMENT`, 참조 수 | 불투명 포인터. 수명 규칙만 지키면 된다 |
| 내부 클래스·vtable 배치 | `Editor`, `Document`, `Surface`, `Window`, `ListBox` … | **편의.** 밖으로 나가지 않는다 |
| 타입 있는 객체·컨테이너 소유 | `std::vector`, `std::map`, `std::unique_ptr`, `SplitVector<T>`, `Partitioning<T>` | **편의.** Rust 구조체로 대체 가능. 작업량의 대부분이 여기에 있다 |
| RAII·C++ 예외(내부) | 메모리 부족을 `SC_STATUS_BADALLOC`으로, 정규식 오류를 `runtime_error`로 전달 | **편의.** `Result`로 대체 |
| C++ 예외(외부에서 들어오는 것) | 플러그인·외부 렉서가 던진 예외를 호스트가 `catch(...)`로 잡는다. 실제 MSVC DLL로 검증한 동작이다(`LANGUAGE_PLUGIN_COMPAT.md` 13·82행) | **진짜 제약.** 5.4절 |
| Windows COM·그래픽·IME | Direct2D/DirectWrite, OLE 끌어놓기(`IDropTarget`, `IDataObject` …), IMM | **편의.** OS 호출이라 Rust에서 부를 수 있다. 다만 `windows-sys`는 COM 인터페이스를 제공하지 않는다(질문 5) |
| C++17 상수 평가 | `constexpr` 표와 함수 | **편의.** `const fn`이나 생성된 표로 대체 |

요약하면 **C++여야만 하는 이유는 외부 예외 포착 하나**이고, 나머지 ABI는 Rust로
같은 모양을 낼 수 있다. 지금 C++가 남은 실제 이유는 이전 작업이 "객체는 C++에 두고
본문만 Rust로" 옮기는 방법을 택했기 때문이다.

## 5. C++ 없는 빌드에 필요한 것

### 5.1 Rust로 정의한 vtable

- `ILexer5`: 내장 렉서용 Rust 객체(옵션 집합, 키워드 목록, 하위 스타일 포함)가 이 vtable을
  구현한다. `CreateLexer`/`GetLexerCount`/`GetLexerName`/`LexerNameFromID` 카탈로그는
  이미 Rust다(`src/lexer_catalogue.rs`). 객체 생성만 C++로 넘어간다.
- `ILexer5` 소비: 외부 DLL이 준 포인터의 vtable을 Rust가 직접 호출한다.
- `IDocument`, `ILoader`: Rust 문서 객체가 구현한다.
- x64와 ARM64 Windows에는 호출 규약이 하나뿐이라 `SCI_METHOD`(`__stdcall`)는 의미가 없다.
  이 인터페이스들은 원래 COM처럼 쓰도록 설계돼 있다.

### 5.2 Rust 편집기 객체 모델

원본 Scintilla 코어와 Win32 계층은 `.cxx`만 42,546줄이다. 다음을 Rust 구조체로 가져야 한다.

1. 저장소: 갭 버퍼, 줄 시작 분할, 스타일 바이트, Undo 기록, 변경 기록, 줄별 데이터
   (마커·접기 수준·줄 상태·여백·주석), 실행 길이 스타일, 장식, 축소 상태
2. 문서: 위를 묶고 감시자, 렉서 연결, 정규식 연결, `IDocument`/`ILoader`
3. 뷰 모델: 스타일, 줄 배치 캐시, 선택, 여백·본문 그리기(추상 `Surface` 대상)
4. 편집기: 명령, 721개 메시지 경로, 알림, 자동 완성, 콜팁, 키 표
5. 플랫폼: 창 프로시저, IME, 클립보드, OLE 끌어놓기, 스크롤, 타이머, GDI·Direct2D
   표면, 글꼴, 목록 상자 창

기존 제어기 34,980줄은 검증된 동작(재진입 시 피연산자 순서 같은 세부까지)을 담고
있으므로 버리지 않는다. 각 제어기의 콜백 제공자(`.inc` 195개)를 Rust 상태 위의 구현으로
바꾸는 것이 기본 방법이다. 번호 콜백 방식이 그대로 남으면 코드가 읽기 어렵다는 점은
감수해야 한다.

### 5.3 다른 경계를 택하는 방법

Scintilla를 별도 DLL(`Scintilla.dll`, 원본 그대로)로 빼서 NoteX.exe에는 C++를 넣지 않는
방법도 있다. 그러나 이는 C++를 옮길 뿐 없애지 않고, "실행 파일 하나, OS 라이브러리만
의존"이라는 현재 성질과 Rust로 옮긴 알고리즘을 모두 잃는다. **권하지 않는다.**

### 5.4 플러그인 호환을 깨지 않고는 할 수 없는 것

- **외부 C++ 예외 포착.** Rust에는 `catch(...)`에 해당하는 안정 기능이 없다.
  `catch_unwind`가 외부 예외를 만났을 때의 동작은 보장되지 않고, `extern "C"` 경계로
  외부 예외가 들어오면 프로세스가 중단될 수 있다. 선택지는 셋이다.
  1. 예외 포착용 C++ 수십 줄을 남긴다(지금의 `plugin_callbacks.cxx` + 외부 `ILexer5`
     호출용 얇은 감싸개). C++는 0이 아니게 되지만 호환은 그대로다.
  2. Windows 구조적 예외 처리를 Rust에서 직접 다루는 방법을 검증해 쓴다(단계 1의 실험).
     된다는 보장이 없고 위험한 코드다.
  3. 예외를 던지는 플러그인은 NoteX를 종료시킨다고 문서화한다. 검증된 호환 동작을 버린다.
- **ABI 모양 변경.** 위 4절의 "지켜야 하는" 항목은 한 바이트도 바꿀 수 없다. Rust로
  옮겨도 바꿀 필요가 없으므로 문제는 아니다.
- **비공개 내부에 의존하는 플러그인.** `SCI_GETDIRECTPOINTER` 값을 `ScintillaWin*`로
  해석하는 식의 플러그인은 원본에서도 지원 대상이 아니다. 깨질 수 있으나 범위 밖으로 본다.
- **버그까지 같은 동작.** 상태를 다시 쓰면 미세한 차이가 생길 수 있다. 호환을 "깨는"
  것은 아니지만 위험이므로 6절의 차이 비교 검증으로 막는다.

## 6. 단계별 계획

크기 표기: S(1천 줄 이하), M(1~5천), L(5천~1만 5천), XL(그 이상). 새로 쓰거나 고치는
Rust 기준의 어림값이며 근거는 3절의 수치다. 일정으로 환산하지 않았다.

공통 검증(모든 단계):

```powershell
cargo build --locked --release --manifest-path rust-port/Cargo.toml
cargo test --locked --release --manifest-path rust-port/Cargo.toml --bin NoteX -- --test-threads=1
cargo clippy --locked --manifest-path rust-port/Cargo.toml --all-targets -- -D warnings
```

GUI 스모크는 한 번에 하나만 돌린다. 여러 스크립트가 "두 빌드 비교" 방식이므로
(`native_priority_lexer_smoke.py`, `native_remaining_lexer_smoke.py`,
`native_regex_live_smoke.py`, `native_autocomplete_live_smoke.py`), **서명된 0.1.17
실행 파일을 고정 대조군**으로 쓴다. 이 비교에는 C++ 컴파일러가 필요 없다.

### 단계 0 — 기준선과 빌드 준비 (S)

- 0.1.17 실행 파일과 현재 비교 결과(66개 렉서 ID·198 스냅샷, 정규식 310건·2,144 스냅샷,
  완성 360건·2,520 스냅샷)를 대조군으로 보관한다.
- `notex_product_sources.txt`의 단위 수와 줄 수를 검사 항목으로 만들어, 줄어들기만
  하도록 한다(현재 188 / 42,235).
- `embed-resource`를 `rc.exe`/`windres` 직접 호출로 바꿔 `vswhom-sys`의 C++ 빌드를 없앤다.
- 검증: 공통 검증, `python rust-port/tests/native_app_smoke.py <exe>`, 버전 리소스·아이콘·매니페스트 확인.
- 이 단계 뒤: C++ 단위 188개 그대로. 컴파일러 필요.

### 단계 1 — 경계 기술 실험 (S, 제품 변경 없음)

뒤 단계 전체가 기대는 가정 세 가지를 작은 실험으로 먼저 확인한다.

1. Rust로 만든 `ILexer5` 객체를 지금의 C++ Scintilla에 `SCI_SETILEXER`로 넘겨 스타일과
   접기가 같게 나오는지. 그리고 Rust가 실제 MSVC 외부 렉서 DLL의 vtable을 직접 호출하고,
   그 DLL에 Rust로 만든 `IDocument`를 넘겨도 같은 결과가 나오는지
   (`tests/native_external_lexer_smoke.py`의 DLL 사용).
2. 5.4절의 예외 선택지 2가 MSVC·GNU 양쪽에서 실제로 동작하는지.
3. Direct2D/DirectWrite와 OLE 끌어놓기를 Rust에서 부르고 구현하는 방법
   (`windows` 크레이트 추가 또는 손으로 쓴 vtable)의 크기와 바이너리 영향.

결과를 이 문서에 반영한 뒤 사용자 결정(질문 2, 5)을 받는다. 컴파일러 필요.

### 단계 2 — 렉서 계층에서 C++ 제거 (L)

대상: 그룹 B와 C, 132개 단위 16,255줄. 단위 수로는 70%다.

- 2a. Rust 렉서 런타임: `ILexer5` vtable 객체, `IDocument` 위의 `LexAccessor`·`StyleContext`,
  `WordList`, 옵션 집합, 하위 스타일. 가장 단순한 렉서(plain, TOML)부터 전환.
- 2b. 함수형(`LexerModule`) 렉서를 묶음으로 전환.
- 2c. 객체형 렉서(C++, HTML, Python, Rust 등 옵션이 많은 것) 전환.
- 2d. 카탈로그의 객체 생성을 Rust로. `lexer_*_sources.rs`와 `ported_lexers.rs`의 C++ 생성 제거.

이 경계는 `ILexer5`/`IDocument`라는 안정된 ABI이므로, 아직 C++인 Scintilla와 임시 코드 없이
맞물린다. 지금은 문자마다 FFI 호출이 오가는데 버퍼 단위 접근으로 바뀌므로 렉싱 속도가
나아질 가능성이 있다(`REMAINING.md`에 8.9.9 대비 C++ 2.9배, Python 8.4배 느리다고
기록돼 있다). 측정 전에는 약속할 수 없다.

- 검증: `cargo test … --features native-lexer-reference-tests --test native_lexer_reference`
  (원본 C++ 렉서와 비교), `native_priority_lexer_smoke.py`, `native_python_lexer_smoke.py`,
  `native_remaining_lexer_smoke.py`, `native_external_lexer_smoke.py`,
  `language_plugin_acceptance.py`, `native_language_preferences_smoke.py`,
  `performance_acceptance.py`. 기능 플래그로 테스트한 뒤에는 플래그 없이 제품을 다시 빌드한다.
- 이 단계 뒤: C++ 단위 56개, 25,980줄. 컴파일러 필요.

### 단계 3 — Rust 문서 계층 (L, 제품에는 아직 연결하지 않음)

5.2절의 1·2번을 Rust 구조체로 만든다. 창 없이 테스트할 수 있다. `IDocument`와 `ILoader`를
구현하고 단계 2의 렉서와 Rust 정규식을 직접 연결한다. 그룹 D·E(27개 단위, 8,075줄)를
대체할 준비다.

- 검증: 기존 원본 비교 테스트(`native_cell_*`, `native_document_*`, `native_undo*`,
  `native_per_line*`, `native_change_*` 등)를 Rust 구조체 대상으로도 돌린다. 편집·Undo
  무작위 연산열을 C++ 문서와 Rust 문서에 동시에 적용해 내용·스타일·줄 상태를 비교하는
  차이 테스트를 추가한다. 8GiB 가상 스트림 경계 사례 유지.
- 이 단계 뒤: 제품의 C++ 단위는 그대로 56개. 컴파일러 필요.

### 단계 4 — Rust 뷰와 편집기 코어 (XL, 제품에는 아직 연결하지 않음)

5.2절의 3·4번. 그리기는 추상 표면 트레이트를 대상으로 한다. 그룹 F·G(22개 단위,
10,410줄)를 대체할 준비다. 계획에서 가장 큰 단계이므로 스타일·배치 → 본문 그리기 →
명령·메시지 → 자동 완성·콜팁 순으로 나눈다.

- 검증: 기존 `native_edit_view_*`, `native_editor_*`, `native_base_*`, `native_view_style*`,
  `native_margin_view*` 비교를 Rust 구조체 대상으로 돌린다. 기존 Editor 비교 장치
  (메시지 시나리오 4,988개)를 재사용해 721개 메시지 경로의 결과·알림 순서·출력 버퍼를
  C++ 편집기와 비교한다. 그리기는 호출 기록을 비교한다.
- 이 단계 뒤: C++ 단위 56개. 컴파일러 필요.

### 단계 5 — Rust Win32 플랫폼 계층 (L~XL)

5.2절의 5번. 그룹 H(6개 단위, 7,447줄)를 대체한다. 이 단계 끝에 **Rust 엔진이 실제
창으로 뜬다**. 숨은 전환 스위치(환경 변수 등)로 Rust 엔진을 선택하고 기본값은 C++로 둔다.

- 검증: Rust 엔진으로 전체 GUI 스모크. 특히 `native_editor_display_smoke.py`,
  `native_autocomplete_live_smoke.py`, `native_regex_live_smoke.py`, `native_finder_smoke.py`,
  `native_streamed_open_smoke.py`, `native_encoding_smoke.py`, `native_shell_drop_smoke.py`,
  `windows_shell_acceptance.py`, `native_plugin_lifecycle_smoke.py`, `native_plugin_query_smoke.py`,
  `native_dock_smoke.py`, `native_document_sidebar_smoke.py`, `native_compare_smoke.py`,
  `ui_dialog_capture.py`. 한글 IME 조합·재변환·한자 변환, 고대비, 배율 변경, RTL,
  GDI와 DirectWrite 각 렌더링 방식은 사람이 직접 확인해야 한다.
- 이 단계 뒤: C++ 단위 56개. 컴파일러 필요.

### 단계 6 — 전환 (M, 검증 위주)

- Rust 엔진을 기본값으로 바꾸고, C++ 엔진을 Cargo 기능(기본 꺼짐)으로 돌린다.
- 수락 조건: 0.1.17 대조군과의 모든 비교 통과, `performance_acceptance.py`에서 퇴보 없음,
  실제 플러그인(mimeTools, NppConverter, NppExport)과 MSVC 외부 렉서 통과, 서명 설치 수명 검증.
- 이 단계 뒤: 기본 제품 빌드는 C++를 컴파일하지 않는다(예외 선택지 1을 택했다면 수십 줄 예외).
  **여기서부터 제품 빌드에 C++ 컴파일러가 필요 없다.**

### 단계 7 — C++ 삭제와 문서 정리 (S~M)

- `engine/`의 `.cxx`·`.h`·`.inc`(26,714줄)와 C++ 생성용 `*_sources.rs`, `cc` 의존,
  `libstdc++` 링크 설정 삭제. 데이터 생성기(언어 프로필, 테마, 지역화, 키 표, 유니코드 표)는 유지.
- `UPSTREAM.md`, `NATIVE_ENGINE_MIGRATION.md`, `REMAINING.md`, `CLAUDE.md`, CI 갱신.
  Scintilla·Lexilla에서 파생한 Rust 코드의 저작권·라이선스 고지는 그대로 둔다.
- **사용자 결정(2026-12-15): "현재 작업 저장소에는 C++코드가 최종적으로 안남게 해야 한다. 전환 작업 후 검증이 완료된
  C++로직은 모두 제거해야 한다. hard delete처리해야 한다".** 기능 `cpp-engine`과 `native-lexer-reference-tests`를 끈 채로
  남기지 않고 파일을 지운다. 질문 1은 (다), 질문 9는 "남기지 않음"으로 정해졌다.
- 순서(위 결정을 푼 것): ① 단계 6의 남은 수락 조건을 끝낸다. ② 비교로만 지키던 동작 중 필요한 것을 기록된 기대값이나 단위
  테스트로 옮긴다. 지운 뒤에는 원본과 비교할 수 없다. ③ ARM64의 `plugin_callbacks.cxx`와 테스트용 플러그인·렉서 DLL의 C++를
  바꾼다. ④ C++ 파일과 빌드 설정을 지운다. Git 이력은 그대로 둔다(해석이며, 사용자가 따로 말하면 바꾼다).
- 검증: 깨끗한 체크아웃에서 C++ 컴파일러가 `PATH`에 없는 상태로 빌드와 단위 테스트 통과.

### 단계 8 — (선택) MSVC 설치 자체를 없애기

7절 참조. 출하 타깃을 바꾸는 결정이라 별도 승인 사항이다.

### 다른 진행 방식

위 계획은 단계 3~5에서 Rust 엔진을 옆에 따로 만들고 단계 6에서 한 번에 바꾼다.
제품이 중간에 깨지지 않고 C++ 엔진을 끝까지 대조군으로 쓸 수 있지만, 그동안 제품의
C++ 단위 수는 56에서 줄지 않는다.

대안은 계층별로 바로 교체하는 것이다(문서 → 뷰 → 편집기 → 플랫폼). 단계마다 C++가
눈에 보이게 줄지만, 아직 C++인 위 계층이 Rust 계층을 부르도록 임시 C++ 파사드(`Document`의
메서드 약 230개, `Surface`의 가상 함수 46개 등 수천 줄)를 쓰고 나중에 버려야 하고,
매 단계가 제품에 바로 들어가므로 퇴보 위험이 크다. 권하는 쪽은 앞의 방식이다(질문 3).

## 7. 단계별 컴파일러 필요 여부

| 시점 | 제품 빌드의 C++ 컴파일 | MSVC 타깃에 필요한 것 | GNU 타깃에 필요한 것 |
| --- | --- | --- | --- |
| 현재 | 188개 단위 + `vswhom.cpp` | Build Tools(`cl.exe`, `link.exe`, CRT), Windows SDK(`rc.exe`, 라이브러리) | MinGW `g++`, `libstdc++.a`, `windres` |
| 단계 0 뒤 | 188개 | 같음 (`vswhom.cpp`만 사라짐) | 같음 |
| 단계 2 뒤 | 56개 | 같음 | 같음 |
| 단계 3~5 뒤 | 56개 | 같음 | 같음 |
| 단계 6·7 뒤 | 0개(예외 선택지 1이면 수십 줄) | `cl.exe`는 호출하지 않음. **`link.exe`, CRT·SDK 라이브러리, `rc.exe`는 계속 필요** → Build Tools와 SDK 설치는 여전히 필요 | 링커는 rustup의 `rust-mingw` 구성요소로 충분할 것으로 본다(단계 7에서 확인). `windres`만 별도 필요 |
| 단계 8 뒤 | 0개 | — | Visual Studio 없이 빌드 가능 |

- 정적 CRT(`+crt-static`)로 출하하려면 `libcmt.lib`, `libvcruntime.lib`, `libucrt.lib`이
  필요하고 이는 Build Tools와 SDK에만 있다. C++ 소스가 0이어도 마찬가지다.
- 선택 기능 `native-lexer-reference-tests`는 원본 C++를 컴파일하는 것이 목적이므로
  모든 단계에서 C++ 컴파일러가 필요하다. CI가 이 기능을 켜므로 CI에는 컴파일러가 남는다.
- GUI 스모크용 DLL(가짜 플러그인, 외부 렉서)도 C++ 컴파일러로 만든다. 미리 빌드해
  보관하면 평소 검증에는 필요 없다.
- 단계 8의 방법: (가) `x86_64-pc-windows-gnu`로 출하. 지금 "출하는 MSVC" 정책의 이유는
  외부 렉서와의 C++ ABI인데, vtable 호출이 Rust로 옮겨지면 x64에서는 두 타깃의 호출
  모양이 같다. 다만 예외 처리와 CRT(`msvcrt.dll`)가 달라지므로 실제 플러그인으로 다시
  검증해야 한다. (나) MSVC 타깃을 유지하되 `rust-lld`와 별도로 받은 CRT·SDK 라이브러리로
  링크. 라이선스 확인이 필요하다. ARM64는 GNU 계열 타깃이 자체 링커를 갖지 않으므로
  MSVC 도구가 계속 필요할 가능성이 높다.

## 8. 위험

- **규모.** 단계 3~5는 사실상 Scintilla의 상태 계층을 다시 구현하는 일이다. 이전 이관이
  알고리즘을 옮기는 데 24개 배치가 걸렸고, 이번에는 소유권이 바뀐다.
- **입력기와 그리기.** 한글 IME, DirectWrite 글꼴 대체, 고대비·배율은 자동 테스트가
  약한 영역이다. 사람 확인이 필요하다.
- **성능.** 줄 배치 캐시와 그리기 경로는 민감하다. 전환 수락에 성능 기준을 둔다.
- **원본 추종.** 지금은 원본이 바뀌면 지문 검사로 빌드가 실패해 알려 준다. C++를 지우면
  Scintilla·Lexilla 새 버전 반영은 수작업 이식이 된다(질문 10).
- **두 엔진 병행 기간.** 단계 3~6 동안 기능 수정은 두 엔진에 모두 들어가야 한다.

## 9. 사용자에게 묻는 질문

1. **목표 수준.** (가) 제품 실행 파일에 C++ 컴파일이 없음 (나) 빌드가 원본 C++ 텍스트를
   데이터로도 읽지 않음(3.6절) (다) 테스트 대조군까지 C++ 없음. 이 계획은 (가)까지다.
2. **외부 C++ 예외.** 5.4절의 선택지 1(수십 줄 C++ 유지), 2(실험 결과에 따라 Rust로),
   3(예외 시 종료를 허용) 중 무엇인가. "C++ 0"과 "검증된 플러그인 호환" 중 우선순위의 문제다.
3. **진행 방식.** Rust 엔진을 옆에 만들어 한 번에 전환(권장)인가, 계층별 즉시 교체인가.
4. **렌더링 범위.** 환경설정의 렌더링 방식(GDI와 DirectWrite 계열)을 모두 유지하는가.
   GDI를 빼면 단계 5가 줄지만 기능이 줄어든다.
5. **COM 바인딩.** Direct2D/DirectWrite/OLE용으로 `windows` 크레이트를 추가해도 되는가,
   `windows-sys`만 쓰고 vtable을 손으로 선언하는가.
6. **출하 툴체인.** 제거 뒤에도 MSVC 타깃으로 출하하는가(Build Tools 설치 필요),
   GNU 타깃 출하를 검토하는가. ARM64 출하는 유지하는가.
7. **성능 수락 기준.** "0.1.17보다 느려지지 않음"이면 되는가, 원본 대비 목표가 있는가.
8. **릴리스.** 이 작업 중에도 0.1.x 릴리스를 계속 내는가. 그렇다면 MSVC Build Tools
   설치는 지금 필요하다.
9. **원본 비교 테스트(결정: 남기지 않음, 단계 7).** C++ 대조군을 선택 기능으로 계속 두는가(CI에 C++ 컴파일러 유지),
   기록된 결과로 바꾸는가.
10. **원본 버전.** 고정 리비전(`d87f8bd8…`)에 머물러도 되는가, Scintilla·Lexilla 갱신을
    따라가야 하는가.
11. **시작 범위.** 전체 승인 전에 단계 0~2(렉서 계층까지, 단위 수 70% 감소)만 먼저
    진행할 것인가. 단계 2는 나머지와 독립적이고 되돌리기 쉽다.
