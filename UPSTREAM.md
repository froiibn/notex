# External build inputs and source availability

This repository contains the NoteX port, adapters, tests, assets and packaging.
The full upstream source tree and upstream Git commit history are not included.
Existing copyright and license notices in derivative code remain intact.

The build still reads original Unicode/encoding tables, the lexer catalogue, localization
and configuration data, so it is not independent of those inputs. For x64 it compiles no
C++; the original C++ is compiled only for the opt-in features `cpp-engine` and
`native-lexer-reference-tests`, which compare NoteX with it. The original trees live **outside this
checkout**, in a sibling `notex-upstream/<pinned revision>/` directory. For the local
`E:\NoteX` checkout this is `E:\notex-upstream\d87f8bd8db9baebbfd38b580eb22c7eb05cd2b7e`.
The checkout contains only the port, adapters, tests and project tooling; no source
junctions or upstream Git histories are needed. To prepare the exact input version:

```powershell
./scripts/prepare-source.ps1
cargo build --locked --release --manifest-path rust-port/Cargo.toml
```

The script downloads the public archive pinned in
[`scripts/upstream-source.json`](scripts/upstream-source.json), verifies its SHA-256
before extracting, and prepares only `PowerEditor/`, `scintilla/`, `lexilla/` and
`boostregex/` below the external root. Archive downloads are cached in its parent's
`.archives/` directory. No upstream commit history is downloaded. Existing differing
files are rejected rather than overwritten. The reserved root names remain ignored
in NoteX to prevent accidental reimport; preparation never recreates them here.

For a different external location, set the absolute path **before both preparation
and Cargo commands** (it must contain the four trees, and be outside the checkout):

```powershell
$env:NOTEX_UPSTREAM_DIR = 'E:\external-inputs\notex-pinned'
./scripts/prepare-source.ps1
cargo build --locked --release --manifest-path rust-port/Cargo.toml
```

`scripts/upstream-path.ps1`, `rust-port/upstream.rs` and the native Python fixture
helper use the same default and override. Cargo exports the resolved path for
embedded language data and native comparison fixtures. `rust-port/package-portable.ps1`
and `rust-port/verify-release.ps1` read the Scintilla, Lexilla, Boost and uchardet
license texts from the same location, so packaging needs the prepared inputs too. `prepare-source.ps1
-SourceRoot '<absolute external path>'` can prepare an explicit location without
changing the shell environment; also set `NOTEX_UPSTREAM_DIR` when building there.

For an offline build, download the same archive separately and pass
`./scripts/prepare-source.ps1 -ArchivePath '<archive.zip>'`. The same hash check applies.

## Complete source for the 0.1.17 distribution

Use this repository's `notex-v0.1.17` source snapshot together with the exact
[upstream source archive](https://codeload.github.com/notepad-plus-plus/notepad-plus-plus/zip/d87f8bd8db9baebbfd38b580eb22c7eb05cd2b7e)
from [revision d87f8bd8db9baebbfd38b580eb22c7eb05cd2b7e](https://github.com/notepad-plus-plus/notepad-plus-plus/tree/d87f8bd8db9baebbfd38b580eb22c7eb05cd2b7e).
The public archive SHA-256 is
`405bf4335019a1bbfc2006acce9578f95b3abc3a419ad08ff87fc8c8c8389361`.
Both downloads are available without charge. The archive contains all four external
input directories and their original licenses; the NoteX source includes build and
installation scripts. Cargo dependencies are pinned in `rust-port/Cargo.lock`.

Local deployment uses `prepare-source.ps1 -AllowGitLineEndings` to accept verified
UTF-8 inputs checked out with Windows CRLF instead of LF. Legacy reference samples
under `lexilla/test/examples/` also permit this exact byte transformation, including
non-UTF-8/NUL-bearing samples. No other content differences are accepted, and existing
files are never rewritten. The default preparation command retains byte-exact
verification of existing inputs.

Source availability and the GPL redistribution conditions continue to apply to the
binary distribution. Removing upstream commit history does not remove copyright,
notice, licensing or corresponding-source obligations. See [LICENSE](LICENSE).
