# AGENTS.md

## Before making changes

- Read [Contribution Rules](CONTRIBUTING.md) and follow its requirements.
- Check the relevant documentation and existing code patterns before editing.
- Keep changes focused and small, avoid unrelated refactoring or formatting.

## Project constraints

- Keep the public repository limited to NoteX sources. Do not stage the full upstream trees or import their Git history or contributor lists. Preserve required copyright and license notices. `scripts/prepare-source.ps1` prepares pinned external build inputs in a fresh clone; see `UPSTREAM.md`.

- Do not modify `scintilla/` or `lexilla/`.
- Keep original inputs outside the checkout in `../notex-upstream/<pinned revision>/`
  (or absolute `NOTEX_UPSTREAM_DIR`). Do not recreate upstream directories or source
  junctions inside NoteX. See `UPSTREAM.md` for the shared path resolvers.
- Do not submit refactoring-only or typo-fix-only changes. They will be rejected.
- Support Windows only, do not add support for other platforms.
- Support 64-bit Windows only. Use x64 for local validation and keep ARM64 in the 64-bit release matrix. Skip x86 builds, packages and validation.
- External lexer DLL compatibility is supported for MSVC builds only. GNU external lexer DLL loading is intentionally unsupported and excluded from remaining port work; do not implement or schedule it unless the user changes this policy. This does not exclude built-in Rust lexers or ordinary C API plugins.
- Use `cargo build --locked --release --manifest-path rust-port/Cargo.toml` for routine local x64 release builds. Use `rust-port/target/release/NoteX.exe` for local validation and any local release packages.
- Prioritize functional behavior, data integrity and compatibility during the Rust port. The UI will be replaced after the port, so defer visual styling, layout and menu presentation work. Make UI changes only when needed to expose or verify functionality.
- The user explicitly started remaining item 6 on 2026-11-27: standardize the entire app through shared component design rules. UI styling and layout work for this phase is authorized; preserve functional behavior and follow `rust-port/UI_DESIGN.md`.

## Validation

- Enable GitHub Actions on your fork.
- Submit a PR only after all required build workflows pass.
- Run the relevant build and test it locally before opening a PR.

## PR instructions

- Use [pull request template](.github/pull_request_template.md).
- Contributors must manually check the confirmation box in the PR template.
- Link every PR to an issue using `fix #NNNNN`.
- Disclose AI assistance, including the model. If possible also the prompt.
- Include AI agent as a co-author using a `Co-Authored-By` trailer.
- Contributors are encouraged to write their own PR descriptions.
- Comments and replies should be written by the contributors themselves.
