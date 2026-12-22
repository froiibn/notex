# Windows 릴리스 서명

## GitHub CI 없이 로컬에서 자동 배포

저장소 루트에서 PowerShell **7.2 이상**, Windows **x64 MSVC** 환경으로 실행한다.
`scripts/deploy.ps1`은 준비 → Release Clippy → Release 전체 테스트(원본 비교 포함)
→ 정규 Release 빌드 → Seizia 서명·패키징 → 격리 설치·실행·재설치·제거 검증
→ GitHub 초안 업로드·SHA-256 대조 → 릴리스 공개를 한 번에 수행한다.
GitHub Actions 실행이나 성공 여부를 배포 조건으로 사용하지 않는다.
ARM64 구성은 유지하지만 이 로컬 명령은 x64만 빌드·배포한다.

사전 조건:

- `git`, `gh`, Azure CLI, x64 MSVC Rust/Clippy, Visual C++ 도구 및 Windows SDK,
  기존 Artifact Signing Client Tools가 설치돼 있어야 한다. 자동 도구 설치는 하지 않는다.
- 회사 계정의 `az login`과 `gh auth login`이 유효해야 한다. 인증이 만료되면 사용자가
  다시 로그인한다. 비밀·토큰·인증서 파일이나 GitHub 서명 자격 증명을 만들지 않는다.
- `Cargo.toml`의 숫자 버전과 `src/identity.rs`의 `RELEASE`(버전, 배포 날짜)를 올리고 릴리스 노트를 작성한 뒤 검토한 변경을 커밋·푸시한다.
  HEAD와 GitHub 기본 브랜치가 일치해야 한다. 원본 트리는 Git에 포함하지 않는다.
  원본 입력은 고정 ZIP 해시로 검증하며, 기존 UTF-8 파일과 레거시 렉서 비교 샘플은
  CRLF/LF 차이만 허용한다. 파일을 덮어쓰지 않는다.
- 정규 x64 산출물 경로를 유지하기 위해 Cargo 설정 파일의 `build.target` 및
  외부 config include는 거부한다. 호출 셸의 환경 변수는 실행 후 복원한다.
- 같은 `notex-v<버전>` 태그나 초안·공개 릴리스가 이미 있으면 시작 단계에서 거부한다.
  **기존 0.1.14를 덮어쓰지 않는다.** 자동 버전 변경·커밋·소스 푸시는 하지 않는다.
  기존 NoteX 릴리스보다 낮거나 같은 버전의 게시도 거부한다.

```powershell
# x64 Developer PowerShell에서 실행. 노트 파일은 실제 작성한 파일을 지정한다.
./scripts/deploy.ps1 -NotesFile ./release-notes.md -Prerelease

# 별도 MSVC 환경 스크립트를 사용하는 PC에서는 이 인자를 추가한다.
./scripts/deploy.ps1 -NotesFile ./release-notes.md -Prerelease `
  -MsvcEnvironmentScript '<로컬 x64 MSVC 환경 스크립트>'

# 인증·도구·소스·목적지만 검사한다. 빌드·서명·업로드는 하지 않는다.
./scripts/deploy.ps1 -CheckOnly

# 공개하지 않고 빌드·검증·서명·설치파일 생성까지 실행한다.
./scripts/deploy.ps1 -PackageOnly
```

`-Toolchain`은 설치된 `*-x86_64-pc-windows-msvc` 도구를 지정한다. 생략하면 설치된
MSVC stable 도구를 우선한다. `-DlibPath`는 실제 확인한 서명 DLL 경로,
`-UpstreamArchivePath`는 오프라인 원본 ZIP을 받는다. `-PreviousReleaseDirectory`에
이전 Azure 서명 패키지 폴더를 주면 실제 버전 상승 설치도 검사한다. 생략 시 같은 버전의
설치·재설치를 검사하므로 모든 구버전 업그레이드 조합을 검증한 것으로 해석하지 않는다.

기본 목적지는 `froiibn/notex`이고 `-Repository owner/repo`로 바꿀 수 있다.
기본 공개 유형은 정식 릴리스이므로 미리보기는 `-Prerelease`를 지정한다.
명령 실행은 해당 저장소에 서명 파일을 공개 게시한다는 승인이다.
기존 개별 서명·패키징 명령은 업로드하지 않는다.

단계가 실패하면 다음 단계로 넘어가지 않는다. 특히 업로드 오류·파일 해시 불일치는
공개 전 초안 상태로 남기며, 재시도 시 기존 초안을 자동 삭제하거나 덮어쓰지 않는다.
초안을 직접 확인해 정리한 뒤 재실행한다. 공개 요청의 응답이 유실되면 실제 공개됐을
수도 있으므로 먼저 GitHub 상태를 확인한다. Azure 403 재시도 정책은 기존대로 유지한다.

기록·공개용 파일은 `rust-port/target/deploy/run-*/`의 `deploy.log`, `assets/`,
성공 시 `result.json`에 남는다. 공개용 manifest는 개인 경로를 제거하고 소스 커밋과
고정 원본 다운로드 정보를 포함한다. 동시 로컬 배포는 잠금 파일로 차단하며,
명령이 끝나면 호출한 PowerShell의 환경 변수와 현재 경로를 복원한다.

이 명령은 릴리스 게시 자동화다. 설치된 앱의 자동 업데이트 기능은 별도 작업이다.

배포 스크립트 자체의 오프라인 실패·업로드 검증 테스트:

```powershell
./rust-port/tests/local_deploy.ps1
```

## 현재 프로젝트: 로컬 Seizia Azure Artifact Signing

회사 Azure 서명 프로필에 이 PC의 `az` 로그인으로 서명을 요청한다. 인증서 파일,
클라이언트 비밀, 토큰 파일을 만들지 않으며 GitHub CI나 Azure 설정을 변경하지 않는다.
공개 설정은 저장소 루트의 `metadata.json`, 실행 스크립트는 `scripts/sign.ps1`이다.

```powershell
# 필요한 경우 사용자 본인이 실행한다. 계정은 ceo@seizia.com.
az login --tenant a3c2eb5e-9c75-49fd-a8cc-00bd7acb2b88
# 서명 연결 도구가 없는 경우에만 설치한다.
winget install -e --id Microsoft.Azure.ArtifactSigningClientTools
# 저장소 루트에서 빌드 후 서명한다.
cargo build --locked --release --manifest-path rust-port/Cargo.toml
& ./scripts/sign.ps1 -CheckOnly
& ./scripts/sign.ps1
& ./scripts/sign.ps1 -VerifyOnly
```

스크립트는 `az account show`로 테넌트와 로그인 계정을 확인한다. PowerShell에서
`az`를 찾지 못하면 Machine+User PATH를 다시 읽는다. 인증은 Azure CLI만 사용하도록
다른 자격 증명을 `metadata.json`에서 제외한다. 지정된 SDK의 **x64** SignTool을
사용하며, 실제 설치된 `Azure.CodeSigning.Dlib.dll`을 검색하고 x64인지 검사한다.
필요하면 검색으로 확인한 경로를 `-DlibPath '<실제 DLL 경로>'`로 지정할 수 있다.

`scripts/sign.ps1`의 서명 대상은 이 프로젝트의 `rust-port/target/release/NoteX.exe` 하나로 제한한다.
다른 파일 경로를 받지 않으며, 연결 경로와 다른 제품의 실행 파일은 거부한다.
끝점 `https://krc.codesigning.azure.net/`, 계정 `seizia-signing`, 프로필
`seizia-public`을 사용한다. `/fd SHA256 /tr http://timestamp.acs.microsoft.com /td SHA256`
옵션을 항상 넣는다. HTTP 타임스탬프 주소는 Microsoft가 안내한 서비스 주소이며,
응답의 암호학적 서명은 Windows에서 검증한다. 3일짜리 서명 인증서는 타임스탬프가 필수다.

완료 시 `signtool verify /pa /v /all /tw`와 `Get-AuthenticodeSignature`로
Windows 신뢰, 내장 Authenticode 서명, 타임스탬프와 다음 서명자를 확인한다.

```text
CN=Seizia, O=Seizia, L=Cheongju-si, S=North Chungcheong, C=KR
```

공개 검증 결과와 최종 SHA-256은 실행 파일 옆 `notex-signature.json`에 기록한다.
이미 유효한 Seizia 서명이 있으면 재요청 없이 검증한다. 다시 빌드하면 서명이
덮어써지므로 **빌드 → 서명 → 패키징** 순서로 실행한다. 403이면 3분 기다린 후
한 번만 재시도하며, 계속 거절되면 중단한다. Azure 역할·프로필은 수정하지 않는다.
앱 단독 서명 명령은 설치 EXE나 기존 ZIP을 다시 만들지 않는다.
서명된 파일의 공개 릴리스·업로드는 별도 사용자 확인 후 진행한다.

### 로컬 Azure 서명 설치 패키지

```powershell
# 모든 코드 검증을 끝낸 뒤 실행한다. 새 프로젝트 산출물만 서명한다.
& ./rust-port/package-azure.ps1
# 검색으로 확인한 Dlib 경로를 지정해도 된다.
& ./rust-port/package-azure.ps1 -DlibPath '<실제 Azure.CodeSigning.Dlib.dll 경로>'
```

인증서 파일이나 저장소 개인 키 없이 같은 Azure CLI 인증으로 앱, 새로 생성한 설치
스크립트, 새로 빌드한 설치 EXE를 서명한다. 입력 실행 파일과 출력 경로를 임의로
지정하는 인자는 없으며 정규 `target/release/NoteX.exe`와 프로젝트 내부
`target/dist/azure/notex-release-*`만 사용한다. 업로드·메일·공개 릴리스를 실행하지 않는다.
포터블 ZIP·설치 ZIP, 체크섬, 서명 기록을 포함한 `RELEASE.json`을 함께 만든다.
실패 시 완성본 디렉터리를 생성하지 않고 제한된 임시 스테이지만 정리한다.

일별 인증서 갱신을 지원하기 위해 Azure 설치본은 인증서 DER 지문 대신 다음을
**모두** 확인한다. Windows Authenticode 신뢰와 내장 서명·타임스탬프, 고정된 Seizia
전체 Subject DN, Code Signing·Public Trust EKU, 등록된 프로필별 EKU,
Microsoft Identity Verification Root Certificate Authority 2020의 SHA-256이다.

```text
프로필 EKU: 1.3.6.1.4.1.311.97.619307756.814986404.2070029.662170539
루트 SHA-256: 5367F20C7ADE0E2BCA790915056D086B720C33C1FA2A2661ACF787E3292E1270
```

위 값은 승인된 로컬 Azure 요청으로 서명하고 검증한 기존 NoteX 실행 파일에서 확인한
공개 식별값이다. 수신 패키지에서 발급자 신뢰를 자동 등록하지 않는다. 이 정책은 설치
기록에 보존되며 호출자의 다른 지문으로 덮어쓸 수 없다. 프로필을 삭제·재생성하거나
Microsoft 루트가 교체될 때는 기존 신뢰로 인증한 정책 교체가 필요하다. Azure 설정을
자동 수정하지 않는다. 인증서 유효 기간이 끝나도 Windows의 서명 시점·타임스탬프
검증을 유지한다. 새 실행 파일로 업데이트할 때는 버전을 올려야 한다.

실제 격리 설치·재설치·실행·제거 및 변조 거부는 다음으로 검사한다. 사용자 설치와
분리된 임시 경로·레지스트리를 사용한다. 이전 서명 릴리스를 전달하면 실제 버전 상승도
검사한다.

```powershell
& ./rust-port/tests/azure_install_lifecycle.ps1 -ReleaseDirectory '<새 릴리스 폴더>' `
  -PreviousReleaseDirectory '<이전 서명 릴리스 폴더>'
```

아래의 기존 인증서 저장소용 Production 패키징과 CI는 별도 경로다.

참고: [Microsoft Artifact Signing의 SignTool 연결 및 Azure CLI 인증](https://learn.microsoft.com/en-us/azure/artifact-signing/how-to-signing-integrations),
[프로필별 EKU와 단기 인증서](https://learn.microsoft.com/en-us/azure/artifact-signing/concept-certificate-management).

## 기존 인증서 저장소 기반 릴리스 경로

개발 패키지와 정식 배포 패키지를 분리한다. 서명은 파일 무결성과 발급자 확인을 제공한다. Windows SmartScreen 평판이나 모든 보안 제품의 경고 해제를 보장하지 않는다.

## 빌드와 패키징 순서

1. `cargo build --locked --release --manifest-path rust-port/Cargo.toml`로 로컬 x64 실행 파일을 빌드하고 기능 검증을 마친다.
2. 검증된 `target/release/NoteX.exe`를 임시 릴리스 디렉터리로 복사한다. 원본 실행 파일은 변경하지 않는다.
3. 복사한 앱을 Authenticode SHA-256으로 서명하고 RFC 3161 SHA-256 타임스탬프를 붙인다.
4. 설치 스크립트 복사본에 서명 필수 정책과 승인된 인증서 SHA-256 목록을 넣고 서명한다.
5. 서명된 앱으로 포터블 ZIP을 만들고, 서명된 스크립트와 ZIP을 설치 EXE에 포함한다.
6. 정식 설치 EXE는 payload를 실행하기 전에 자신의 Authenticode 신뢰를 `WinVerifyTrust`로 검사한다. 별도의 무서명 PowerShell 중계 스크립트는 실행하지 않는다.
7. 설치 EXE도 서명·타임스탬프 처리한다. 앱·스크립트·설치 EXE의 신뢰 체인, 내장 서명, 발급자 고정값, 타임스탬프와 패키지 내 바이트를 검증한다.
8. 모든 검증이 끝나면 완성된 디렉터리를 한 번에 공개 위치로 이동한다. 실패한 임시 산출물은 배포 디렉터리로 공개하지 않는다.

## 로컬 명령

개발 패키지는 인증서를 요구하지 않으며 `RELEASE.json`에 `Development`, `SignatureRequired: false`로 기록한다.

```powershell
& rust-port/package-release.ps1 -Mode Development
```

정식 배포는 먼저 회사/개인 발급자 명의의 **Windows에서 신뢰되는 Code Signing 인증서**와 실제 사용 가능한 개인 키를 준비해야 한다. 아래 값은 예시 자리표시자이며 실제 인증서나 비밀 키를 저장하지 않는다.

```powershell
& rust-port/package-release.ps1 -Mode Production `
  -CertificateThumbprint '<Windows 인증서 저장소의 40자리 지문>' `
  -CertificateStore CurrentUser `
  -TimestampServer 'https://<인증서 공급자의 RFC3161 서버>' `
  -TrustedPublisherSha256 '<인증서 DER의 SHA-256 64자리>'
```

`-TrustedPublisherSha256`를 생략하면 명시적으로 선택한 로컬 서명 인증서의 SHA-256을 초기 발급자로 사용한다. 저장소 선택용 40자리 지문과 배포 신뢰 정책용 SHA-256은 서로 다르다. 발급자 이름 문자열이나 수신 파일에 들어 있는 인증서에서 새로운 신뢰를 자동으로 만들지 않는다.

개인 키는 Windows 인증서 저장소에 연결된 키 공급자/KSP·하드웨어 장치 등에 남긴다. 스크립트에는 PFX 경로·비밀번호 인자가 없으며, 저장소·로그·메일·릴리스 아카이브에 개인 키를 넣지 않는다. 서명 도구가 필요하면 Windows SDK의 SignTool을 x64 또는 ARM64 호스트용으로 찾는다.

기본 출력은 `target/dist/development/` 또는 `target/dist/production/` 아래의 고유 `notex-release-*` 디렉터리다. 각 디렉터리에는 설치 EXE, 포터블 ZIP, 설치 ZIP, 정확한 앱/설치 스크립트, `SHA256SUMS.txt`, `RELEASE.json`이 들어 있다. 체크섬과 JSON은 감사·전송 오류 확인 자료이며, 단독으로 발급자를 인증하는 서명된 업데이트 목록은 아니다.

## 설치와 업데이트 신뢰

- 정식 스크립트에는 서명 필수 설정과 승인된 인증서 지문이 서명 전에 포함된다. 설치 기록에도 이 정책을 저장한다.
- 기존 서명 설치본의 업데이트에서는 **기존에 저장된 인증서 목록**으로 새 설치 스크립트와 앱을 검증한다. 호출자가 전달한 다른 지문으로 이를 덮어쓸 수 없다.
- 무서명 개발 설치 프로그램으로 정식 설치본을 업데이트할 수 없다. 서명된 설치 기록의 필수 값이 없거나 잘못되어도 거부한다.
- 같은 버전에서 다른 실행 파일 해시로 바꾸는 서명 업데이트를 거부한다. 동일 패키지 재설치는 허용한다. 실행 파일이 바뀌는 정식 릴리스는 버전을 올린다.
- 인증서 교체는 기존 승인 키로 서명한 릴리스에 현재 키와 차기 키의 지문을 함께 넣어 먼저 배포한다. 그다음 릴리스부터 차기 키로 서명한다. 활성 발급자를 새 정책에서 빠뜨리면 거부한다.
- 이 단계는 사용자 실행 방식의 서명 설치·업데이트 경로다. 자동 다운로드, 서명된 원격 버전 목록, 배포 서버와 자동 업데이트 UI는 아직 구현하지 않았다.
- 이미 설치 기록을 직접 바꿀 수 있는 로컬 사용자/관리자나 손상된 운영체제까지 방어하는 별도 보안 경계는 아니다.

## CI 운영 준비

기존 `notex.yml`은 개발/호환성 검증을 유지한다. `notex-signed-release.yml`은 `notex-v*` 태그에서 수동으로 실행하며, 호스팅된 x64/ARM64 빌드·테스트와 전용 x64 서명 러너를 분리한다. 두 워크플로는 x86을 추가하지 않는다.

실제 활성화 전에 다음 외부 구성이 필요하다.

- `notex-v*` 태그 보호 규칙과 승인된 담당자만 사용할 수 있는 `notex-release` 환경
- `[self-hosted, Windows, X64, notex-signing]` 전용 러너, Windows SDK, Rust MSVC 호스트 도구와 해당 x64/ARM64 타깃 표준 라이브러리·링커
- 서명 서비스 계정이 사용할 수 있는 LocalMachine/My 인증서와 키 공급자
- 환경 변수 `NOTEX_CERTIFICATE_THUMBPRINT`, `NOTEX_PUBLISHER_SHA256`(쉼표로 구분), `NOTEX_TIMESTAMP_SERVER`

위 변수는 인증서의 공개 식별값과 서버 주소다. 개인 키 파일이나 비밀번호를 변수에 넣지 않는다. 이 인증서 저장소 기반 CI는 구성·실행하지 않았다. 로컬 Azure 서명을 마친 앱과 전체 Production 설치 패키지 생성은 별도 상태로 관리한다.

## 검증

```powershell
& rust-port/tests/azure_signing_policy.ps1
& rust-port/tests/signing_policy.ps1
& rust-port/tests/signed_install_policy.ps1 -PortableArchive '<검증된 개발 포터블 ZIP>'
```

`azure_signing_policy.ps1`은 승인된 설정·대상 경로를 확인하고 다른 프로필, 다른 인증 방식,
외부 실행 파일과 junction 경로를 거부하는지 검사한다. 서명 요청 없이 실행된다.

`signing_policy.ps1`은 실제 Microsoft 서명 PE를 사용해 신뢰·지문·타임스탬프를 확인하고, 잘못된 발급자·변조·무서명·타임스탬프 누락을 거부하는지 확인한다. 네이티브 `WinVerifyTrust`의 정상/변조 검사와 무서명 정식 설치 EXE의 실행 거부도 확인한다. 테스트 CA를 Windows 신뢰 저장소에 추가하지 않는다.

`signed_install_policy.ps1`은 서명 관측 결과만 주입해 설치 정책 저장, 무서명 다운그레이드 차단, 키 교체, 호출자 지문 덮어쓰기 차단, 같은 버전 교체 차단과 제거를 검증한다. 이 검사는 실제 배포 인증서로 서명한 전체 설치·업데이트 검증을 대신하지 않는다. 정식 설치 패키지는 별도 전체 경로 검증이 필요하다.

Microsoft 기준: [SignTool](https://learn.microsoft.com/en-us/dotnet/framework/tools/signtool-exe), [Authenticode 타임스탬프](https://learn.microsoft.com/en-us/windows/win32/seccrypto/time-stamping-authenticode-signatures), [WinVerifyTrust](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/nf-wintrust-winverifytrust).
