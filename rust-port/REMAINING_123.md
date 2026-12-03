# 잔여 1~3번 구현 및 검증

기준: 2026-11-27, Windows x64, notex 0.1.8.
현재 상태: **1~3번 구현과 Windows x64 검증 완료**.
후속 사용자 결정(2026-11-27)으로 4번 GNU 외부 렉서는 미지원·범위 제외했다.
나머지 5~10번 6개 묶음은 [잔여 목록](REMAINING.md)에서 계속 관리한다.
당시 검증 JSON의 잔여 번호는 이 후속 정책 결정 이전의 기록이다.

## 1. 관리자 권한 대용량 저장

- 인코딩 결과를 하나의 큰 패킷으로 복제하던 경로를 8 MiB 청크 전달로 변경했다.
  부모가 모든 쓰기 가능한 뷰를 해제한 뒤, 실제 부모 실행 파일을 검증한 도우미가
  읽기 전용 청크를 기존 원자적 저장 트랜잭션으로 전달한다.
- 대상 파일의 승인 당시 동일성과 변경 상태, 취소·실패 시 문서·Undo 보존을 유지한다.
- GNU/MSVC에서 실제 `write_document` 한 번으로 536,875,009바이트 UTF-8을
  1,073,750,020바이트 UTF-16LE로 변환·전달·저장했다. SHA256은
  `A1A72CD22A63362423B25B966796933E06D21A95388B297593A216DA4A75984D`로 일치했다.
- 8 MiB는 매핑 뷰 크기다. 편집 문서와 인코딩 결과 전체의 불변 공유 저장소는
  출력 크기에 비례하므로 앱 전체 메모리가 8 MiB로 제한된다는 의미는 아니다.
- Seizia 서명 앱에서 사용자가 실제 UAC를 취소·승인한 검사도 통과했다.
  536,875,008바이트 원본에 한 글자를 추가해 1,073,750,020바이트 UTF-16LE를
  저장했으며 예상·실제 SHA256은
  `3DC94FCB40C8B305BC81EE063840AC8DEFE4226A3A8C5C657E35167A74219392`였다.
  앱 자체 제안 거절, UAC 취소, 양쪽 창의 문서 동일성·Undo·Redo·저장점을 확인했다.
  근거는 `target/verification/remaining-123/elevated-large-gui-08.json`이다.
  이후 빌드의 설정·표시 갱신 변경과 저장 핵심 소스 해시를 구분해 기록한다.

## 2. 환경설정과 스타일

- 원본 Preferences 23페이지와 File Association을 포함한 24페이지,
  정적 인터랙티브 제어 285개를 [PREFERENCES_INVENTORY.json](PREFERENCES_INVENTORY.json)에
  기존 기능 대응·새 구현·외부 의존·해당 없음으로 구분했다.
- 209개 형식 지정 설정·작업 연결을 추가했다. 렌더링, 검색·강조, 인쇄,
  들여쓰기, 비인쇄 문자, 대화상자 글꼴, 미리보기, 최근 파일 메뉴 위치,
  파일 연결, 설정 폴더 이동과 기존 XML 가져오기를 실제 소비 코드에 연결했다.
- 원본의 자동 업데이트 일정 설정은 저장하되 공식 서버 연결은 기존 5번의
  외부 의존 사항이다. 기존 2 GiB 경고는 스트리밍 구현에 해당 경고 자체가 없다.
- 부모 환경설정 취소는 중첩 편집을 저장하지 않는다. 여러 설정 파일 저장은
  동일성 영수증을 사용해 실패 시 되돌리며 다른 프로세스의 대체 파일을 보존한다.
  파일 게시 후 메타데이터 조회 실패와 같은 객체의 외부 변경도 별도 주입 검사했다.
- 스타일 설정은 기본 키워드·확장자, 설명, 설치 글꼴, 사용자 테마, 투명도,
  전역 덮어쓰기 도움말과 환경설정 이동을 제공한다. 양쪽 창의 실시간 적용,
  취소·저장 실패 복원, 텍스트·Undo 보존, 재시작 후 확장자 인식을 검증했다.
- 실제 앱에서 한국어 스타일 번역과 아랍어 RTL 검증이 통과했다.

## 3. 내장 패널과 작업 공간

- 작업 공간, 문서 목록, 함수 목록, Markdown, 문서 맵, 클립보드,
  문자 패널, 프로젝트 1~3의 10개 패널을 세 영역의 탭 그룹으로 구성했다.
- 이동·순서·선택·닫기와 재시작 상태를 저장하고 각 컨트롤의 HWND 부모를 유지한다.
  저장된 패널 상태를 오래된 세션 복원이 덮어쓰지 않는다.
- 세션 없이 실행할 때 사용자가 선택한 패널 종류만 복원하고 원래 저장된
  열림·선택 상태는 유지한다. 플러그인의 별도 도킹 구조도 유지한다.
- 작업 공간에 가상 그룹과 파일 참조, 이름·참조 경로 변경, 논리 삭제,
  드래그 이동, 순환 방지와 취소를 구현했다. 실제 파일 이름·내용은 바꾸지 않는다.
- 폴더 링크 옵션과 프로젝트 파일 확장자 설정을 연결했다. 링크는 제한된 깊이와
  로컬 대상·상위 디렉터리 순환 검사를 적용한다.

## 검증 기록

- MSVC x64 앱 단위 검사: 223개 통과, 수동 대용량 검사 1개 제외.
- GNU/MSVC: 저장 영수증 각 6개, 게시 후 장애·변경 주입 각 2개,
  인쇄/GDI 각 8개, 최근 메뉴 소유권·모드 전환 각 4개 통과.
- 패널·작업 공간 모델 각 18개와 실제 junction 파일 시스템 검사 각 2개 통과.
- 실제 스타일 앱 검사: `target/verification/remaining-123/style-gui-07.json`.
  최종 11 빌드는 영어·아랍어 환경설정 전체 검사와 실제 Ctrl+더블클릭,
  입력 제한, 글꼴 전환, 팔레트 초기화, 외부 대체 파일 보존까지 통과했다.
  두 설정 창을 네 번 왕복해도 문서 포인터·전체 바이트·길이·Undo 작업 수·
  현재/저장 위치·Undo/Redo 가능 상태가 바뀌지 않았다.
- 최종 GUI 근거: `target/verification/preferences-functional/`의
  `gui-english-e19417abaf044052a5bebb02dcd2a93e/evidence.json`,
  `gui-arabic-44d0b61dcb0944349ab28b5a372e32ee/evidence.json`.
- 서명된 09 앱의 패널·가상 작업 공간, 세션 없는 패널 유지, 실제 junction 옵션
  세 GUI 검사도 통과했다. 각각 `target/verification/remaining-123/`의
  `native_builtin_workspace_smoke-09b.log`, `native_builtin_retention_smoke-09b.log`,
  `native_workspace_links_smoke-09.log`에 기록했다. 테스트 좌표계는 대상의 실제
  DPI 좌표계와 일치시켰고, 드래그는 실제 마우스 누름·해제를 사용했다.
- 최종 11 빌드에서 패널·작업 공간 세 검사도 다시 통과했다.
  `target/verification/remaining-123/native_builtin_workspace_smoke-11.log`,
  `native_builtin_retention_smoke-11.log`, `native_workspace_links_smoke-11.log`가
  최신 근거다. 연속 F2와 삭제 취소·수락 후 트리 초점 복원도 포함한다.
- 앱 단위 최종 기록: `target/verification/remaining-123/app-tests-11.log`.
  제외한 자원 집약 대용량 단위 사례는 별도 GNU/MSVC 도우미 검사와 실제 UAC
  GUI 검사로 검증했으며, 미검증 상태를 통과로 바꾼 것이 아니다.

## 최종 설치파일

- [notex 0.1.8 Windows x64 설치파일](target/dist/azure/notex-release-8376975dc21a4257a0ad3c28792ef4ff/notex-0.1.8-windows-x64-setup.exe)
- 설치 EXE SHA256: `815FBE2686325E075EA3F48E33A700C486F98045BBD17B2D982168BDA461497C`.
- 최종 앱 SHA256: `670141A1679D9AD7EA69A17772B73085B3E23EE05B1C0622FB364CD20B6DBA22`.
- 앱·설치 스크립트·설치 EXE 모두 기대한 Seizia 서명자와 Microsoft 타임스탬프로 검증했다.
- 격리 경로의 새 설치, 0.1.7 → 0.1.8 실제 버전 상승, 재설치, 설치 앱 실행,
  바로가기·내장 아이콘, 반복 제거와 사용자 파일 보존이 통과했다.
  무서명 다운그레이드·다른 게시자/프로필·변조 파일 거부도 확인했다.
- 근거: `target/verification/remaining-123/install-clean-11.log`,
  `install-upgrade-11b.log`, `package-11.log`, `final-acceptance.json`.

로컬 제품 빌드는 다음 경로만 사용한다. ARM64 릴리스 행렬은 유지하며 x86은 제외한다.

```powershell
cargo build --locked --release --manifest-path rust-port/Cargo.toml
rust-port/target/release/notex.exe
```

`scintilla/`와 `lexilla/` 원본은 변경하지 않았다. 공개 업로드·배포는 수행하지 않는다.
