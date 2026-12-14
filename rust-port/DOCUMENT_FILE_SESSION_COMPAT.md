# 문서·파일·세션 호환 검증

> 아래는 당시의 검증 기록이다. 여기 나오는 C++ 시험 파일, 그것을 쓰던 스크립트와 기능
> `native-lexer-reference-tests`는 2026-12-15에 저장소에서 지웠다([CPP_REMOVAL_PLAN.md](CPP_REMOVAL_PLAN.md) 단계 7 결과).

**이 문서는 0.1.10 체크포인트 기록이다.** 구버전 이모지 세션과 파일 메뉴 잔여는
0.1.11에서 완료했다. 최신 상태·설치파일은 [7번 완료 기록](DOCUMENT_MENU_SESSION_FINISH.md)을
우선한다. UNC 실검증은 사용자 지시로 계속 보류한다.

기준: 2026-11-28, NoteX 0.1.10, Windows x64 MSVC 정적 런타임.
잔여 목록 7번 중 특수 로컬 경로, 파일 속성, 인코딩, 저장 실패와 세션 복구를
보완했다. UNC 실검증은 승인된 공유 폴더가 없어 수행하지 않았다.
ARM64 릴리스 구성은 유지하며 이번에 ARM64나 x86을 실행하지 않았다.

## 수정한 동작

- 명시적으로 디코딩된 CP949·CP1252·기타 코드페이지 문서의
  `NPPM_GETBUFFERENCODING`을 원본의 Unicode 모드 4와 일치시켰다.
  일반 ANSI 모드 0과 실제 저장 코드페이지는 구분한다.
- 이름 있는 세션의 텍스트 복구 백업은 문서 인코딩으로 기록한다.
  UTF-8 무 BOM 문서에 불필요한 BOM을 추가하지 않는다. 해당 코드페이지로
  표현할 수 없는 수정 내용은 UTF-8 BOM 백업으로 보존하고, NoteX의 다음 저장
  인코딩은 원래 값으로 유지한다. 관리형 복구 미러는 기존 UTF-8 전송 형식을 유지한다.
- 수정 중인 동일 문서를 양쪽 창으로 내보낼 때 구버전 원본이 두 개의 별도
  버퍼로 열던 문제를 수정했다. 공개 백업 참조는 첫 창에 두고 두 번째 창에는
  NoteX 전용 복구 참조를 보존한다. 원본 파일이 나중에 삭제되어도 NoteX는
  수정 내용과 두 창을 가져올 수 있다.
- XML의 이모지 경로는 현재 원본 호스트의 UTF-8 파서가 읽는 표준 유니코드
  스칼라 참조를 유지한다. 구버전이 내보낸 UTF-16 문자 참조 쌍도 가져온다.
  구버전 8.4.6으로 이모지 경로를 다시 가져오는 제한은 아래에 명시한다.
- JSON 세션이 손상되거나 사라지면 소유 표시와 경로를 검증한 로컬 복구 미러를
  읽는다. 현재 미러 XML도 손상된 경우 직전 체크포인트를 시도한다. 읽는 과정에서
  손상된 원본을 덮어쓰지 않는다. 정상 JSON, 잠긴 JSON, 미지원 미래 버전과
  다른 소유자의 미러를 임의로 오래된 복구 데이터로 교체하지 않는다.
- 저장 관련 독립 검사에 공통 확인창의 테스트용 연결을 추가했다. 제품 UI나
  저장 트랜잭션은 우회하지 않는다.

## 검증 범위와 재현

검사 산출물은 `target/verification/document-file-session-x64/`에 있다.
실제 앱 비교는 사용자 프로필과 분리된 프로필 및 일반 C API 검사 DLL을 사용한다.
DLL은 GUI 스레드에서 편집·저장·복제·세션 API를 호출하고 결과를 파일로 기록한다.
실행 중이던 사용자의 원본 앱이나 문서는 종료하거나 변경하지 않는다.

비교 실행 파일은 설치된 원본 **8.4.6**을 검사 디렉터리에 복사한 것이다.
파일 버전 문자열은 `8.46`, 버전 구성 요소는 `8.4.6.0`이다. 프로젝트에 포함된
현재 원본 소스와 이 설치 버전은 구분한다. 추가로 현재 원본의 vendored pugixml
판독기를 실제 UTF-8 설정으로 컴파일하고 `Parameters.cpp`와 같은 Win32
UTF-8→UTF-16 변환을 적용해 양쪽 창의 이모지 경로 해석을 확인한다.

| 검사 | 범위 |
| --- | --- |
| 앱 단위 검사 | 세션 충돌·JSON 우선순위·미래 버전·잠금·직전 체크포인트·외부 소유 표시 거부, 백업 인코딩·원본 삭제 후 복구 포함 |
| 실제 로컬 파일시스템 | 한글·이모지·공백·기호, 260자 초과 경로, junction, 숨김·시스템·읽기 전용, 파일 잠금·실제 ACL 접근 거부, 인코딩 불가, 이름 변경·대상 교체 경합 |
| 저장 후 장애 주입 | 게시 후 메타데이터 조회 실패, 게시 후 다른 주체의 수정과 저장 영수증 |
| 인코딩 원본 비교 | 검출기 68,008개 입력, 61개 테이블 60,253개 값, 19개 f32 비율, 735개 별칭 |
| 실제 앱 원본 비교 | UTF-8·BOM·UTF-16 LE/BE·CP949·CP1251·NUL·혼합 EOL·빈 파일·파일 속성·잠금 실패·Save a Copy As·Save As, 양방향 XML·수정 중 복제 문서·손상 JSON 시작 복구 |

로컬 검사는 실제 Windows 파일 속성과 접근 제어를 사용한다. 실패 후 원본 바이트,
편집 내용·수정 상태·Undo와 대상 동일성을 확인한다. ADS 직접 저장은 의도적으로
거부하며 기본 스트림과 기존 명명 스트림이 모두 보존되는지 검사한다.

MSVC x64 환경을 설정한 64비트 PowerShell에서:

```powershell
cargo test --locked --release --manifest-path rust-port/Cargo.toml --bin NoteX -- --test-threads=1
pwsh -NoProfile -File rust-port/tests/document_path_compat.ps1
pwsh -NoProfile -File rust-port/tests/document_receipt_postcommit_fault.ps1 -Msvc
python rust-port/tests/encoding_detector_differential.py --msvc
cargo build --locked --release --manifest-path rust-port/Cargo.toml
```

실제 앱 비교 DLL은 `tests/document_compat_probe.cxx`와 기존
`tests/native_encoding_plugin.def`를 x64 MSVC로 빌드한다. 원본 복사본의
`plugins/DocumentProbe/DocumentProbe.dll`에 배치하고 검사 루트에도 둔다.
원본 복사본에는 `langs.model.xml`, `stylers.model.xml`, `doLocalConf.xml`이 필요하다.

```powershell
python rust-port/tests/document_compat_compare.py --root rust-port/target/verification/document-file-session-x64 --notex rust-port/target/release/NoteX.exe
```

비교 스크립트는 검사 소유 프로세스만 다룬다. 잠금 실패의 원본 오류창은 해당
검사 스레드에서 취소하고, 오래된 원본의 복구 시각 경고에는 다시 읽지 않는 선택을
한다. 이 선택은 로그의 `reload_prompt`에 기록한다. 현대 원본 파서가 음수
FILETIME 단어를 다르게 읽으므로 내보내기 시각을 전역적으로 음수로 바꾸지 않는다.

## 알려진 차이와 미검증 항목

- BOM과 지시문이 없는 ASCII+NUL 입력은 원본 8.4.6이 ANSI, NoteX가 UTF-8로
  판정한다. 이번 입력의 실제 읽기·저장 바이트와 Undo·수정 상태는 같지만,
  이후 비 ASCII 문자를 추가할 때 저장 인코딩의 의미가 다를 수 있다.
  메타데이터까지 동일하다고 보고하지 않는다. 비교 검사는 이 정확한 차이만
  별도 허용하며 다른 차이는 실패시킨다.
- UNC 공유 폴더는 사용자 답변이 **없음**이다. 네트워크 접근·재연결·서버 권한과
  UNC 링크의 셸 열기는 실검증하지 않았다. 로컬 검사 결과로 대체하지 않는다.
- 설치된 구버전 원본 8.4.6은 표준 XML 스칼라 참조의 이모지 경로를 다시 열지
  못한다. 반대로 구버전 전용 UTF-16 참조 쌍을 쓰면 현재 원본의 UTF-8 파서와
  Win32 경로 변환에서 경로가 손상된다. NoteX는 두 형식을 모두 가져오지만
  내보내기는 현재 원본에 맞는 표준 형식을 유지한다. 한글·기호 경로의 양방향
  비교와 별도로 이모지 경로 양방향 결과를 기록하며, 이 구버전 제한은 해결 완료로
  처리하지 않는다. NoteX 자체의 이모지 문서 열기·저장·복구는 통과했다.
- ADS 직접 저장 거부는 데이터 보호 정책이며 원본의 모든 스트림 동작과 동일하다는
  의미가 아니다. 세션에는 기존 64 MiB 제한이 유지된다.
- 이번 반복에서는 실제 1 GiB 초과 UAC 검사를 재실행하지 않았다. 해당 사용자 승인·취소와
  바이트·Undo 검증은 [1~3 기록](REMAINING_123.md)의 기존 증거를 유지한다.
- 파일 메뉴 전체 조합, 실제 프린터, 최소 Windows와 ARM64 실기 검증을 이번 결과로
  새로 완료 처리하지 않는다. 이전 개별 증거와 전체 환경 검증을 구분한다.

최종 검사 수와 서명 설치 산출물은 아래 실행 결과에 기록한다.

## 실행 결과

- 앱 단위 검사 **229개 통과, 1개 ignored**. 기존의 실제 1 GiB UAC 검사에 대한
  반복 실행 제외이며 새 실패를 무시한 것이 아니다.
- 실제 경로·속성·실패 저장 검사 **34개 통과**, 대용량 반복 1개는 명시적으로 제외.
- 저장 후 장애 주입 **2개 통과**.
- 인코딩 원본 비교 **68,008개 입력 통과**, 테이블·비율·별칭 불일치 없음.
- 실제 앱 핵심 비교 **18개 중 17개 완전 일치**, 1개는 위에 명시한 ASCII+NUL
  정책 차이. 알 수 없는 차이는 없으며 검사 스크립트는 추가 차이를 실패 처리한다.
- 이모지 경로 추가 비교: **원본 8.4.6 → NoteX 통과**, **NoteX → 원본 8.4.6 제한 확인**.
  현재 vendored 원본의 UTF-8 파서와 Win32 경로 변환은 NoteX 내보내기를 통과했다.
- 지정한 `cargo build --locked --release --manifest-path rust-port/Cargo.toml` 성공.
  기존 경고 43개는 이번 저장·복구 수정과 무관하며 10번 품질 검증 범위에 남긴다.
- `scintilla/`와 `lexilla/` 변경 없음.

## 서명 설치 산출물

실행 파일은 `target/release/NoteX.exe`, 설치파일은 다음 경로다.

```text
target/dist/azure/notex-release-ad325d5275df4c0b87e484f21161bf5d/notex-0.1.10-windows-x64-setup.exe
```

앱·설치 스크립트·설치 EXE 모두 `signtool verify /pa /v`와 Seizia 서명자·Microsoft
타임스탬프 검증을 통과했다. 공개 업로드나 메일 발송은 하지 않았다.

```text
Signer: CN=Seizia, O=Seizia, L=Cheongju-si, S=North Chungcheong, C=KR
App SHA256:   0B63861E9B0D087821058EA688903392FA83560265818C7696D711B2BA42A368
Setup SHA256: 33CC50E3D164B364922B8D07A0F4C52E1CF6772E362EE0BDBCCB7E569A19B90B
```

격리된 사용자 설치 경로에서 이전 서명 제품 0.1.9 설치 → 0.1.10 업데이트 →
재설치 → 설치된 앱의 함수 목록 CLI 내보내기 → 반복 제거를 통과했다. 설치된 앱이
서명된 정식 빌드와 동일한 SHA256인지 확인했고 사용자 추가 파일도 보존했다.
실제 setup EXE의 `--silent --help`도 통과했다. 사용 중인 전역 설치를 제거한 검사가 아니다.
서명 후 실제 앱 비교를 다시 실행해 `differential.json`의 실행 파일 해시가 최종
서명 제품과 일치하는지 확인했다. 서명 후 Cargo 재빌드는 하지 않았다.

`target/verification/document-file-session-x64/acceptance.json`은 검사 수·알려진
차이·서명·패키지 경로를, `package-acceptance.json`은 설치 수명 주기 결과를 보존한다.
재현용 검사 소스는 `tests/document_path_compat.rs`, `tests/document_path_compat.ps1`,
`tests/document_compat_probe.cxx`, `tests/document_compat_compare.py`,
`tests/session_xml_reference.cxx`다. 제품 수정은 문서 인코딩 조회와 세션 읽기·내보내기에 한정했다.
