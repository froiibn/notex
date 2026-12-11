# Contributing to notex

notex supports Windows x64 and ARM64. Use x64 for local validation and skip x86.
Read AGENTS.md and rust-port/README.md before changing code. Prepare the pinned
external build inputs with scripts/prepare-source.ps1 in a fresh clone.
Inputs are stored outside the checkout in `../notex-upstream/<revision>/`;
`NOTEX_UPSTREAM_DIR` can select a different absolute external root. See UPSTREAM.md.

Keep changes focused on behavior, data integrity and compatibility. Preserve
existing copyright and license notices. Do not edit the external Scintilla or
Lexilla input trees. GNU external lexer DLL loading is intentionally unsupported.

Report issues at https://github.com/froiibn/notex/issues. Pull requests must link an
issue using fix #NNNNN, include relevant local validation and pass required CI.
Use the PR template and manually check its confirmation box. Disclose AI assistance,
including the model where known. Do not commit credentials, build outputs or
external input trees.
