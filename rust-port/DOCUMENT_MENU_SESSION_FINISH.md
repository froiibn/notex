# 7번 잔여 호환 작업 완료

> 아래는 당시의 검증 기록이다. 여기 나오는 C++ 시험 파일, 그것을 쓰던 스크립트와 기능
> `native-lexer-reference-tests`는 2026-12-15에 저장소에서 지웠다([CPP_REMOVAL_PLAN.md](CPP_REMOVAL_PLAN.md) 단계 7 결과).

2026-11-28, **NoteX 0.1.11 / Windows x64 MSVC 정적 런타임**.
구버전 이모지 세션 호환과 문서·파일 메뉴의 남은 조합 검증을 완료했다.
**UNC 실검증은 사용자 지시로 보류**한다. 로컬 경로·속성·인코딩·저장 실패·기본
세션 복구의 앞선 증거는 [0.1.10 기록](DOCUMENT_FILE_SESSION_COMPAT.md)에 유지한다.

## 구버전에서 이모지 세션 열기

1. **File → Save Session...**을 연다.
2. **Original 8.4.x XML compatibility (UTF-16 paths)**를 선택한다.
3. 파일명을 `session.xml`처럼 정하고 저장한 뒤 구버전 원본에서 가져온다.

구버전 8.4.6은 이모지 경로를 UTF-16 문자 참조 쌍으로 읽지만, 현재 원본은 UTF-8
XML 스칼라 참조를 사용한다. 이를 자동 추측하거나 기본 형식을 바꾸지 않고 저장창에
명시적인 선택을 추가했다. 구버전 옵션은 기본적으로 꺼져 있으며 그 저장에만 적용된다.
선택하면 파일 확장자와 관계없이 XML을 기록하므로 `.xml` 이름을 권장한다.
최신 원본이나 표준 XML 도구에서는 옵션을 끈 기본 형식을 사용한다.
NoteX 자체는 두 형식을 모두 가져온다. 자동 복구 미러와 기존 플러그인 API의 기본
내보내기는 현재 형식을 유지한다.

실제 설치 원본 **8.4.6.0**을 별도 검사 디렉터리에 복사하여 다음을 검증했다.

- 한글·이모지·공백·`&`가 있는 경로의 깨끗한 문서와 수정 중 문서 모두 다시 열림.
- 두 창의 정확한 내용, 공유 Scintilla 문서 포인터와 버퍼 ID, 북마크 복원.
- 원본 디스크 파일의 바이트 보존과 NoteX의 두 형식 재가져오기.
- 기본 형식은 현재 vendored 원본 파서의 실제 UTF-8 설정과 Win32 경로 변환 통과.
- 단위 검사에서 원본 파일, 수정 내용·NUL·이모지, 복제 창, 잠긴 내보내기 대상 보존.

구버전 원본은 가져온 복구 백업을 소모할 수 있다. 원본 시작 복구 비교에는 별도
백업 복사본을 주며, 메뉴 재가져오기 검사는 소모되지 않은 내보내기 파일을 사용한다.
사용자의 실제 원본 앱·프로필·열린 문서는 변경하지 않았다.

## 재로딩 수정

수정 중인 문서에서 **Reload from Disk**를 실행했을 때 NoteX는 저장 확인창을
재사용하여 ‘예’가 현재 수정 내용을 디스크에 저장하고 있었다. 원본처럼 재로딩을
확인하는 별도 Yes/No 창을 사용하도록 수정했다. ‘예’는 저장하지 않고 디스크에서
다시 읽으며, ‘아니요’ 또는 취소는 수정 내용·Undo를 유지한다. 복구된 pending-save
문서도 확인 대상에 포함한다. NoteX는 안전한 기본 선택으로 No를 사용한다.
동일 문서를 양쪽 창에 둔 상태의 승인·거절·취소를 원본과 각각 비교했다.

## Windows x64 검증 결과

지정된 명령으로 로컬 릴리스 빌드가 성공했다.

```powershell
cargo build --locked --release --manifest-path rust-port/Cargo.toml
```

앱 단위 검사 **230개 통과, 1개 ignored**. ignored는 앞서 실제 사용자 UAC로
검증한 1 GiB 초과 검사의 반복 제외다. 이번 변경으로 무시한 실패는 없다.
기존 빌드 경고 43개는 10번 품질 검증에 유지한다.

파일 메뉴의 **60개 조합**은 NoteX 57개와 원본 재로딩 대조 3개다. 추가 세션
가져오기와 현재 원본 XML 파서 검사는 각 사례에 포함된 후속 검증이다.

| 명령군 | 조합 수 | 확인 내용 |
| --- | ---: | --- |
| 세션 | 5 | 기본·구버전 형식 × 깨끗함·수정 중, 실제 Load Session 메뉴 |
| 새 파일·열기 | 3 | 새 문서 후 복귀, 실제 파일 선택창 승인·취소 |
| 다른 이름 저장·복사 | 10 | 승인·취소, 기존 대상 덮어쓰기 승인·거절, 현재 파일과 같은 경로 |
| 저장 | 4 | 일반 저장·잠금 실패·읽기 전용·여러 문서 Save All |
| 닫기·종료 | 14 | 수정 문서 저장·버리기·취소, 나머지·변경 없음·고정 제외·위·아래·전체 취소, 정상 종료와 shutdown 알림 |
| 이름 변경 | 5 | 새 경로·대소문자 변경·취소·덮어쓰기 승인·거절, 수정 문서·복제 창·Undo 유지 |
| 휴지통 | 2 | 취소·실제 이동, 해당 검사 파일만 휴지통에서 복원하여 저장 바이트 확인 |
| 최근 파일 | 2 | 모두 열기·닫힌 탭 다시 열기·목록 비우기·없는 파일 처리·JSON 지속성 |
| 재로딩 | 6 | NoteX와 원본 각각 승인·거절·취소, 디스크 바이트·공유 문서·Undo |
| 인쇄 | 9 | 전체·페이지 범위·선택 영역의 출력·취소, 즉시 인쇄, 페이지 설정 승인·취소 |

인쇄는 실제 **Microsoft Print to PDF** 드라이버로 출력했다. 기본 프린터가 이
장치인지 검사한 후 진행했으며, 물리 프린터로 전송하지 않았다. Windows 11은
인쇄창을 `explorer.exe`에서 표시하므로 시스템 창은 computer-use `@oai/sky`로
조작했다. 앱 안의 검사 전용 DLL과 별도로 실제 OS 대화상자를 거쳤다.

| 출력 | 실제 PDF 페이지 수 |
| --- | ---: |
| 전체 182줄 문서 | 5 |
| 두 번째 페이지 지정 | 1 |
| 선택한 6바이트 | 1 |
| 즉시 인쇄 | 5 |

`pdfinfo`로 PDF 구조와 페이지 수를 확인했다. 취소 때 출력 파일이 없고 원문·선택·
Undo가 유지되는지도 확인했다. 프린터 전역 설정·보안 설정은 변경하지 않았다.
실물 프린터·다중 DPI·ARM64 장치 검증은 기존 9번 실환경 범위에 유지한다.
ARM64 릴리스 구성은 유지하고 x86 빌드·패키징·검증은 하지 않았다.

## 검사 파일과 재현

산출물: `target/verification/document-menu-session-x64/`.

- `tests.log`, `build.log`: 최종 소스의 앱 단위 검사와 지정 릴리스 빌드.
- `file-menu-acceptance.json`, `menu.log`: 60개 조합과 원본 세션 가져오기·PDF 결과.
- `core/differential.json`: 서명 후 재실행한 기본 문서·저장·인코딩·세션 비교.
  18개 중 17개가 완전 일치하며 나머지는 기존 ASCII+NUL의 ANSI/UTF-8 감지 정책 차이다.
  기본 현재 XML 형식의 구버전 이모지 차이는 구버전 내보내기 옵션과 구분하여 기록한다.
- `package-acceptance.json`, `acceptance.json`: 설치 수명 주기와 최종 산출물 해시.

검사한 ASCII+NUL 입력의 저장 바이트와 Undo는 같다. 이후 비 ASCII 문자를 추가할 때
저장 인코딩의 의미가 다를 수 있으며, 명시적 코드페이지·BOM 설정을 우선한다.
이 기존 정책 차이를 새로운 미구현 항목으로 되돌리지는 않는다.
ADS 직접 저장 거부와 기존 64 MiB 복구 한도도 이전 정책대로 유지한다.

MSVC x64로 `tests/file_menu_probe.cxx`를 기존 `tests/native_encoding_plugin.def`와
함께 빌드하여 검사 루트의 `FileMenuProbe.dll`에 둔다. 원본 복사본과
`DocumentProbe.dll`, 현재 파서 검사 EXE는 0.1.10 검사 루트를 재사용한다.

```powershell
python rust-port/tests/file_menu_acceptance.py --root rust-port/target/verification/document-menu-session-x64 --reference-root rust-port/target/verification/document-file-session-x64 --notex rust-port/target/release/NoteX.exe
```

Windows 11에서는 `WAIT_SYSTEM_PRINT`가 표시되면 실제 시스템 인쇄창에서 승인·취소하고,
범위 검사에는 페이지 `2`를 지정한다. 그 밖의 검사 전용 대화상자는 DLL이 처리한다.
`tests/restore_private_recycle.ps1`은 정확한 새 검사 경로의 파일만 복원한다.
서명 후에는 Cargo 재빌드를 수행하지 않았다.

## 서명 설치파일

앱·설치 스크립트·설치 EXE의 Seizia 서명과 Microsoft 타임스탬프를 검증했다.
격리된 사용자 설치 경로에서 0.1.10 → 0.1.11 업데이트·재설치·설치 앱 CLI 실행·
반복 제거·사용자 추가 파일 보존을 검증했다. 공개 업로드나 메일 발송은 하지 않았다.

```text
target/dist/azure/notex-release-6dee9237418f4d258da5517ed75f986e/notex-0.1.11-windows-x64-setup.exe
App SHA256:   3D58FE0D1801B58C9C16B42744314C3A418A2FDE7F7A914D591418333675F53F
Setup SHA256: AE02768DF67372BD353669238C08607EA700129F69CBFEEE8B4037AF3F0838F3
Signer: CN=Seizia, O=Seizia, L=Cheongju-si, S=North Chungcheong, C=KR
```

제품 수정: `src/app.rs`, `src/session_xml.rs`, `src/file_dialog_settings.rs`,
`src/file_dialog_native.rs`와 버전 파일. 검사 도구와 호환·잔여 문서를 추가·갱신했다.
`scintilla/`와 `lexilla/`는 수정하지 않았다.
