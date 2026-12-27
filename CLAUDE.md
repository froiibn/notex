# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Project rules and constraints live in AGENTS.md and apply in full:

@AGENTS.md

## Current phase

The port from Notepad++ is functionally complete (status ledger: `rust-port/REMAINING.md`).
On 2026-12-11 the user directed the next phase: settle the design standard first, then
bring every popup and the whole UI in line with it. UI styling and layout work is
therefore in scope. `rust-port/UI_DESIGN.md` is the standard (written in Korean);
update it when a rule changes rather than encoding a new rule only in code.
`rust-port/UI_STANDARDIZATION.md` is the acceptance record of the earlier 0.1.9 pass,
not a to-do list.

## Commands

All Cargo commands run from the repository root against `rust-port/Cargo.toml`.

```powershell
# Required before the first build of a clone or a git worktree: prepares the pinned
# external build inputs (original headers, Scintilla/Lexilla, language data). The build
# script fails without them. UPSTREAM.md says where they live and how to point at
# another location; follow it instead of assuming a path.
./scripts/prepare-source.ps1

# In a git worktree below the main checkout (for example .claude/worktrees/<name>),
# the default sibling location would resolve inside the main checkout, which
# AGENTS.md forbids. Point at the shared external inputs before preparing or building:
$env:NOTEX_UPSTREAM_DIR = '<absolute path of notex-upstream\<pinned revision>>'

# Canonical local x64 release build; output is rust-port/target/release/NoteX.exe
cargo build --locked --release --manifest-path rust-port/Cargo.toml

# Unit tests (they live in the binary crate). Always single-threaded.
cargo test --locked --release --manifest-path rust-port/Cargo.toml --bin NoteX -- --test-threads=1

# One test or one module's tests: add a name filter before `--`
cargo test --locked --release --manifest-path rust-port/Cargo.toml --bin NoteX dark_mode -- --test-threads=1

# What CI checks first (Clippy with warnings as errors and all tests), with the Rust version
# CI uses: GNU debug and MSVC release. Run it on the commit to be pushed.
./scripts/check.ps1
```

- Push only commits that `scripts/check.ps1` has passed; a failed run on GitHub sends the
  owner an email. The pre-push hook enforces it once it is enabled in the clone with
  `git config core.hooksPath scripts/git-hooks`. Do not bypass it. ARM64, packaging and
  installation are checked on GitHub only, so read the result of each run.
- The workflow names one fixed Rust version. Raise it on purpose, together with the fixes
  for the new Clippy warnings, not through a `stable` toolchain.

- Toolchains: GNU needs the MinGW-w64 linker (`gcc`) on `PATH`; for MSVC use
  `cargo +stable-x86_64-pc-windows-msvc ...` from a VS developer environment. Shipping
  builds are MSVC with `CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS=-C target-feature=+crt-static`.
- `autotests = false`: a new file under `rust-port/tests/` is not compiled until it is
  either registered as `[[test]]` in `Cargo.toml` or pulled into a `src` module with
  `#[cfg(test)] #[path = "../tests/..."]` (the existing `*_tests.rs` files use the latter).
- GUI smoke tests are Python scripts that drive a real window under a temporary
  profile, e.g. `python rust-port/tests/native_app_smoke.py rust-port/target/release/NoteX.exe`.
  Never run two at once; they share mouse capture and window order.
- Verification logs and captures go under `rust-port/target/verification/`.
- Do not run `cargo fmt`. There is no rustfmt config and much of the source is
  hand-compacted; formatting would rewrite unrelated code, which AGENTS.md forbids.
- `scripts/deploy.ps1`, `scripts/sign.ps1` and `rust-port/package-*.ps1` sign with the
  user's Azure login and can publish a GitHub release. Run them only when asked.

## Architecture

### One Win32 binary, no GUI framework

`rust-port/` is a single binary crate (`notex`, edition 2024) calling Win32 directly
through `windows-sys`. `src/main.rs` is a flat list of several hundred `mod`
declarations. Many files are attached elsewhere with `#[path]` (for example
`preferences_native.rs` is `crate::preferences::extra::native`), so a file's name does
not give its module path; grep for `#[path` with the filename to find its parent.

`main()` first calls `elevated_save::dispatch()` (the same EXE re-launched elevated is
the one-shot admin-save helper), then `app::run()`. `src/app.rs` (~14.7k lines) holds
the `App` struct, which owns every feature object (search, panels, plugins, two editor
panes, tabs), plus `run_window` and the main `window_proc`. Feature modules own their
own window or dialog and are driven from `App`. `rust-port/setup/` is the separate
installer launcher built by `package-setup.ps1`.

### Editing engine and build script

The editing surface is a Scintilla window driven by `SCI_*` messages (`src/editor/`). Its
engine is `src/sci/`, a Rust port of Scintilla: the document, views and editor, with the
Win32 window, GDI and Direct2D drawing in `sci/win32/`. `src/editing_engine.rs` connects it
to the product (window classes, documents filled before they are shown). `src/*_lexer.rs`
are the 142 lexers and `src/lexlib/` their runtime. The results recorded from the original
C++ engine before it was deleted are the expected values of `tests/engine/`.

The repository holds no C++, and none may be added (owner's decision of 2026-12-15). Plugins
and external lexer DLLs are not supported for now: `plugins::PLUGINS_SUPPORTED` is `false`
and switches off loading, the menu, Plugin Admin and the options. Do not turn it on or add
plugin features unless the user asks.

`build.rs` embeds the version resource/manifest/icon, then calls `engine::build()` in
`engine/mod.rs`. That build module:

- generates Rust into `OUT_DIR` that `src` pulls in with `include!`: language profiles
  and bundled themes (from `PowerEditor/`), menu/dialog localization (from the
  `nativeLang` XML files), the lexer module list, and Unicode and key tables.

The external trees are read as data and never edited or compiled. History of the port:
`rust-port/CPP_REMOVAL_PLAN.md`, `rust-port/NATIVE_ENGINE_MIGRATION.md`, `rust-port/LEXERS.md`.

### UI component layer

Shared tokens and entry points (use these instead of raw Win32 equivalents):

| Need | Use |
| --- | --- |
| Colors, font, spacing, radius, icon and control sizes | `src/ui_design.rs` (`palette(dark, high_contrast)` returns the 11-role `workbench::Palette`) |
| Build a dialog or add controls to one | `dialog_layout::Template`, `dialog_layout::add_controls`, and its metric constants |
| Skin an app-owned dialog | `dark_mode::style_dialog(hwnd)` in `WM_INITDIALOG` (applies dialog font, brand icon, surface, child controls) |
| Skin a custom panel container that already has its fonts | `dark_mode::style_surface`; `style_content_surface` when the window supplies semantic content colors (search results, validation) |
| Context/popup menu | `dark_mode::create_popup_menu()`, never `CreatePopupMenu` |
| Custom popup window | `dark_mode::style_popup` + `popup_background` |
| Message box / confirmation | `confirmation::message_box` (drop-in for `MessageBoxW`) or `confirmation::show`; never `MessageBoxW` directly |
| Single text or selection prompt | `prompt::prompt*` |
| Pixel scaling and UI fonts | `dpi::Metrics` |
| Icons | `svg_icons` (Lucide glyphs from `assets/icons.svg`; brand icon is resource 101) |
| Drawing primitives, main-window chrome | `workbench.rs` (`fill`, `rounded`, `label`, `draw_button`; header, activity rail, explorer column) |

How the skin works: `dark_mode.rs` subclasses the dialog, and
`dark_mode/dialog_controls.rs` subclasses each native child by window class (tabs,
combo, group box, radio, checkbox, push button, list, header) and paints it from the
palette while leaving the control's native state, IDs and accessibility intact.
Owner-draw and bitmap controls are skipped on purpose. In OS high-contrast mode custom
painting is off and system colors are used. `dark_mode/component_tests.rs` creates
real controls to test pixels and state.

Dialogs are built with `src/dialog_layout.rs`; `rust-port/UI_DESIGN.md` ("대화상자
레이아웃") holds the rules its constants encode (margin 8, gap 4, control height 14,
button width 50, all in dialog units).

- `Template::modal` / `modeless` / `resizable` assemble the in-memory `DLGTEMPLATE`
  (`.control(id, class, style, bounds, text)`, `.named(...)` for classes without an
  atom, `.commands(size, &[(id, label)])` for the bottom-right command row) and always
  declare the standard dialog font, so one dialog unit is the same distance in every
  popup. Do not hand-serialize a template or create a font-less empty one.
- Dialogs that show, hide or move controls while open (Find/Replace, Find in Files,
  Run, Column Editor, hash, Windows) create an item-less template and add controls with
  `dialog_layout::add_controls`. Use it rather than `CreateWindowExW`: it turns
  `WS_BORDER` into a client edge the way the dialog manager does. An edit control
  created directly with `WS_BORDER` draws its own inner border and the skin cannot
  frame it or center its text.
- The skin, not the dialog, makes single-line edits, closed combo boxes and buttons the
  same height with vertically centered text; a dialog only asks for height 14.
- Preferences is paged: `page_controls()` lists each page's controls in template order
  and `show_page` shows one page. Add a control to a page there, not to the template.
- Docked panels and bars (results, projects, clipboard history, incremental search,
  Quick Open) lay out in pixels with `dpi::Metrics` and are outside these rules.

`python rust-port/tests/ui_dialog_capture.py <exe> <output dir>` opens every popup,
saves PNGs and a `report.json` with margins, button sizes and clipped labels
(`--only a,b` limits it, `--locale korean` and `--appearance light` switch the profile).
Run it after layout changes (never alongside another GUI smoke test).

Custom painting goes through `workbench::buffered`, and pointer movement repaints a control
only when its look changes. `python rust-port/tests/ui_hover_flicker.py <exe>` moves the
pointer over the controls of every window and fails if a half-drawn state is visible.

Constraints that come from compatibility, not taste:

- Dialog control IDs double as translation keys: labels come from
  `Locale::dialog_label("<DialogName>", id, fallback)` using the original Notepad++
  language files. Changing an ID or dialog name drops its translations.
- The interface is in Korean and English only. The code states each text in English;
  `src/ui_text/korean.rs` holds the Korean and `ui_text::tr` / `tr_w` / `translate_window` /
  `translate_menu` replace it on its way to the screen. A new interface text needs its entry
  there; two unit tests fail for a message or menu item without one. Comparisons, logs, debug
  information and saved data keep the English text.
- Keep command IDs, tab order, accelerators, default buttons, response IDs and RTL
  (`WS_EX_LAYOUTRTL`) behavior when restyling.
- Windows common dialogs (file, print, color), UAC and plugin-owned windows are out of
  scope; plugins are themed only through the explicit plugin theme API.
- Document fonts, syntax themes and user-chosen search-result colors take precedence
  over the component palette.

### Product name

The product is written **NoteX** wherever a person reads it: window and dialog titles,
messages, menus, version resources, the executable (`NoteX.exe`), release assets
(`NoteX-<version>-windows-<arch>-…`), `Install-NoteX.ps1`, the Start Menu shortcut and
documentation. Use `identity::APP_NAME` in code rather than a literal.

Identifiers that existing installations, profiles or tools depend on stay lowercase and
must not be renamed with it: the Cargo package (`notex`), window class and `notex.*`
window properties, the profile folder `%LOCALAPPDATA%\notex`, registry key names
(`Applications\notex.exe`, `notex.Edit`, `notex.TextDocument`, the uninstall key),
`.notex-*` / `notex.portable` / `notex-profile` data names, `NOTEX_*` variables,
`--notex-elevated-save`, `notex-v*` tags and the repository URL. The installer still
accepts ownership records and packages written with the lowercase spelling.

### Installation and writable locations

`rust-port/Install-NoteX.ps1` (wrapped by the setup EXE in `rust-port/setup/`) installs
for all users: `%ProgramFiles%\NoteX`, the HKLM uninstall key `notex`, the common Start
Menu, administrator rights (the setup EXE manifest requires them; the script elevates
itself). It also moves an installation that releases up to 0.1.16 made per user under
`%LOCALAPPDATA%\Programs\notex`. The portable ZIP is the option without administrator rights.

The application therefore never writes beside its executable. User data goes to the
profile (`identity::profile_dir()`), and the folder that holds `plugins` comes from
`plugins::plugin_base(executable)`: the local profile for an installed copy (recognised by
`.notex-install.json` beside the executable), the executable's folder for a portable or
development copy. Do not derive a writable path from `current_exe()` directly.

Installer tests (`tests/install_lifecycle.ps1`, `tests/install_all_users.ps1`, …) work in
temporary folders and volatile registry keys. `tests/native_setup_smoke.ps1` is the
exception: it performs a real installation for all users and needs an elevated session
on a PC without NoteX, so run it only when asked.

### Documentation map

`rust-port/README.md` is the user-facing feature and option reference. `REMAINING.md`
is the authoritative status ledger (a design or acceptance doc alone does not mark
work complete). `PARITY.md` is the feature checklist against the original. The other
`rust-port/*.md` files are per-item acceptance records. Per-release notes go in
`release-notes/<version>.md`; the version itself is `rust-port/Cargo.toml`.
