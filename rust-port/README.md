# NoteX

In a fresh clone, first run `./scripts/prepare-source.ps1` from the repository root.
Original build inputs are pinned external dependencies in the sibling
`notex-upstream/<revision>/` directory, outside the checkout. Set
`NOTEX_UPSTREAM_DIR` to override that external root for preparation and building.
See [UPSTREAM.md](../UPSTREAM.md) for offline preparation and complete source downloads.

NoteX is a Windows editor written in Rust. The built-in Lexilla catalogue
registers 142 lexer IDs, all implemented in Rust, including C/C++, HTML,
XML, PHP, Python, Perl, Ruby, Bash, SQL, Markdown and user-defined languages.
See the [complete lexer list](LEXERS.md) for the 142 IDs and their implementation paths.

The editing engine is a Rust port of Scintilla (`src/sci/`): the document, styles, layout,
editor commands and popups, the Win32 window, and drawing with GDI and Direct2D. Lexers run
on a Rust port of Lexilla's support library (`src/lexlib/`), and regular expressions on a
Boost-compatible Rust engine. The product compiles no C++ on x64 or ARM64. Applications see
the same window classes and `SCI_*` messages as before.

See [CPP_REMOVAL_PLAN.md](CPP_REMOVAL_PLAN.md) for how the engine was replaced and what was
compared, [native engine acceptance](NATIVE_ENGINE_MIGRATION.md) for the migration before
it, and the [parity checklist](PARITY.md).

See [REMAINING.md](REMAINING.md) for the current implementation/acceptance
backlog and the local Windows x64 regression commands.

See [document, file and session compatibility](DOCUMENT_FILE_SESSION_COMPAT.md)
for local path/attribute and failed-save checks, encoding and recovery fixes,
original-host comparisons, and the remaining UNC environment limitation.
See [item 7 completion](DOCUMENT_MENU_SESSION_FINISH.md) for the explicit
old-host XML option (Save Session → Original 8.4.x XML compatibility), corrected
reload confirmation, 60 file-menu combinations and the signed 0.1.11 package.
See [language/plugin compatibility](LANGUAGE_PLUGIN_COMPAT.md) for item 8, the checks of
0.1.12: 14 configured language comparisons and 48 live cases. Its plugin part is a record
of earlier releases; plugins are not supported now.
See [Windows shell/environment acceptance](WINDOWS_SHELL_ENVIRONMENT.md) for
item 9's window modes, tray settings import, topmost, appearance and clipboard
comparisons, the signed 0.1.13 package and explicitly deferred equipment tests.
See [build, quality and release acceptance](BUILD_QUALITY_RELEASE.md) for item 10:
strict MSVC/GNU x64 Debug/Release Clippy, 718 tests per configuration, the compare
highlighting collision fix and final 0.1.14 signed installer. ARM64 configuration
is retained; ARM64 execution, remote CI and equipment checks remain deferred.
See [local follow-ups and measured performance](LOCAL_FOLLOWUPS.md) for the
2026-12-03 benchmark against 8.9.9 and installed 8.4.6, GNU diagnostic inventory
and parity reconciliation. Lower idle memory does not extend to every workload;
regex/whole-file styling and large-edit memory remain optimization candidates.

App-owned dialogs, panels and confirmations share the component palette and
typography in `src/ui_design.rs`. See [the design standard](UI_DESIGN.md) and
[Windows x64 UI acceptance](UI_STANDARDIZATION.md). Explicit document fonts,
syntax themes and search-result colors remain intact. Windows common dialogs,
UAC and plugin-owned UI retain their defined ownership boundaries.

Preferences **Editor display and selection...** exposes the imported caret,
blink, wrapping, current-line frame, padding, folding, EOL and selection options.
The nested dialog changes a draft; the parent Preferences saves and applies
the options to both editors together. Cancel or a failed settings write retains
the previous configuration.

When Windows denies a local file save, NoteX can request administrator permission
for that one save. A minimal helper verifies its parent executable and the
approved destination, then uses the existing staged replacement transaction.
Document bytes travel through an anonymous read-only memory section, without
a plaintext request file. Declining the prompt or cancelling Windows UAC leaves
the document dirty and preserves both views and undo. The helper supports local
disk paths and up to 1 GiB of encoded data; network saves retain the normal path.
Real UAC acceptance requires a person at the Windows security desktop; automated
tests exercise ordinary denial, application cancellation, immutable transport,
target conflicts and exact byte preservation. Real UAC acceptance was also
verified on Windows x64 with a Seizia-signed build; it is an opt-in test because
Windows may require a person's approval.

For local Seizia-signed installer packages, run `./rust-port/package-azure.ps1`
after the final build and tests. It signs the application, generated installation
script and setup executable with the existing Azure CLI login. See
[SIGNING.md](SIGNING.md) for certificate rotation policy and isolated lifecycle
verification. The command writes only local project release artifacts.

NoteX targets 64-bit Windows. Local builds and tests use x64. ARM64 remains
in the release matrix pending native validation.

The left activity bar opens the Explorer, Find, Folder as Workspace,
Function List, Compare Files, Macros, and Manage. **Settings → Preferences →
Icon bar** chooses its icons; Password Protection is off at first. Find opens one dialog
whose tabs are Find, Replace, Find in Files and Mark; choosing Find in Files
or going back opens the other dialog in the same place with the same search
text. The
Markdown Preview button appears when the active document is a `.md` file.
Compare Files and Macros open their existing command menus. **More Sidebar
Actions** gives access to icons that do not fit in a short window. Open
documents and workspace folders share the Explorer column. **New File**,
**Open File…**, and **Recent Files** sit above
the document groups. Split views have independent document groups and a header
that shows the active folder and file. Use **View → Panels → Focus Open Editors** to
navigate with the arrow keys, **Enter** to return to the active document, or
**Delete** to close the selected view.

The Document List context menu can show or hide extension/folder columns;
widths, column order and grouping persist and import the legacy settings.
Project folders and files can be dragged into another group, with Escape to
cancel. Workspace roots support **Move Root Up/Down** and
**Ctrl+Up/Down**, and workspace context menus open a terminal or default app.

The UDL manager previews valid keyword and style edits in both visible panes;
Cancel restores the original settings and preserves text and undo. New catalogs
include the original Markdown light/dark UDLs. Existing custom Markdown
associations and explicitly removed definitions take precedence.

A click on a title in the top menu bar opens its menu; while one is open, moving
the pointer to another title opens that menu instead. **F10** opens the app
commands as one menu. The centered field and
**Ctrl+Shift+O** open a filterable picker for open files. Select a result with
the arrow keys and press **Enter** to switch editors. **Show document in both
editors** in the left sidebar displays the current document in both editor groups.
Manage includes **Preferences** and **Toolbar Commands**.

The app defaults to dark appearance for new profiles. The activity bar, file
and folder icons and editor actions use the bundled [SVG icons](assets/icons.svg).
The application brand uses the approved transparent PNG and its seven-size
Windows ICO; see [application icon generation and packaging](assets/APP-ICON.md).
Profile artwork retains its existing formats.

On Windows, run from the repository root with the GNU Rust toolchain and a
MinGW-w64 on `PATH`, for its linker and resource compiler:

```powershell
cargo run --locked --manifest-path rust-port/Cargo.toml
```

For routine local Windows x64 release builds, use the canonical output path:

```powershell
cargo build --locked --release --manifest-path rust-port/Cargo.toml
rust-port/target/release/NoteX.exe
```

For MSVC, use a matching Rust toolchain and Visual Studio Build Tools with the
Desktop development with C++ workload, for its linker and the Windows SDK:

```powershell
cargo +stable-x86_64-pc-windows-msvc run --locked --manifest-path rust-port/Cargo.toml
```

For an MSVC release, activate its toolchain/developer environment and
set `CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS=-C target-feature=+crt-static`
before the canonical release build to avoid an additional Visual C++ runtime
installation requirement. The x64 and ARM64 CI releases already use static CRT.

Use `-- 'C:\path\to\file.txt'` at the end of the Cargo command to open one or
more files at launch. Add `--release` before `--` for an optimized build.
Run the Windows setup EXE to install or update NoteX for all users of the PC.
It asks for administrator approval, then opens a setup wizard in English or
Korean (from the Windows display language): a welcome page, the license, the
installation folder with the space it needs, optional tasks, a summary, progress
and the result, with an option to start NoteX. The default destination is
`%ProgramFiles%\NoteX`, registered under Windows Installed apps with a shortcut in
the common Start Menu. The optional tasks are a desktop shortcut for all users
and the Explorer commands (Edit with NoteX and Open with, for all users). When
NoteX is installed, the wizard updates it in its folder, keeps the chosen tasks,
or removes it. If NoteX is running from the folder it changes, setup asks, then
closes it the way File → Exit does: the session is kept, and NoteX asks about
unsaved documents when it would ask on exit. If NoteX stays open, setup stops
without changing the installation. The same happens without asking for
`--silent` and for an update. Uninstall in Installed apps starts `NoteX.exe --uninstall`, which
asks first and shows progress and the result. Removal deletes the installed
files, shortcuts and Explorer commands and keeps each user's profile and plugins.
For command-line setup, use `--silent` and optionally `--install-dir <path>`,
`--desktop-shortcut` and `--shell-integration`; an unattended update keeps the
tasks the installation has. Run it from an elevated prompt to see its output.

An installed NoteX updates itself. Once a day it asks GitHub for the latest
release; when there is a newer one, it offers to update. NoteX then downloads
that release's setup EXE into the profile's `updates` folder and runs it only
when its SHA-256 matches the digest GitHub publishes for the file and it carries
a valid Seizia signature. Windows asks for administrator approval; NoteX closes,
setup (`--update <process id> --launch`) waits for it, updates the installation
without the wizard and starts NoteX again with the restored session. If NoteX
stays open, nothing is installed. **Help → Update NoteX** checks at once.
**Preferences → Automatic updates** offers the update at startup (the default),
when NoteX closes, or never. A portable copy is not updated automatically;
**Update NoteX** offers its download page.
The setup ZIP also includes the portable archive and PowerShell installer, which
requests administrator rights itself when started without them. The portable ZIP
needs no installation or administrator rights.

Releases up to 0.1.16 installed for one user under
`%LOCALAPPDATA%\Programs\notex` with lowercase file names. Setup moves that
installation when the same user runs it: it removes the files and registration
the earlier installer owned, moves `plugins` to the profile without replacing
anything already there, and points that user's Open with, Edit with NoteX and
file type registrations at the new executable. Files the earlier installer did
not own stay in the old folder. If setup is approved with a different
administrator account, the earlier installation stays and can be removed from
Installed apps.

For local Seizia Azure Artifact Signing, use this PC's Azure CLI login (no
certificate file or CI). From the repository root, build first, then sign:

```powershell
cargo build --locked --release --manifest-path rust-port/Cargo.toml
& ./scripts/sign.ps1
& ./scripts/sign.ps1 -VerifyOnly
```

The script signs only `rust-port/target/release/NoteX.exe`, requires
`ceo@seizia.com` in the configured tenant, and verifies Windows trust, the exact
Seizia subject and the RFC 3161 timestamp. `-CheckOnly` checks prerequisites
without requesting a signature. Rebuilding the EXE requires signing again.
See [SIGNING.md](SIGNING.md) for client tools and login instructions.

The separate certificate-store packaging workflow has Development and Production modes:

```powershell
& rust-port/package-release.ps1 -Mode Development
```

Production mode signs the app, installer script and setup EXE with SHA-256
and RFC 3161 timestamps. It verifies Windows trust and approved publisher
certificate fingerprints before publishing a completed release directory.
Signed installations retain their publisher policy for later updates and
reject unsigned updates or changed executable bytes at the same version.
Its certificate fingerprint policy is separate from the local Azure flow;
see [SIGNING.md](SIGNING.md). Running the local signing script does not publish
or upload a release or convert an existing installer to that Production mode.

Build the portable ZIP, setup EXE, and setup ZIP from an optimized MSVC x64
build in a Visual Studio x64 developer shell.

```powershell
$exe = 'rust-port/target/x86_64-pc-windows-msvc/release/NoteX.exe'
$portable = & rust-port/package-portable.ps1 -Executable $exe
& rust-port/package-setup.ps1 -PortableArchive $portable.FullName -Toolchain stable-x86_64-pc-windows-msvc -Target x86_64-pc-windows-msvc
```

Run the tests:

```powershell
cargo test --locked --release --manifest-path rust-port/Cargo.toml -- --test-threads=1
```

From an interactive Windows desktop, run the GUI smoke test with Python 3 and
the executable you want to verify. It starts a copy under a temporary profile
and checks UDL import, shared views and undo, buffer IDs and
visibility messages, and restart.

```powershell
python rust-port/tests/native_app_smoke.py rust-port/target/release/NoteX.exe
python rust-port/tests/native_finder_smoke.py rust-port/target/release/NoteX.exe
python rust-port/tests/native_language_preferences_smoke.py rust-port/target/release/NoteX.exe
```

- Tabs retain their undo history, selection and scroll position. The editor
  restores open files and checkpoints unsaved edits every seven seconds by
  default. Exit preserves unsaved edits when the session snapshot succeeds.
  Session data is stored in `%LOCALAPPDATA%\notex` with a 64 MiB limit.
  Set recovery and pre-save backup options under **Settings**. Pass
  `--no-session` to disable session persistence for one launch.
- **Help → Find Command** (`Ctrl+Shift+P`) lists every command of the menus with
  its menu and shortcut. Type part of its Korean or English name, with or
  without spaces, and press `Enter` to run it. The commands used last come
  first. The list also has the settings that are not on the **Settings** menu;
  the same ones are in **Settings → Preferences → All categories**.
- Choose **View → Split and New Window → Move Tab to Other View** for side-by-side editing. Drag the
  divider to resize the panes and press `F6` to switch focus. The session saves
  the pane layout, selected tabs and divider position.
- **View → Split and New Window → Clone Tab to Other View** shows the same document in both panes.
  Edits, undo history and saves are shared. Each pane keeps its own selection
  and scroll position. Closing one view keeps the document open in the other.
  Drag tabs to reorder each pane independently. JSON and XML sessions retain
  both tab orders. Use `Ctrl+Tab` to switch by recent use and
  `Ctrl+Page Down` or `Ctrl+Page Up` to follow the current tab order.
  Middle-click a tab to close its view. Double-click the empty tab strip to
  add a document. Preferences controls tab drag, double-click tab close
  and whether closing the last tab exits the app. The optional tab label
  limit keeps the full name in the window title.
  **Tab Bar** in **Settings → Preferences → All categories** controls close and pin buttons, including
  inactive tabs and pin buttons for pinned tabs only.
  **View → Multiple Tab Rows** wraps tabs within the width of each pane.
  **View → Vertical Tab Bar** moves each tab strip to the left of its pane.
- The **File** menu supports Save a Copy As, rename and delete, named session
  files, recent files, page setup, printing and printing just the selection.
  **Move to Recycle Bin** closes the document after Windows moves the file.
  Tabs can be pinned and closed by position or modification state. New
  documents use numbered names in the selected menu language.
  They are grouped under **Recent Files**, **File Management**, **Session** and **Print**.
  Recent Files can import the original history, maximum count, and path
  display style from the profile's `config.xml`.
  **Default Directory** in **Settings → Preferences → All categories** chooses the current document
  folder, the last browsed folder, or a fixed folder for document dialogs.
  Save As and Save a Copy As offer language file filters. The native
  **Append extension** setting applies to names without a suffix and is
  remembered for the next dialog. Hold Shift while confirming Save a Copy
  As to open the new copy in a tab.
  **View → Tabs → Tab Color** assigns one of five colors to the document in both
  views and the Document List. JSON and XML sessions preserve the color.
- **File → Password Protection → Set or Change Password** encrypts a
  document. A file keeps its name and is saved encrypted at once, and every
  later save encrypts it again; other programs see only unreadable bytes.
  Opening it in NoteX asks for the password. The password is not stored: a
  key is derived from it with PBKDF2-HMAC-SHA256 (600,000 rounds, random
  salt), and the file is AES-256-GCM in 1 MiB blocks, so a changed, cut or
  reordered file does not open. A forgotten password cannot be recovered.
  Protected documents show a lock in the document list and the file header.
  The lock at the right end of the file path is a shortcut, and **Preferences →
  Icon bar** adds the same lock to the left activity bar: it sets a
  password, or changes and removes the one the document has.
  **Remove Password** saves the file plainly again. An untitled document can
  be protected too. Unsaved changes of protected documents are kept for
  session recovery only as encrypted copies in the profile's
  `protected-recovery` folder, never in the session file; after a restart the
  tab stays locked until its password is entered (**Enter Password**, or by
  showing the tab). Find in Files skips protected files on disk and searches
  only the open, unlocked ones; Replace in Files leaves them unchanged. The
  first protected save makes no backup of the plain file it replaces, but
  copies made earlier (backups, other disks or cloud history) are not
  removed. While a document is open its text is in memory, and printing or
  copying it gives plain text.
- **Load Session** accepts NoteX JSON and legacy session XML. Save with an
  `.xml` extension to export XML. XML exports can keep unsaved edits in
  sidecar backups for NoteX to recover on import.
  Automatic recovery also writes a Notepad++-compatible copy for text
  documents to `legacy-recovery/session.xml` inside the local profile, with
  per-document files in its `backup` folder. The previous compatible copy is
  kept beside it. NoteX starts from its native JSON checkpoint, which also
  preserves raw plugin buffers.
  Enable **Keep unavailable session files** in Preferences to keep
  read-only tabs for missing or locked local files until they return.
- **View → Function List** opens a navigable tree based on the bundled
  language parsers. The selected function follows the editor caret and
  **Focus Function List** moves keyboard focus to the tree. **File → Open
  Folder as Workspace** opens a lazy folder tree. Drop folders from Explorer
  to add workspace roots, or enable recursive document opening for dropped
  folders in Preferences. Drop files on either visible editor pane to open
  them there. The workspace can expand or collapse all roots and recover a
  watched root when it reappears.
  **View → Panels → Document List** shows open tabs across both panes. Sort by
  column, middle-click a row to close that view, or use the context menu to
  close, copy, or group rows by view. Drag the inner edge of either side
  panel to resize it. Escape cancels the drag and a completed drag persists.
  **Window → Windows** lists the current pane and can activate, sort, save
  or close the selected documents.
  **View → Panels → Document Map** previews the active pane and navigates it without
  moving the caret. **View → Panels → Project Panels** opens up to three XML workspace
  trees with independent files, groups and project folders. A panel can
  import a folder recursively, save a workspace copy, and search only that
  panel's files.
  **Edit → Insert → Character Panel** inserts characters and code representations from
  the active code page. **Edit → Clipboard → Clipboard History** tracks new text while
  enabled, keeps it in memory, and pastes without replacing the clipboard.
- Run `NoteX.exe -export=functionList 'C:\path\to\input'` to export the
  function list to `input.result.json` beside the input without opening a window.
- For `.md` files, the preview button on the right of the file path opens or
  closes Markdown Preview. **View → Markdown Preview** (`Ctrl+Shift+V`) also
  toggles it. The preview belongs to its document: each document opens and closes
  its own, a document without one shows only its source, and a session keeps
  which previews were open. The preview updates as you type and renders headings, tables,
  and images from local files or HTTPS. Relative image paths resolve from the
  saved document's directory. The preview sits beside the editor and has its
  own divider, so the Function List can stay open in the right dock. Drag
  the divider to set the width. While the pointer is on it, the divider is
  highlighted and its handle becomes a `<>` button.
  A click on the button, **View → Show Only the Preview** (`Ctrl+Alt+V`), or
  dragging to the left edge gives the preview the whole document area; another
  click, the same shortcut or `Escape` brings the source back with the previous
  width, and dragging the button brings it back with the width of the drag. Find, Replace, Go To and any command that edits the text do so too. A
  document that is not Markdown always shows its source.
- For `.html` and `.htm` files, the globe button in the same place or **View →
  Document Tools → View Current File in Browser → Default Browser** opens the file
  in the browser that Windows uses for web addresses. The browser reads the saved
  file, so NoteX asks first whether to save unsaved changes; reload the page there
  after a later save. Files with a password have no button, because a browser cannot
  read them.
- The pencil button beside the preview button, **View → Edit in the Preview**
  or `Ctrl+Alt+E` lets you write in the rendered document, beside its source or
  without it. Text, headings, lists, task boxes, quotes, table cells and code can
  be edited. Tools above the preview set the paragraph style, bold (`Ctrl+B`),
  italic (`Ctrl+I`), strikethrough, inline code, links (`Ctrl+K`) and lists.
  `Enter` starts the next paragraph or list item, `Shift+Enter` a new line,
  `Ctrl+Enter` a paragraph after the table, code or list, and `Tab` indents a list
  item or goes to the next cell. Only the paragraph you change is written to the
  source; the others keep their notation. Undo and saving are those of the source.
  Add table rows and columns, images and HTML in the source. The preview opens for
  reading, and files that are read-only, larger than 1 MB or not Unicode can only
  be edited in the source.
- **View** supports full screen (`F11`), Post-It (`F12`), distraction-free
  mode, synchronized scrolling and zoom, and character visibility controls.
  **View → Word Wrap** shows long lines within the width of the view; the last
  part of the status bar shows **Wrap** or **No Wrap**, and a click on it switches.
  Without wrapping, long lines scroll sideways with the bar below the editor, a
  tilt wheel or `Shift` with the wheel.
  Fold commands and gutter clicks maintain an independent fold state in each
  view, including two views of the same document.
  **Settings → Preferences → All categories** controls the line number and bookmark margins
  and the current-line highlight or frame. It also sets left and right text
  padding and the width divisor used in distraction-free mode.
  The fold margin supports simple, arrow, circle, and box markers or hiding
  the margin while keeping the folding commands available.
  Font smoothing and the editor border can also be configured there, and so can
  copying or cutting the whole line without a selection and dragging selected text, which
  control how empty selections and selected-text dragging behave.
  Column guides can show multiple lines or shade past a single column.
  Split Lines uses the last guide entered for multi-column mode.
- **Search → Go To** accepts a line or UTF-8 byte offset and follows the active
  document while the dialog is open. **Find Character in Range** supports byte
  ranges and Unicode code point ranges. Bookmarks can be navigated with `F2`
  and `Shift+F2`, and persist with the session.
- `Ctrl+F` and `Ctrl+H` open Find and Replace, `Ctrl+Shift+F` Find in Files;
  the two dialogs share one row of tabs. Search supports normal text,
  extended escapes, Boost regular expressions, match counts, and searches
  and replacements confined to a selection. Find All searches the current
  document or all open documents. The Find and Replace fields keep separate
  histories and can import entries and options from the legacy profile.
  Legacy search preferences also control selection prefill, selection scope
  and the opt-in for backward regular expressions.
  Enable **Stop** next to **Replace** to keep the caret at a single replacement.
  `Ctrl+M` opens the Mark tab.
  The Search menu can apply one of five themed token styles, jump between
  styled matches, and copy or clear styled text.
  Search result windows support **Find in These Results** and **Previous**.
  Their context menu can wrap long rows while keeping selected results and
  the navigation position.
  **Delete** removes the selected result rows. Folder and project searches
  include open unsaved contents by default. Enable **Find: search saved file
  contents only** to search or replace on disk. Replacements in this mode
  leave open documents and their undo history intact.
  Results on the same source line share one row by default. F4 and Shift+F4
  still visit each occurrence. **One Result Row per Line for New Searches**
  changes the display for subsequent searches.
  Refinement can search the matched lines or the complete sources represented
  by the result set, with checks for stale matches before selecting text.
  Document, file and project results dock below the editor with a resizable
  divider. The context menu switches between retained document and file results.
  Double-click, Enter, F4 and Shift+F4 select the exact matched text. Search
  again if the source has changed. F7 switches focus or reopens the panel.
  The result group selector keeps recent completed searches and their
  selection. The context menu can clear results or purge on each new search.
- `Ctrl+Alt+I` opens the incremental search strip with live results,
  match counts, optional highlighting and a top/bottom position control.
- `Ctrl+Shift+F` searches a folder, optionally including subfolders. Filename
  filters support wildcards and exclusions. Open a result to jump to its
  file, line and match. File reading runs in the background. Stop keeps
  matches found so far. The scan skips binary files and files larger than
  16 MiB, and displays up to 5,000 matches. The directory and filter fields
  remember recent entries and can import the original folder search history.
  **Replace in Files** confirms the folder and filters before writing,
  preserves encoding, and reports skipped or changed files. Stop leaves
  files already saved in place.
  **Search → More Find Commands → Find in Projects** applies the same search and replace operations
  to files in the selected open project panels. Panel choices are saved in
  the profile.
- The **Macro** menu records editing actions, plays them back, and saves
  named macros in the editor profile. Playback supports a fixed repetition
  count, running to the end of the document and grouped undo. Supported
  native edit, document search, folder and project search and replace, and
  Save actions from profile `shortcuts.xml` appear under **Play Saved Macro**.
  To run imported macros, approve the profile file using
  **Run → Validate shortcuts.xml**.
  **Macro → Saved Macro Shortcuts** changes or clears the key for a macro
  saved by NoteX. Imported macros use their XML key when it is available.
  Legacy macros that open files in a new NoteX instance or a browser need
  a validation that lists those launch targets. Earlier validation still
  applies to the previously supported macro actions.
  Multi-file replacements confirm the recorded scope on each playback.
- **Edit → Insert** inserts short, long, or custom Windows date and time.
  Use **Multi-Instance & Date** in **Settings → Preferences → All categories** to set the custom format and the
  date/time order for short and long formats.
- Use **Edit → Selection → Begin/End Select** to mark a starting position and complete
  the selection at the caret. The column command creates a rectangular selection.
- **View → Editor Theme** includes the bundled themes and can
  load a compatible XML theme. The selected editor theme applies to both panes
  and persists independently of session restore. A migrated profile can use
  its original `stylers.xml` or the theme named in its original preferences.
  **Settings → Style Configurator** previews global and language colors,
  fonts, user keywords and extension overrides, with Save and Cancel.
- **Language → User Defined Language → Import Language XML** imports
  both legacy and UDL 2.x definitions. A migrated profile can load
  `userDefineLang.xml` and `userDefineLangs/*.xml`. Use the same menu to select an imported language, or
  choose **Automatic** to match its file names and extensions. The profile
  stores the imported definitions independently from session recovery.
  **Manage User Defined Languages** edits, duplicates, renames and exports definitions.
  Automatic language selection also uses known filenames, theme extensions,
  shebangs and markup at the start of a document. A profile's `langs.xml`
  can supply extensions, keywords, and per-language tab settings.
  Legacy language menu preferences can hide built-in entries and choose
  alphabetical submenus or a flat list. Hidden languages still work in files.
  **Language** in **Settings → Preferences → All categories** applies hide and show
  immediately. The grouping change applies after restart.
- **Edit → Auto-Completion** offers language and document suggestions, local
  Windows path completion, and function argument help. A profile can supply
  dictionaries in `autoCompletion/<language>.xml`. **Edit → Comment/Uncomment** uses built-in and
  imported language definitions. `Alt+C` opens the Column Editor for text
  and number sequences. **Settings → Indentation and Completion** controls
  indentation and automatic completion; **Preferences** also has matching
  pairs and clickable links.
  **Cloud & Link** in **Settings → Preferences → All categories** edits the profile's
  extra schemes. Legacy URL modes, custom schemes, and network link rules
  can be imported from the profile.
- **Search → Change History** navigates or clears edit history. **Preferences**
  chooses whether to display the history in the margin, in the text, or both.
- **Run** (`F5`) launches a program with arguments, expands editor and
  environment variables, and saves named commands to the profile.
  Legacy named Run commands load from the profile's `shortcuts.xml` when
  a NoteX Run library has not been saved, retaining folders and shortcuts.
  **Run → Validate shortcuts.xml** reviews the file before imported commands
  can run. If the source changes, approve it again and restart NoteX to load
  the new entries. Fresh profiles include PHP Help, Wikipedia Search, and
  Open Selected File Path in New Instance. The last command uses the
  selected file path as a single argument.
- **Tools** computes MD5, SHA-1, SHA-256 and SHA-512 for text, files,
  or an editor selection. Text can be hashed as a whole or line by line.
- **Tools → Compare** compares the two visible documents or the two open files.
  To choose among more files, use **Set as First to Compare**, switch to the
  second file, and choose **Myers**, **Patience**, or **Histogram**. Both panes
  show additions in green, removals in red, edits in amber, and unambiguous
  moved lines in blue. Edited lines also highlight the added and removed
  characters. Display-only gaps keep corresponding lines aligned through
  insertions and deletions. Leading changes are highlighted and accounted for
  by synchronized scrolling. **Next Difference** and **Previous
  Difference** navigate the comparison, and **Clear Comparison** clears its
  highlighting. The comparison reads the current editor text, including
  unsaved edits and line endings. Choose an algorithm again after editing.
- **Settings → Menu Language** selects Korean or English and applies the choice
  after restart. A new profile starts in Korean on a Korean Windows, otherwise in English.
- **Settings → Preferences** groups editing, pairing, recovery and backup
  options on four tabs (**Editing**, **Documents**, **Session and tabs**, **Icon bar**);
  **OK** applies all tabs. **All categories** opens every
  setting, such as the notification area for minimize and close behavior. It also controls caret shape and blink period,
  scrolling past the last line, virtual space, wrapped line indentation and
  right-click selection behavior in both panes.
  Pass `-systemtray` to start in the notification area.
  New documents use the default language, encoding and line ending selected
  in Preferences. The default language can be a named user-defined language.
  Preferences also controls completion source, trigger length, Enter/Tab
  acceptance, call tips, and backspace unindent behavior.
  External file detection can check the visible documents or all open files.
  Automatic reload applies to clean documents. Manually monitored files can
  follow new content at the end.
  **Preferences → Large Files** controls the threshold and live editing
  options for large documents. The threshold uses the original file size.
  Files of 8 MiB or more are read on a background thread, both when opened
  and when a session is restored, so the window keeps answering; a progress
  dialog with Cancel appears when reading takes longer than a moment. Such a
  file is held in memory once, and a file that does not fit is reported
  instead of ending the app.
- **Settings → Shortcut Mapper** changes or clears shortcuts managed by the
  app's Windows accelerator table. Changes take effect immediately.
  Supported `InternalCommands` and `PluginCommands` entries in a profile's
  legacy `shortcuts.xml` provide baseline shortcuts. Plugin overrides persist
  using the module name and original command index.
  **Settings → Export Shortcuts XML** writes compatible shortcuts, macros,
  and Run commands to a separate file for use in another profile.
- **Settings → Appearance** applies light, dark, or Windows-following mode
  to the title bar, menus, status bar and supported lists and trees. Editor syntax
  colors follow the selected editor theme.
- The Encoding menu supports UTF-8, UTF-16, Windows system ANSI and 46
  named character sets. Ordinary saves preserve the file's encoding and
  existing line endings. For unmarked files, detection prefers UTF-8 and clear
  signs of UTF-16, with Windows-1252 as the fallback. Explicit code page
  conversion rejects unmappable text and byte sequences that cannot round-trip.
  Marked UTF-8 is read into a single text allocation. Explicit or marked
  UTF-16 is decoded in blocks, including surrogate pairs at block boundaries.
  Known legacy code pages are encoded in scalar-aligned blocks during save.
  Opening and searching XML or HTML files honors supported leading XML or
  legacy HTML declarations when there is no BOM and the bytes round-trip.
- Startup options include `-nLINE -cCOLUMN`, `-pOFFSET`, `-ro`, `-notabbar`,
  `-alwaysOnTop`, `-monitor`, `-openSession`, `-openFoldersAsWorkspace`, and
  `--profile PATH`. Run `NoteX.exe --help` to see the available options.
  The profile remembers the normal window size and position and its maximized
  state, using the original `AppPosition` when a native placement is absent.
  Pass `-xX -yY` to position a new window explicitly.
- `-quickPrint` prints the last startup document to the current Windows
  default printer and exits. `-notepadStyleCmdline` supports `/p` and the
  `-z` replacement argument for paths that contain spaces.
- Pass a quoted file pattern such as `'C:\work\*.txt'` to open matching
  files. Add `-r` to search subfolders. Directory arguments open their files
  recursively when opened outside Workspace mode.
- Run `NoteX.exe --register-shell` to add the current executable to the
  Windows **Open with** list and install **Edit with NoteX** for your user.
  Run `NoteX.exe --unregister-shell` to remove those entries.
- Regular launches with the same profile reuse the running window. Use
  `--multi-instance` for a separate window. Pass `--portable` or place a file
  named `notex.portable` next to the executable to store data in the adjacent
  `notex-profile` folder. An explicit `--profile` takes precedence.
  A migrated profile can keep separate windows for named sessions or for
  every launch. Windows restart registration honors `noRestartAutomatically.xml`
  in the profile or beside the executable.
- NoteX does not support plugins at present. It loads no plugin or external
  lexer DLL, and has no Plugins menu or Plugin Admin. The options of earlier
  versions (`--plugin`, `--load-installed-plugins`, `-pluginMessage=`) are
  accepted and ignored. Files an earlier version kept under `plugins` stay
  where they are.
