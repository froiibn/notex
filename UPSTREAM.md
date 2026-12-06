# External build inputs and source availability

This repository contains the notex port, adapters, tests, assets and packaging.
The full upstream source tree and upstream Git commit history are not included.
Existing copyright and license notices in derivative code remain intact.

The current build still reads original headers, ABI definitions, source templates,
Unicode/encoding tables, localization and configuration data. It is not independent
of those inputs and is not a C++-free build. To prepare the exact input version:

```powershell
./scripts/prepare-source.ps1
cargo build --locked --release --manifest-path rust-port/Cargo.toml
```

The script downloads the public archive pinned in
[`scripts/upstream-source.json`](scripts/upstream-source.json), verifies its SHA-256
before extracting, and prepares only `PowerEditor/`, `scintilla/`, `lexilla/` and
`boostregex/`. These directories are ignored by Git; no upstream commit history is
downloaded. Existing differing files are rejected rather than overwritten. Run
the script in a fresh clone, not over a locally modified original source tree.

For an offline build, download the same archive separately and pass
`./scripts/prepare-source.ps1 -ArchivePath '<archive.zip>'`. The same hash check applies.

## Complete source for the 0.1.14 distribution

Use this repository's `notex-v0.1.14` source snapshot together with the exact
[upstream source archive](https://codeload.github.com/notepad-plus-plus/notepad-plus-plus/zip/d87f8bd8db9baebbfd38b580eb22c7eb05cd2b7e)
from [revision d87f8bd8db9baebbfd38b580eb22c7eb05cd2b7e](https://github.com/notepad-plus-plus/notepad-plus-plus/tree/d87f8bd8db9baebbfd38b580eb22c7eb05cd2b7e).
The public archive SHA-256 is
`405bf4335019a1bbfc2006acce9578f95b3abc3a419ad08ff87fc8c8c8389361`.
Both downloads are available without charge. The archive contains all four external
input directories and their original licenses; the notex source includes build and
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
