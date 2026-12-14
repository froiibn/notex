# 10번 빌드·품질·릴리스 검증

> 아래는 당시의 검증 기록이다. 여기 나오는 C++ 시험 파일, 그것을 쓰던 스크립트와 기능
> `native-lexer-reference-tests`는 2026-12-15에 저장소에서 지웠다([CPP_REMOVAL_PLAN.md](CPP_REMOVAL_PLAN.md) 단계 7 결과).

검증 기간: 2026-11-28~29, NoteX **0.1.14**. **10번의 로컬 Windows x64 범위를
완료했다.** 최종 실행파일·서명 설치파일과 설치 수명 검증을 확정했다.
근거는 `target/verification/build-quality-release-x64/acceptance.json`에 있다.

## 수정 범위

- Cargo가 `tests/`의 포함용 조각을 독립 테스트로 수집해 컴파일에 실패하던 문제를
  수정했다. `autotests = false`와 완전한 테스트 진입점 6개를 명시했다.
- 경로·ACL·junction 준비가 필요한 `document_path_compat`은
  `filesystem-acceptance-tests` 기능으로 분리했고, 기존 전용 준비 스크립트를
  갱신했다. 코드 검사를 제외한 것이 아니라 자동 실행의 선행 조건을 명시한 것이다.
- 빌드 생성기의 무효 자기 치환, 불필요한 순회·참조·임시 반환과 사용하지 않는
  이전 생성기를 정리했다. 원본 추출 범위와 ABI 이름·상수는 유지했다.
- 렉서별 공통 `lexer_support.rs` 포함 57곳을 하나의 모듈로 연결했다. 앱과
  원본 비교 하네스에 같은 모듈 진입점을 선언했다.
- 연속된 독립 조건, 동일 결과 분기, 불필요한 괄호·캐스트·복사와 반복을 정리했다.
  조건의 단락 평가 순서를 유지했다. 부동소수점 비교는 NaN의 기존 동작도 보존했다.
- 사용하지 않는 이전 API·상태를 제거하고 테스트 전용 트랜잭션은 테스트 구성에
  한정했다. 큰 비교 결과 enum은 Box로 보관하고, 복잡한 내부 타입에는 이름을 붙였다.
- C 문자열 수명과 Win32 메시지 초기화를 명시했다. 번들 설정 카탈로그의 원본
  컨트롤 매핑 불변식을 로딩 시 확인한다.
- 긴 네이티브·렌더링·대화상자 함수 인자는 함수별 `#[expect]`와 이유를 붙였다.
  새 전역 Clippy 경고 차단은 추가하지 않았다. 독립 테스트의 재사용 모듈에만
  호출하지 않는 호스트 진입점의 `dead_code` 허용 범위를 명시했다.
- GNU Debug에서 발견한 목록 상자 원본 비교의 잘못된 입력 범위를 수정했다.
  ResizeToCursor의 C++ `std::clamp`에는 최소 크기보다 작은 최대 크기를 전달할 수
  없다. 후보 0개는 원본의 이 전제 조건을 위반하므로 유효 원본 비교와 Rust의
  빈 목록 안전 처리 검사를 분리했다. 별도 Debug 집중 검사 11,800개가 통과했다.
  중단 코드는 STL assertion의 fast-fail이었으며 제품 버퍼 오버런으로 판정하지 않았다.
- 예외 포인터 기본 초기화를 명시하고 비교 하네스 UINT 진단 형식을 수정했다.
- 최종 비교 GUI 검증에서 인라인 강조와 태그 속성 강조가 표시 번호 26을
  공유하는 충돌을 발견했다. 비교 강조를 플러그인 할당·태그·검색·IME·변경
  추적과 겹치지 않는 호스트 예약 번호 25로 분리했다. 실제 양쪽 창의 강조·
  한글 바이트 경계·이동 줄·편집 후 제거를 라이트·다크에서 다시 검증했다.
  이 앱 변경 뒤 네 구성에서 앱 231개씩 추가 통과했고, 변경하지 않은 엔진의
  411개 원본 비교 결과와 분리해 기록했다.
- C++ 네이티브 코드와 비교 원본의 최적화를 Release와 같은 수준으로 명시했다.
  C++ 식의 미지정 평가 순서가 /Od와 /O2에서 달라져 재진입 콜백 추적이
  어긋나던 구성을 바로잡았다. Rust Debug의 오버플로·디버그 검사는 유지한다.
  따라서 아래 Debug 행은 Rust Debug + Release 최적화 네이티브 코드이며,
  미최적화 C++ 원본과의 동일성을 뜻하지 않는다.

`scintilla/`와 `lexilla/`는 변경하지 않았다. 관련 없는 UI 디자인 변경이나 전체
파일 서식 재정렬은 수행하지 않았다.

## 로컬 구성과 검사 범위

Rust/Clippy 1.99.1, MSVC 14.44 도구·Windows SDK 10.0.26100.0,
GNU MinGW-w64 GCC 15.1.0을 사용한다. Windows 11 Pro x64 빌드 26300에서 실행한다.

| 구성 | 엄격한 Clippy | 단위·원본 비교 |
| --- | --- | --- |
| MSVC x64 Debug | 통과 | 718개 통과 |
| MSVC x64 Release | 통과 | 718개 통과 |
| GNU x64 Debug | 통과 | 718개 통과 |
| GNU x64 Release | 통과 | 718개 통과 |

기본 Clippy 범위는 `--all-targets -- -D warnings`다. 별도 filesystem 검사 구성도
엄격한 Clippy를 통과했고, 준비된 실제 파일시스템에서 34개 검사가 통과했다.
네 구성의 기본·원본 비교는 각 718개(합계 2,872개)다. 비교 표시 번호 수정 뒤
앱 231개를 네 구성에서 추가 통과했다. 각 구성의 무시 3개와 앱 재검사의 무시
1개는 아래의 동일한 기존 대용량 UAC 사례다. 별도 새 미검증 기능을 숨긴 것이 아니다.
네이티브 원본 비교는 `native-lexer-reference-tests` 기능을 켠 Debug·Release에서
실행한다. 테스트용 원본을 제품에 포함하지 않도록 마지막 제품 빌드는 기능 없이
다시 수행한다.

기존 1 GiB 초과 UAC 검사는 자동 반복하지 않는다. 같은 검사가 앱·저장·영수증
타깃에 포함되어 세 곳에서 무시되며, 이는 이전 실제 UAC 검증 결과와 구분한다.
2026-12-03의 [후속 정리](LOCAL_FOLLOWUPS.md)에서 GNU 진단을 5,488→1,286건으로 줄이고
Release x64 기준을 추가했다. 아래 기존 로그는 11월 29일 당시 기록이다.
원본 비교용 GNU C++ 번들은 원본·생성 어댑터의 미사용·레이아웃·형식 등의 진단이
남아 있다. Rust Clippy 결과 및 제품 MSVC 빌드와 구분하고,
`gnu-reference-cxx-diagnostics.json`과 전체 로그에 기록한다. 이 번들을 경고 0으로
판정하지 않았으며, 진단을 숨기기 위한 전역 플래그도 추가하지 않았다.

재현 예:

```powershell
cargo clippy --locked --manifest-path rust-port/Cargo.toml --all-targets -- -D warnings
cargo clippy --locked --release --manifest-path rust-port/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path rust-port/Cargo.toml --features native-lexer-reference-tests -- --test-threads=1
cargo test --locked --release --manifest-path rust-port/Cargo.toml --features native-lexer-reference-tests -- --test-threads=1
& ./rust-port/tests/document_path_compat.ps1
cargo build --locked --release --manifest-path rust-port/Cargo.toml
```

위 명령은 x64 MSVC 개발 환경에서 실행한다. GNU 검사는 GNU 툴체인과 명시적
`--target x86_64-pc-windows-gnu`를 사용해 별도 표준 target 하위 경로에 둔다.
최종 제품과 로컬 패키징은 항상 `rust-port/target/release/NoteX.exe`를 사용한다.

## CI·ARM64·실환경의 구분

`.github/workflows/notex.yml`에 Debug·Release의 엄격한 Clippy와 원본 비교를 연결했다.
MSVC x64·MSVC ARM64·GNU x64 행렬을 유지한다. 서명 워크플로의 ARM64 구성도
유지한다. 원격 저장소 연결이 없어 GitHub Actions 실행은 하지 않았으며 YAML
구성 검사와 로컬 실행 결과를 원격 CI 통과로 간주하지 않는다.

사용 중인 checkout/upload-artifact/download-artifact v7 태그의 action.yml은 공식
actions 저장소에서 확인했다. 상세 구성 결과는 `workflow-configuration.json`.
이 확인은 CI 작업 실행이나 공개 아티팩트 업로드를 뜻하지 않는다.

ARM64 로컬 컴파일 도구·대상 표준 라이브러리와 실제 장비는 이번 환경에 없다.
ARM64 빌드 실행 및 설치·실행·제거는 미검증으로 남긴다. 최소 지원 Windows,
다중·서로 다른 DPI, OS/Explorer 재시작, IME·접근성·실물 프린터는 기존
[9번 실환경 보류 표](WINDOWS_SHELL_ENVIRONMENT.md)를 유지한다.
GNU 외부 렉서는 범위 제외이며 x86 빌드·패키징·검증은 하지 않는다.

## 최종 서명·설치파일

- [Windows x64 설치파일](target/dist/azure/notex-release-87cd1daf1c804e74aaf739cbb1c1a2f4/notex-0.1.14-windows-x64-setup.exe)
- [포터블 ZIP](target/dist/azure/notex-release-87cd1daf1c804e74aaf739cbb1c1a2f4/notex-0.1.14-windows-x64-portable.zip)
- [서명·파일별 해시](target/dist/azure/notex-release-87cd1daf1c804e74aaf739cbb1c1a2f4/RELEASE.json), [SHA-256 목록](target/dist/azure/notex-release-87cd1daf1c804e74aaf739cbb1c1a2f4/SHA256SUMS.txt)
- [전체 최종 검사 결과](target/verification/build-quality-release-x64/acceptance.json)

정규 제품은 `rust-port/target/release/NoteX.exe`이며 테스트 기능 없는 지정 명령으로
빌드했다. 실행 파일·설치 스크립트·설치 EXE의 Authenticode 상태가 모두 `Valid`다.
서명자는 모두 `CN=Seizia, O=Seizia, L=Cheongju-si, S=North Chungcheong, C=KR`이고,
Microsoft 타임스탬프가 붙어 있다. 앱과 설치 EXE를 x64 `signtool verify /pa /v`로
별도 확인했다. Azure CLI 로그인만 사용했고 Azure 역할·프로필·앱 등록은 변경하지 않았다.

| 파일 | SHA-256 |
| --- | --- |
| NoteX.exe | `598946506B0CF0E5234B7A278C44F00ADA03E67DFA7DB32457CD9EE2576B7E12` |
| notex-0.1.14-windows-x64-setup.exe | `55D38E3CDD1D7E3104A5F2028DF23B44CE82A385FFD49ED77ADBCF15C11F308C` |

검증 결과:

- 비교 화면 실제 실행 19개: 라이트·다크, Myers·Patience·Histogram, 이동·수정·
  추가·삭제, 한글 인라인 바이트 경계, 편집 후 제거와 5,000줄 정렬 스크롤 통과.
- 서명된 실행 파일로 언어·실제 DLL 48개 및 Windows 셸·클립보드 18개 사례 통과.
  API 질의 `TOTAL 0`, 시작·열기·저장·복제·닫기·종료 알림과 MSVC 외부 ILexer5
  팩토리·메타데이터·양쪽 창·최종 인스턴스 해제(`shutdown live 0`)·재시작 통과.
- 서명 0.1.13→0.1.14 업데이트, 동일 버전 재설치, 설치 앱 함수 목록 CLI, 반복 제거,
  사용자 파일 보존 통과. 설치된 실행 파일의 SHA-256이 위 최종 제품과 일치한다.
- 변조·허용되지 않은 서명자·타임스탬프 누락 거부, 업데이트 신뢰 유지·버전 재사용
  거부·실패 시 쓰기 전 차단, 서명된 설치 EXE의 `--silent --help` 통과.

기존 사용자 NoteX 설치가 있어 설치 수명 검사는 개인 격리 폴더·전용 volatile HKCU
키와 바로가기를 사용했다. 설치 ZIP을 처리하는 실제 서명 설치 함수로 검증했고,
설치 EXE 자체는 비변경 진입점·서명·봉투/페이로드 무결성을 검증했다. 전역 등록을
대체하는 `native_setup_smoke.ps1` 실행과 기존 사용자 설치 교체는 하지 않았다.
공개 릴리스·업로드·메일 전송은 하지 않았다.
