# NoteX

<img src="rust-port/assets/notex-icon-graffiti.png" width="128" alt="NoteX icon">

NoteX is a Windows text and code editor built in Rust, derived from the
Notepad++ source tree. Version **0.1.17** is a preview release for **Windows x64**.
ARM64 remains in the build matrix; physical ARM64 validation is pending.
32-bit Windows is not supported.

## Download

Get the Seizia-signed Windows x64 installer or portable ZIP from
[NoteX 0.1.17](https://github.com/froiibn/notex/releases/tag/notex-v0.1.17).
Release assets include SHA-256 checksums and a signature manifest. Windows
Authenticode signatures include Microsoft timestamps. SmartScreen reputation
may differ from signature validity.

## Features and status

- Multiple documents, split editing, sessions and file recovery.
- Search and replace, change tracking, and selectable file comparison algorithms.
- 142 built-in Rust lexer IDs, user-defined languages, function lists and completion.
- Markdown preview beside the editor, project panels and a shared component theme.
- A compatibility layer for supported plugin APIs. External lexer DLLs are supported
  by MSVC builds only; compatibility depends on the individual plugin and API.

This is an independent project, not an official Notepad++ release. The original
build inputs are downloaded separately at a pinned revision; the full upstream
tree and Git history are excluded from this repository. Required license and
copyright notices remain. See [external build inputs](UPSTREAM.md).
The editing engine is a Rust port of Scintilla: an x64 build compiles no C++. ARM64
keeps one small C++ file that stops C++ exceptions of plugins.

Local Windows 11 x64 validation covers builds, tests, signed packaging and private
install/update/uninstall workflows. Known limitations include slower regex search
and full-document lexing than the tested Notepad++ 8.9.9, and higher peak memory
following large-file edits. Idle memory is lower in those tests; this does not imply
better performance for every workload. See the measured results in
[LOCAL_FOLLOWUPS.md](rust-port/LOCAL_FOLLOWUPS.md) and the bounded compatibility
status in [REMAINING.md](rust-port/REMAINING.md) and [PARITY.md](rust-port/PARITY.md).
UNC and hardware-specific checks remain pending. No automatic update server is
configured; use release downloads for manual updates.

## Build on Windows

Install Rust for MSVC and Visual Studio C++ Build Tools with a Windows SDK.
From the repository root, build the local x64 release with:

```powershell
./scripts/prepare-source.ps1
cargo build --locked --release --manifest-path rust-port/Cargo.toml
./rust-port/target/release/NoteX.exe
```

See [rust-port/README.md](rust-port/README.md) for architecture, tests and packaging,
and [SIGNING.md](rust-port/SIGNING.md) for local Azure Artifact Signing. Signing
requires an authorized Azure CLI login; no signing credentials are distributed.
CI builds are unsigned and are separate from the signed release assets.

For local build, validation, Seizia signing, packaging and GitHub publication in
one command, run `./scripts/deploy.ps1 -NotesFile ./release-notes.md -Prerelease`
from an x64 MSVC developer PowerShell after committing and pushing a new version.
This does not depend on GitHub CI. Existing tags/releases are never overwritten.
See the [local deployment prerequisites and failure recovery](rust-port/SIGNING.md).

## License and contributions

The project is distributed under [GPL-3.0](LICENSE), with retained upstream and
third-party notices. Notepad++, Scintilla, Lexilla, Boost and Lucide attribution
remain with their respective sources and license files. See
[CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md) before contributing.

Development and this publication used AI assistance from OpenAI Codex (GPT-6),
under user direction. Local verification results and remaining limitations are
recorded in the linked project documents.
