# NoteX Windows parity checklist

The reference is the vendored upstream revision d87f8bd8d. The original
[command IDs](../PowerEditor/src/menuCmdID.h), [menus and accelerators](../PowerEditor/src/Notepad_plus.rc),
[command dispatcher](../PowerEditor/src/NppCommands.cpp), and
[plugin message header](../PowerEditor/src/MISC/PluginsManager/Notepad_plus_msgs.h)
define the starting inventory. A command can be present in the header without
being a visible feature, and an equivalent Scintilla message does not by itself
cover the application's menus, shortcuts, state, or notifications.

Since 2026-12-15 the product and the repository hold no C++, and plugins and
external lexer DLLs are not supported. The entries below about native adapters,
reference tests and plugins record earlier releases.

Acceptance of 2026-11-26: item 10 native runtime engine migration is
complete with retained C++ ABI/ownership/SDK/constant-evaluation boundaries.
Version 0.1.7 passed GNU/MSVC x64 167 application and 411 native reference tests
each. The signed MSVC release passed seven actual DLL/runtime gates and signed
installation/0.1.6 upgrade/launch/removal. See
[engine acceptance](NATIVE_ENGINE_MIGRATION.md) and the
[current remaining-work list](REMAINING.md#현재-잔여-목록) for current scope.
The incremental checkpoints below describe their state at that time.

Document/file/session acceptance, 2026-11-28, version 0.1.10: local special
paths and attributes, failed saves, encoding metadata, named-session backup
encoding and cloned views, and owned-mirror recovery after corrupt JSON were
checked on Windows x64. Runtime comparison uses the installed original 8.4.6;
Unicode XML path attributes are also checked with the current vendored parser.
Unmarked ASCII+NUL encoding policy differs, and approved UNC infrastructure was
unavailable. See [scope, evidence and limitations](DOCUMENT_FILE_SESSION_COMPAT.md).
The 0.1.11 follow-up completed the explicit old-host emoji-session export and
file-menu acceptance: 230 application tests and 60 menu combinations, including
original reload comparisons, actual Recycle Bin restore and PDF print jobs.
UNC execution remains deferred by user instruction. See
[item 7 completion](DOCUMENT_MENU_SESSION_FINISH.md).

Language/plugin acceptance, 2026-11-28, version 0.1.12: item 8's Windows x64
MSVC scope passed 230 application tests, 48 live cases, and existing query,
lifecycle and external ILexer5 DLL gates. Fourteen embedded/configured language
cases matched the current native reference at open/edit/undo (126 vectors).
Actual mimeTools, NppConverter and NppExport operations passed. Null peer
messages and native callback exceptions were hardened. Legacy 8.4.6 style
differences, native memory-fault boundaries and untested plugin versions are
explicitly recorded in [item 8 acceptance](LANGUAGE_PLUGIN_COMPAT.md).
Signed 0.1.11 upgrade/reinstall/installed CLI/removal passed. GNU external
lexers remain excluded; ARM64 runtime and wider release evidence remain items
9/10. Items 5, 9 and 10 remain open.

Windows shell acceptance, 2026-11-28, version 0.1.13: item 9's local scope
passed 231 application tests and 18 live runs (193 checks). Legacy TrayIcon
import now covers initial and partial-JSON profiles without overriding explicit
JSON choices. Window modes, topmost, tray recovery, appearance and clipboard
were checked against the original host where supported, on one 144-DPI display.
Signed upgrade/reinstall/installed CLI/removal passed. Actual reboot, Explorer
restart, multiple/mixed-DPI monitors, accessibility/IME sessions, physical
printers, minimum OS and ARM64 remain explicitly deferred. See
[completed checks and deferred conditions](WINDOWS_SHELL_ENVIRONMENT.md).
Active groups at that checkpoint were 5/10, with item 9 environment acceptance pending.

Build/quality/release acceptance, 2026-11-29, version 0.1.14: item 10's local
x64 scope is complete. MSVC/GNU Debug/Release strict Clippy and 718 tests per
configuration passed. Test discovery was corrected, the reference geometry
precondition was fixed, and native optimization now preserves the release
operand-order contract while Rust Debug assertions remain enabled. Live compare
acceptance found an indicator-26 collision with tag highlighting; comparison
uses host-reserved indicator 25, followed by 231 application tests per profile
and 19 light/dark GUI cases. The signed product passed 48 language/plugin and
18 shell cases, DLL query/lifecycle/MSVC external-lexer gates, and signed 0.1.13
upgrade/reinstall/installed CLI/removal with matching executable hashes.
See [local release evidence and signed installer](BUILD_QUALITY_RELEASE.md).
The active implementation/policy item is 5 (update server unspecified). UNC,
item 9 equipment checks, ARM64 compilation/runtime and remote CI remain deferred.
GNU reference-only C++ diagnostics are recorded separately from clean Rust Clippy;
this is not a claim that all native reference sources have zero warnings.

Local follow-up acceptance, 2026-12-03: four stale umbrella checks below now
identify the bounded item 7/8 fixtures instead of implying unbounded parity.
The current signed 0.1.14 application remains unchanged. GNU x64 passed 411
native tests, MSVC passed 231 application tests, and 54 affected C++ translation
units compiled with MSVC x64. Native-reference diagnostics fell from 5,488 to
1,286 and have a source/kind regression budget; they are not warning-free.
Controlled performance comparison with 8.9.9 and installed 8.4.6 found lower
idle memory but slower regex searches and higher large-edit memory peaks.
See [follow-up evidence and performance](LOCAL_FOLLOWUPS.md). Environment/UNC,
ARM64, updater-server and remote CI deferrals remain unchanged.

Checked entries identify an implemented starting point in the Rust tree.
Unchecked entries identify a missing or unverified parity requirement. The
release gate requires behavior and compatibility evidence, including error and
cancel paths.

The NoteX support policy covers 64-bit Windows. Local validation uses x64,
and the release matrix includes ARM64 pending native verification. The x86
results below are historical evidence from before this policy.

Support decision, 2026-11-27: GNU external lexer DLL loading is intentionally
unsupported and excluded from port completion. MSVC external lexer compatibility,
built-in Rust lexers and ordinary C API plugin support retain their existing scope.
Remaining-work item 4 is closed by this exclusion, not by a GNU implementation.

The current port prioritizes functional behavior, data integrity and
compatibility. Behavioral checks can use the existing interface. The
[UI replacement plan](#8-ui-replacement) records the new layout and icon
requirements.

## 1. Document lifetime and storage

- [x] Open multiple files, drag and drop, create tabs, Save, Save As, Save All,
  reload, close/reopen, close other/all, and prompt before discarding edits.
  Shared split-view documents keep one buffer ID and undo history.
- [x] UTF-8 and UTF-16 with or without BOM, Windows-1252 and CP949, explicit
  reopen/conversion, line-ending preservation/conversion, staged replacement,
  and a file identity and state check before replacing an approved direct
  Save target.
- [x] Restore NoteX's own session, per-view selections, pane ratio, and
  periodic unsaved-edit checkpoints. The current session cap is 64 MiB.
- [x] Recovery preferences, promptless exit after a successful snapshot,
  and simple/timestamped backups before Save. Windows fixtures cover a
  locked snapshot, retry, separate profiles, and plugin shutdown order.
- [x] Save a Copy As, rename and confirmed delete for named files, tab pinning,
  close-by-position/state, and named NoteX session save/load. Windows GUI
  fixtures verify save/copy distinction, delete cancel, and session import.
- [x] Windows Print, Print Selection and Page Setup. Virtual PDF tests cover
  page ranges, selected styles, and single lines that wrap across pages.
- [x] `-quickPrint` uses the Windows default printer without exposing a second
  editor window. A native PDF fixture verifies process exit and the unchanged
  active document in a running same-profile window.
- [x] Windows Recycle Bin, recent files, named untitled tabs and 46 original
  code pages. Native fixtures exercise mixed EOL, strict encoding validation,
  profile persistence, and exact source bytes.
- [x] Localized numbering for new documents. Windows checks cover unused
  number reuse, JSON restart, Korean and the names of recovered XML tabs.
- [x] Legacy recent-file history, order, verification policy and path labels.
  Native fixtures verify existing JSON precedence, persistence after clearing
  the menu, and the original history-size limit.
- [x] Default Open/Save Directory policies and legacy XML import. Native
  dialogs exercise the current document folder, fixed and remembered folders,
  cancel after navigation, relative paths and restart.
- [x] Native Save As and Save a Copy As with original language filters and
  remembered extension handling. Both release architectures cover explicit
  suffixes, dotfiles, generated names and confirmation of the final path.
- [x] Shift while confirming Save a Copy As opens the saved copy. Native
  checks cover mouse and keyboard confirmation, clean and dirty source
  buffers, cancellation and an extension added by the file picker.
- [x] Direct save protection for read-only documents. Native x86 and x64
  fixtures cover menu and plugin calls, dirty close, backup preservation,
  and the writable destination allowed by Save As and Save a Copy As.
- [x] Configurable large-file restrictions based on raw file size. Windows
  checks cover the inclusive threshold, unstyled views and clones, live
  feature exceptions, backup policy and Preferences. NoteX keeps its
  bounded dirty recovery snapshots for these documents.
- [x] Same-volume rename to a vacant or explicitly confirmed destination.
  Native x86/x64 checks cover changed or replaced targets, hard links,
  open destinations, locking, cancellation and a dirty cloned buffer.
- [x] External file detection for current or all open documents, optional
  clean-document reload, and end-of-file following. Native checks cover
  inactive and cloned views, missing files, and retention of unsaved edits.
- [x] Validate implemented File-menu groups on Windows x64: new/open, save,
  Save As/copy, close/exit, rename, Recycle Bin, recent files, reload and
  print-now/page setup. Item 7 recorded 57 NoteX cases and three original-host
  reload comparisons, including actual Recycle Bin restoration and PDF jobs.
  Local special-path coverage is recorded separately; physical printing and
  approved UNC operations remain in the environment checklist.
  See [file-menu evidence](DOCUMENT_MENU_SESSION_FINISH.md).
- [x] Validate local paths, attributes, code pages/detection, malformed and
  NUL-containing data, failed saves, locked/missing files, reparse points,
  monitoring/reload and elevated-save paths within the documented fixtures.
  Evidence includes 34 filesystem cases, 68,008 native detector comparisons
  and the previously approved large UAC run. ASCII+NUL detection, ADS rejection
  and recovery size limits are explicit policies, not claims of identical
  behavior for every original input. UNC verification remains deferred.
  See [local compatibility evidence](DOCUMENT_FILE_SESSION_COMPAT.md) and
  [item 7 completion](DOCUMENT_MENU_SESSION_FINISH.md).
- [x] Import and export original session XML with cloned views, bookmarks,
  folds and local recovery backups. Verify the Win32 dialogs and five
  legacy session messages using a DLL built against the original headers.
- [x] Optional missing and locked local file tabs. x64 and x86 checks cover
  legacy and native session restart, shared views, recovery precedence,
  file reappearance and a cancelled overwrite.
- [x] Validate implemented local startup/shutdown recovery, unavailable-file
  placeholders, failed-save handling and session XML reimport. The recorded
  cases cover cloned dirty buffers, encoding, owned-mirror/checkpoint recovery
  after corrupt JSON, and explicit old-host emoji-path export/reimport.
  Recovery retains the documented 64 MiB limit. Actual OS restart acceptance
  is still deferred in item 9; these local cases do not claim every possible
  power-loss or recovery-conflict permutation.
  See [recovery evidence](DOCUMENT_FILE_SESSION_COMPAT.md) and
  [old-host session evidence](DOCUMENT_MENU_SESSION_FINISH.md).

Reference: [File commands](../PowerEditor/src/menuCmdID.h#L22),
[NppIO](../PowerEditor/src/NppIO.cpp#L213),
[FileManager load](../PowerEditor/src/ScintillaComponent/Buffer.cpp#L944),
[snapshot backup](../PowerEditor/src/ScintillaComponent/Buffer.cpp#L1287),
[FileManager save](../PowerEditor/src/ScintillaComponent/Buffer.cpp#L1510),
and [session XML](../PowerEditor/src/Parameters.cpp#L3199). Start with fixtures
for Unicode and legacy bytes, failed writes, cancel/retry, external file
replacement, and process termination during recovery.

## 2. Editing commands and automation

- [x] Native editing, undo/redo, cut/copy/paste, selection, line numbers,
  wrapping/whitespace display, code folding and both view controls.
- [x] Whole-line Copy/Cut when the selection is empty, and optional dragging
  of selected text. Native x86/x64 checks intercept clipboard messages and
  verify actual line deletion, Undo, read-only behavior, and restart.
- [x] Record and replay native Scintilla actions, run a fixed number of
  repetitions and save named macros to the NoteX profile. Playback groups undo.
- [x] Port 47 edit commands covering line changes, case, whitespace and
  sorting. Native fixtures exercise Unicode selections, mixed line endings,
  validation errors, and one-step undo.
- [x] Line and block comment/uncomment with original IDs, UDL comment
  syntax, and one-step undo. Native and integrated Windows fixtures verify
  mixed line endings and reversed selections.
- [x] Column Editor for text and numeric sequences, with rectangular and
  multi-caret edits and grouped undo. Negative non-decimal values use a
  portable explicit minus sign.
- [x] Run dialog, editor and environment variables, and named commands.
  Native and GUI fixtures launch only an isolated argument recorder and
  verify Windows quoting, failure handling and profile concurrency.
- [x] Legacy named Run and macro XML. Windows checks cover Run menu folders,
  accelerator dispatch and quoted arguments. Macro checks cover Unicode,
  CR/LF normalization, grouped undo, the bundled trim-and-save macro,
  repeat to end and native menu recording.
- [x] Document search macro recording and playback. Native x64/x86 tests
  cover legacy type 3 XML, Unicode replacement, one-step undo and named
  playback after restart with independent search settings.
- [x] Folder and project search and replacement macro steps. Native x64
  and x86 checks cover original type 3 XML, recorded scopes and options,
  confirmation, stopping before pending writes, encoding, and grouped undo
  for an open buffer shared by two panes.
- [x] Short, long and custom date/time insertion with Windows user formats
  and legacy format/order import. Native checks cover selection replacement,
  options and undo.
- [x] Begin/End Select for stream and column modes, with menu state and anchor
  tracking through edits.
- [x] Native Windows MD5, SHA-1, SHA-256 and SHA-512. GUI text tests cover
  Unicode and per-line results. Binary file hashes match Windows reference
  digests for all four algorithms.
- [x] Character Panel and process-local Clipboard History. Native Character
  Panel tests exercise three code pages, insert/undo and both views.
  Clipboard tests verify listener registration, history filtering and selection
  using synthetic input.
- [x] Multi-select all/next, skip/undo selection, Redact Selection and
  open path under selection. Windows fixtures cover word and case options,
  Unicode and Windows-1252 saves and grouped undo.
- [x] Locale sorting uses the Windows user locale with numeric ordering and
  case-insensitive collation. Windows x64 checks cover mixed line endings,
  caret tracking, reversed stream and rectangular selections, and Undo.
  Integer sorting uses leading zeros to break ties before the suffix.
- [x] Consecutive duplicate removal follows the main selection and compares
  physical lines with their endings. It keeps an unterminated final copy
  and preserves distinct bytes after embedded NUL. The integrated x64 menu
  command matches all 2,765 original cases for text, selection and undo/redo.
- [x] Macros record and import numbered, next, and previous tab commands.
  Windows x64 checks cover wraparound, repeated playback and one-step undo
  per edited document.
- [x] Run variables expand the logical filename of an untitled document.
  A Windows x64 argument recorder checks blank, renamed, captioned, and
  saved documents, including Korean text and spaces.
- [x] Export compatible shortcuts, macros, and Run commands to a separate
  `shortcuts.xml`. Use the native overwrite confirmation and protect the
  active profile source from replacement, including through hard links.
- [x] Seed original Run defaults for a fresh profile. The open-selected-file
  command passes the filename as one argument after the startup delimiter.
- [x] Explicitly validate imported Run and macro actions against the bytes
  reviewed by the user. Changed source files require another approval and
  reload before their actions can run.
- [x] Run saved macros with their shortcut keys. Native assignments can be
  changed or cleared. Existing editor, application, plugin and Run bindings
  keep priority, and imported macros use the same approval gate for shortcuts.
- [x] Record and replay local menu actions including comments, date/time,
  line endings, text direction, selection, folding and pane operations.
  Playback follows the active editor after a pane switch and groups undo per
  document. Recorded date/time commands use the settings at playback.
- [x] Replay local document creation, save, close and reload, ordinary
  clipboard commands, and explicit Undo/Redo. Cancellation stops a macro
  before its next step. Reload and explicit history commands close the
  current undo group before acting on document history.
- [x] Match the original line-removal, blank-line insertion, trimming and
  tab conversion behavior in 36,732 Windows x64 native reference cases.
  Additional fixtures preserve embedded NUL bytes.
- [x] Restore stream selections after standard sorts, include the last
  empty line in Reverse Line Order, and match backwards-selection indent
  behavior. Reverse uses physical rows when the configured line ending
  would otherwise add bytes at the boundary of a selected mixed-EOL range.
- [x] Restore Copy Link, Internet Search and Search Engine settings, RTL/LTR
  text direction and column clipboard paste into multiple stream selections.
  Column paste keeps extra rows, binary paste with length metadata preserves
  the original bytes, and text direction follows shared views and sessions.
- [x] Complete standard line sorting with configured line endings, original
  numeric validation, sort ordering and selection restoration. A selected
  mixed-EOL range retains its physical delimiters when the original would
  append an extra separator at its boundary. The x64 original sorter
  comparison covers 28,938 successful cases and 552 expected rejections.
- [x] Match clipboard focus and selection handling. Cut, Copy and Paste
  target the focused input. Binary copying reads every selected range
  without replacing NUL bytes, and binary paste groups multi-range changes.
- [x] Complete the remaining legacy macro menu IDs for matching braces,
  recent documents, new instances, and four fixed browser targets. The
  interactive recent-document popup remains available. Macro replay uses
  the first candidate in the recorded direction, since the XML contains
  no later popup choice. Launch steps require an approval that shows their
  fixed targets. Older approvals still cover the previously available steps.

Reference: [Edit IDs](../PowerEditor/src/menuCmdID.h#L86),
[edit and macro dispatch](../PowerEditor/src/NppCommands.cpp),
[macro storage and playback](../PowerEditor/src/WinControls/shortcut/shortcut.cpp#L881),
[native macro notifications](../PowerEditor/src/NppNotification.cpp#L538),
and [Run dialog](../PowerEditor/src/WinControls/StaticDialog/RunDlg/RunDlg.cpp).
Compare golden buffers and selections after each command, including mixed
line endings, tabs, Unicode, multiple selections, undo grouping and focus.

## 3. Search, navigation and change tracking

- [x] Find/Replace and bounded Find in Files with Boost regex, case/word/wrap
  options, wildcard and exclusion filters and result navigation. Folder
  search skips binary and files over 16 MiB and caps results at 5,000.
- [x] Extended escapes, match count, backward searches, scoped replacements,
  dot-newline, Go To and bookmarks. Windows fixtures cover NUL, overlap,
  zero-width progress, undo, and bookmark sharing across cloned panes.
- [x] Find All in current/open documents, character-range navigation, Mark,
  viewport highlighting, and file-scan cancellation. Regex matching still
  runs on the UI thread due to the vendored engine's global error buffer.
- [x] Change history margin, indicators and navigation, plus clickable
  URLs. Native URL tests reproduce all 148 original expected outcomes.
- [x] Replace in Files with scope confirmation, cancellation between
  batches, staged saves, and guards for files or buffers changed during
  replacement. Windows GUI tests cover capture substitution, exclusions,
  read-only files, UTF-16 BOM preservation and undo in an open buffer.
- [x] Find and Replace in Projects. Windows fixtures exercise selected
  panels, duplicate workspace paths, and preservation of files outside scope.
  Locked-file and cancellation checks preserve unfinished input files.
- [x] Rust exact and Unicode-folded literal file matching and replacement.
  Windows checks cover all original case-fold mappings, byte offsets,
  expansion boundaries, mixed line endings, whole-word matching, and the
  updated left boundary after replacing an adjacent match.
- [x] Incremental search strip with live count, navigation, highlighting,
  close and top/bottom positioning. Verified on a native editor window.
- [x] Editable Find/Replace histories with legacy XML options and limits.
  Native checks cover ordering, Unicode, a capped history, and restart.
- [x] Editable Find in Files directory and filter histories. Native checks
  cover Unicode paths, legacy limits, subfolder and hidden-folder settings,
  and restart with the edited directory and filter.
- [x] Optional stop after a single replacement. Native x64/x86 checks
  cover the first search, subsequent replacement, original macro playback
  and migration from the original search preference.
- [x] Search within document, file and project results with previous results
  and selection history. Native checks cover whole-source or matched-line
  scope, Unicode and multiline byte selections, focus, and stale results.
- [x] Bottom-docked document search results with a persisted splitter height.
  Native x64/x86 checks cover both editor panes, status bar, exact F4
  navigation, F7 focus and reopening, and refinement history.
- [x] File and project results share the bottom dock, splitter, focus
  routing and navigation. x64/x86 checks cover switching result sources,
  search cancellation and a declined replacement.
- [x] Bounded completed-search groups with per-group selection and
  refinement history. Native checks cover group switching, Stop,
  Clear All, and the persisted purge option.
- [x] Extended selection in result groups, with an independent navigation
  caret and deduplicated opening of selected files. Native x64/x86 checks
  cover selection through group changes and refinement.
- [x] Optional result-line wrapping with persisted Finder settings. Native
  x86/x64 checks resize while file hits arrive and preserve list text,
  row order, selection, and exact editor navigation.
- [x] Folder and project search of open unsaved buffers, with a saved-files
  option. Native x86/x64 checks cover clones, exact source identity,
  refinement, stale matches, and the legacy preference.
- [x] Delete or remove selected result rows. Native x86/x64 checks cover
  caret placement, archived and refined results, and a live scan guard.
- [x] One result row per source line with exact per-occurrence navigation.
  Native x86/x64 checks cover mixed document/file/project results, Unicode
  offsets, archived groups, refinement, and a persisted opt-out.
- [x] Five themed styles for one token or all occurrences, navigation,
  clearing and shared clone ranges. x64 and x86 checks cover whole-word
  matching and both directions of navigation.
- [x] Replace All in a document or all open documents. Windows original-header
  DLLs verify one notification per changed buffer, masked native edit events,
  cloned-view deduplication, read-only documents, cancellation and undo.
- [x] Match search and replacement direction, selected-match eligibility,
  replacement continuation on overlapping matches, incremental navigation,
  and volatile search at the caret. Import the original selection prefill and
  auto-scope options and the backward regular-expression opt-in.
- [x] Apply the saved-contents preference to file and project replacement
  and refinement. Preserve live text and undo in saved-only mode, remember
  selected project panels, and check on-disk file identity at replacement.
  Folder filters use Windows wildcard lists and both folder exclusion forms.
- [x] Select the exact file or project hit from Enter, double-click, F4 and
  Shift+F4. Recheck the saved contents before reopening a closed source and
  reject stale hits. Keep Finder copy commands routed to the focused results.
- [x] Go To follows the active document while open and honors byte and line
  boundaries. Find Character in Range supports the original byte behavior
  and the Unicode option. Clear Change History preserves dirty text and
  places the caret at its previous position. Import legacy history and URL
  settings, custom schemes, and persistent rules for opening network links.
- [ ] Verify shell opening of an approved UNC target on a controlled share.
  Windows x64 validation uses link indicators, profile persistence, and the
  local Skip action to avoid connecting to a live network target.

The current search implementation bounds input files to 16 MiB,
replacement output to 64 MiB per file, and displayed hits to 5,000.
It skips binary and reparse-point entries and keeps stale Finder snapshots
from selecting changed sources. Boost regular-expression calls run on the
UI thread within a batch.

Reference: [Search IDs](../PowerEditor/src/menuCmdID.h#L202),
[FindReplaceDlg](../PowerEditor/src/ScintillaComponent/FindReplaceDlg.cpp),
[search file loader](../PowerEditor/src/ScintillaComponent/Buffer.cpp#L2376),
and [URL fixtures](../PowerEditor/Test/UrlDetection/readMe.txt). Compare
matches, replacements, file mutations and selection positions against the
reference with equal input and options.

## 4. Language tools and preferences

- [x] Lexilla-backed profiles, extension selection/overrides, code folding,
  bundled editor themes and theme XML import, and UDL 2.x XML import with
  extension matching.
- [x] Native Function List tree from the bundled parsers and named UDL
  associations. CLI export matches 46 original result fixtures and GUI
  navigation uses the same parser.
- [x] UDL management dialog for editing, rename, import, export and removal.
  Verified native styling changes and restart behavior. Autocompletion and
  call tips use 33 bundled XML files, with Windows GUI and engine fixtures.
- [x] Basic/advanced auto-indent, tab settings, and matching bracket, quote,
  custom character and markup tag pairs.
- [x] Menu localization from 95 bundled XML files. Windows tests verify
  Korean labels, Arabic RTL cascade, shortcut retention and the plugin
  language-filename query.
- [x] Known filenames, theme extension overrides, UDL priority and initial
  content hints select the native lexer. Native fixtures exercise Open,
  Reload, Save As and an explicit Plain Text override.
- [x] Legacy language menu masks and compact or flat layout. A native
  fixture checks the menu, stable command IDs and detection of a language
  hidden from the menu.
- [x] Native language visibility editing. x64/x86 checks cover live
  hide and restore, cancel, custom languages and layout on next launch.
- [x] Native Style Configurator previews global and language colors and
  fonts in both panes, rolls back on Cancel, and writes isolated style XML
  that is loaded on restart.
- [x] User keyword lists and seven global override flags. Windows fixtures
  exercise two-pane preview, cancellation, save and profile restart.
- [x] Preferences dialog for existing editor, recovery and backup options.
  Native tests cover the folder picker, input checks and profile conflicts.
- [x] New document encoding, newline and language defaults. Windows verifies
  a UTF-8 BOM on disk, lexer selection and preserved session line endings.
- [x] Caret width, block style and blink, scroll past the last line, and
  virtual space. Native x64 and x86 checks cover legacy and older NoteX
  profiles, both panes, cancellation and restart.
- [x] Wrapped line indentation and optional right-click selection retention.
  Native x64 and x86 checks cover both panes, legacy migration and restart.
- [x] Match original filename, extension, theme and initial-content rules
  for the tested languages. Load `langs.xml` extension, keyword and tab
  overrides and honor reverse declaration order for extension conflicts.
- [x] Load installed legacy UDLs and choose light/dark definitions. Import,
  edit, duplicate and export legacy and current definitions. A native
  round trip verified comments, prefix matching, delimiters and numbers.
- [x] Match original Function List rules, profile overrides and UDL
  associations in the dock and CLI. The dock tracks the editor caret,
  accepts focus as a command, and navigates only function rows.
- [x] Port configurable function and document completion, profile XML
  dictionaries, call tips, local path completion, and advanced indentation
  for the supported language rules. Native checks cover Enter and Tab,
  multiple carets, matching pairs, markup tags, and undo.
- [x] Import global and per-language tabs, completion and pairing options,
  SQL escape behavior, named default UDL, and style overrides. Persist
  editor themes independently of sessions. Localize the Preferences title
  and relevant controls and honor the selected RTL layout.
- [x] Ship the original preinstalled Markdown light/dark UDL definitions on
  initial catalog migration. Preserve custom Markdown associations, source
  attribution and explicit catalog deletions. Keep the native Markdown lexer
  available as a separate language choice.
- [x] Initial content detection matches the original raw input block and
  40-byte directive window, including its BOM/UTF-16 behavior. Open, Reload,
  Save As and Function List export use the document's source encoding.
- [x] Live UDL keyword and style preview in both panes, with debounce and
  invalid intermediate input retained as a draft. Cancel and failed catalog
  persistence restore the original language settings. Preview does not change
  document bytes or undo history; transient lexer configurations are released.
- [x] Extend application-profile coverage to the 14 configured language cases
  in item 8, including HTML JavaScript/CSS/PHP, VBScript/Python, Django/Mako,
  XML script switches, PHP and configured CSS/SCSS. Open/edit/undo produced
  126 vectors matching the current native reference; the signed 0.1.14 product
  repeated the 48-case language/plugin suite. This covers those fixtures,
  not every configuration or third-party DLL/version. SCSS requires explicit
  CSS selection in this comparison.
  See [language-profile evidence](LANGUAGE_PLUGIN_COMPAT.md) and
  [signed regression evidence](BUILD_QUALITY_RELEASE.md).
- [x] Finish the remaining Preferences and Style Configurator functional controls.
  Original 285 controls have an explicit consumer inventory and 209 typed bindings.
  Windows x64 covers English/Arabic pages, Korean styles, RTL, real input,
  live settings, parent Cancel, failed-save rollback, XML import, unknown JSON
  preservation and restart. Four Style/Preferences switches retain document
  identity and complete undo state. See [acceptance](REMAINING_123.md).
  The remote updater's unspecified official server remains a separate dependency.
- [x] Preferences exposes the imported caret, blink, wrapping, current-line,
  padding, folding, EOL and selection options in a nested draft dialog.
  Native x64 tests cover both panes, parent Cancel, numeric limits, zero blink,
  failed persistence and restart without changing document bytes.

Reference: [Format and Language IDs](../PowerEditor/src/menuCmdID.h#L413),
[UDL dialog](../PowerEditor/src/ScintillaComponent/UserDefineDialog.cpp),
[Function List parser](../PowerEditor/src/WinControls/FunctionList/functionParser.cpp),
[completion](../PowerEditor/src/ScintillaComponent/AutoCompletion.cpp),
[preferences](../PowerEditor/src/WinControls/Preference/preferenceDlg.cpp),
and [settings load/write](../PowerEditor/src/Parameters.cpp#L1298). Reuse
original theme, UDL, language, completion and Function List fixtures and check
results in both panes. Run the original Function List expected-output corpus.

## 5. Windows application shell and panels

- [x] Native window, tab controls, resizable two-view layout, menu/status UI,
  and fixed-edge native plugin panels.
- [x] Branded `NoteX.exe` and Windows version metadata, `notex` window class,
  and profile location. Verified GNU and MSVC executable properties.
- [x] Native fullscreen, Post-It, distraction-free, synchronized scrolling and
  zoom, and per-view folding. Validated Windows placement and mode restoration.
- [x] Folder as Workspace and profile-scoped startup forwarding. Windows
  checks cover lazy directories, profile isolation, Unicode paths and explicit
  independent windows.
- [x] Startup wildcard and recursive directory expansion. Windows GUI tests
  cover hidden subdirectories, bulk confirmation and forwarded `-r` and `-ro`.
- [x] Startup position and profile window placement. Windows checks cover
  explicit coordinates, normal/maximized restart, fullscreen exit and
  recovery from a window placement outside the current display.
- [x] Windows Notepad replacement argument parsing. Native checks cover `-z`,
  repeated spaces, Korean file names and `--` boundaries.
- [x] Native same-edge plugin tab groups. An original-header DLL verifies
  group selection and notifications, title changes, close veto and reentrant
  show, and fallback after an active plugin window is destroyed.
- [x] Native dock splitters with independent edge dimensions. Windows checks
  cover live resize, Escape rollback, restart and DPI scaling.
- [x] Owned floating plugin panels and HWND-preserving drag/redock. A Windows
  fixture built against the original headers tests veto/reopen, edge placement,
  floating geometry, and separate dimensions restored at 144 DPI.
- [x] Native Document List, document summary, portable profiles and
  per-monitor DPI scaling for main-window geometry. The DPI fixture sent
  in-process change messages. Physical multi-monitor validation remains open.
- [x] Window Manager modal for the active pane. Native x64 and x86 checks
  cover activation, sorting, nested Save As, dirty-close cancellation and
  closing a cloned view independently.
- [x] Native 32-button toolbar, overflow menu, and all five icon choices
  with light and dark variants. Original-header DLLs verify plugin images
  across palette changes, command state, native click, and profile restart.
- [x] Native six-part status bar and status text API. Verified with an
  original-header fixture DLL.
- [x] Document Map preview shares the active Scintilla document with independent
  navigation. Project Panels open and edit three independent XML workspaces.
  Windows fixtures verify cloned panes, dirty shutdown and restart.
- [x] Native tab drag and recently used document switching. Windows fixtures
  preserve opposite clone orders in both JSON and XML sessions and verify
  keyboard, mouse, cancellation and cross-pane activation.
- [x] Middle-click tab close, optional double-click close, double-click to
  create a tab on the empty strip, and drag toggle. x64 and x86 verify
  profile migration, Preferences cancel and save, dirty close cancellation
  and closing one view of a cloned tab.
- [x] Close tabs to the left or right in visual pane order and optionally
  exit when closing the last tab. x64 and x86 cover reordered tabs, clones,
  original preferences, cancellation and explicit discard of unsaved edits.
- [x] Compact tab labels using the original Windows path compaction. Native
  checks cover both panes, full window titles, Preferences and restart.
- [x] Native tab close buttons for selected and optionally inactive tabs.
  Native checks cover aborted clicks, both panes and profile migration.
- [x] Native tab pin buttons with an optional pinned-only mode. Native
  checks cover inactive tabs, drag cancellation and both views of a clone.
- [x] Toolbar, status bar and menu visibility preferences with temporary
  keyboard menu access. Original plugin visibility messages report their
  documented previous states. Native checks cover Alt+Space and restart.
- [x] Multiple tab rows sized for each editor pane. Native x64/x86 checks
  cover live switching, window resize, split views, and restart.
- [x] Vertical tabs in each pane, with rotated labels and hit areas for
  tab actions. Native x64/x86 checks cover drag, close, and restart.
- [x] Configurable line number and bookmark margins, with legacy profile
  import. Native x64/x86 checks cover both panes and retained bookmarks.
- [x] Theme-colored current-line highlighting or frames with a configurable
  width. Native x64/x86 checks cover both panes, theme changes, and restart.
- [x] Independent editor text padding and a distraction-free width divisor.
  Native x64/x86 checks cover preexisting profiles, Cancel, and restart.
- [x] Original column guides and background shading in both panes. Native
  x64/x86 checks cover theme color, last-input Split Lines, and restart.
- [x] Simple, arrow, circle, box, and hidden fold markers. Native x64/x86
  checks cover existing profiles, theme changes, and folding without a margin.
- [x] Font smoothing and editor borders in both panes, with legacy import.
  Native x64/x86 checks cover session-only plugin overrides and restart.
- [x] Five original document tab colors in both panes and the Document List,
  with theme palettes, native paint, JSON/XML persistence and a legacy query.
- [x] Notification area startup, minimize/close modes and native context
  menu. Windows Explorer and profile handoff fixtures cover hide, restore,
  exit and fallback when the notification area is unavailable.
- [x] Shortcut Mapper for app-managed Windows accelerators. Native tests
  verify conflicts, hot updates, menu labels, Clear, Reset and restart.
- [x] Legacy `shortcuts.xml` app command bindings. Windows checks cover
  original command IDs, alternate keys, clears, protected native keys and
  native key dispatch from an unchanged source XML file.
- [x] Plugin shortcut editing, legacy `PluginCommands` and persistent
  overrides keyed by module and original function index. A native DLL verifies
  menu labels, reentrant shortcut queries, remap notification payloads and
  session-only removal through the API.
- [x] Light, dark and system appearance for caption, menus, status bar
  and supported lists/trees. Native pixel checks and original-header DLLs
  verify the visible theme and palette events.
- [x] Local window-mode, toolbar/status/menu API visibility, fullscreen/Post-It/
  distraction-free, topmost, tray, app appearance and native clipboard checks
  on Windows x64 at 144 DPI. See item 9 acceptance above for exact scope.
- [ ] Complete mixed-DPI/accessibility/IME and actual OS/shell restart acceptance.
  Local app theme switching and theme messages do not establish actual global
  Windows theme/high-contrast switching or screen-reader/IME composition parity.
- [x] Import legacy dock configuration and restore opted-in plugin groups,
  floating bounds, open panels, and selected tabs from loaded DLLs. Move
  open panels together by the group caption while preserving child HWNDs.
  Resize both built-in side panels independently and persist their widths.
- [x] Restore legacy Folder as Workspace and Project Panel entries. Route
  Explorer drops to the target editor pane or to the workspace, honor
  recursive folder opening, and recover workspace roots that reappear.
  Project Panels can import nested folders, save a workspace copy and scope
  a search. Document List groups by view and closes a clone by the exact row.
- [x] Import legacy window placement and instance modes. Forward Unicode
  paths relative to the sender's directory, named UDLs and monitor flags.
  Retake the profile mutex after unacknowledged startup handoff, reject
  malformed requests, and stop accepting new ones during close confirmation.
  Register Windows restart for the primary process, respect the opt-out,
  and preserve recoverable edits on accepted OS shutdown messages.
- [x] Individual plugin dock-tab drag/reorder, detaching one tab into a new
  floating group and merging into an existing docked/floating group. Group
  captions can merge groups into existing floating groups. Preserve client
  HWNDs, dialog IDs, selected tabs, original notifications and session opt-out.
  Dock bounds exclude the global status bar so the complete tab strip remains
  clickable; native checks cover both right-edge and bottom docking.
- [x] Project folder/file drag moves, subtree preservation, Escape/capture-loss
  cancellation, cycle and depth rejection, expanded-state retention and explicit
  XML save/restart. Project roots cannot be dragged out; keyboard ordering remains.
- [x] Document List column visibility, widths and order, original config import,
  context commands, plugin column messages and persistent grouped/flat settings.
  Native header resize/reorder commits the layout after the control notification.
- [x] Workspace command prompt and PowerShell launch with a separate working
  directory, default application opening and root ordering from context commands
  and Ctrl+Up/Down. Root sorting preserves native tree handles and expanded nodes.
- [x] Built-in panel tab grouping and workspace virtual-item editing and drag.
  Ten panels retain HWND parents, selection/order/open state and no-session
  retention. Real x64 input covers move/reorder/close/cancel/restart, logical
  subtree/alias edits, cycles, concurrent-save rollback and unchanged referenced
  bytes. Modal edits restore keyboard focus for consecutive F2 commands.
- [ ] Broader accessibility/IME acceptance.
  Workspace polling checks timestamps on up to 64 tracked directories.
- [ ] Validate restart through an actual Windows restart and physical
  multi-monitor layouts. Opening a named session in its own window uses
  explicit saving for that session file.

Reference: [View IDs](../PowerEditor/src/menuCmdID.h#L284),
[Win32 startup flags](../PowerEditor/src/winmain.cpp#L340),
[window entry point](../PowerEditor/src/winmain.cpp#L638),
[IPC dispatch](../PowerEditor/src/NppBigSwitch.cpp#L876),
[docking manager](../PowerEditor/src/WinControls/DockingWnd/DockingManager.cpp),
[folder workspace](../PowerEditor/src/WinControls/FileBrowser/fileBrowser.cpp),
and [dark mode](../PowerEditor/src/NppDarkMode.cpp).

## 6. Plugin ABI and administration

Use the original [export/struct declarations](../PowerEditor/src/MISC/PluginsManager/PluginInterface.h),
[message/notification reference](../PowerEditor/src/MISC/PluginsManager/Notepad_plus_msgs.h),
and [handler](../PowerEditor/src/NppBigSwitch.cpp). The Rust implementations
are [loader and callbacks](src/plugins.rs), [host services](src/plugin_api.rs)
and [document dispatch](src/app.rs). The present loader accepts same-architecture
Unicode DLLs specified via --plugin PATH and reports NoteX's actual version.

- [x] Local Plugin Admin install, remove and replacement. Native checks cover
  deferred replacement of a loaded DLL, declined and cancelled updates,
  rollback on restart, and preservation of plugin sidecar files.
- [x] Plugin catalogs from the official HTTPS endpoint or local JSON and
  resource DLLs. Catalog resource DLL initialization is skipped. Catalog
  installs verify the ZIP SHA-256, file paths and PE architecture. Plugin
  Admin stages changes and can restart through normal session shutdown.
  Package updates can add or replace files named in the archive and retain
  other installed files. A durable journal restores interrupted changes or
  finishes cleanup after commit.
- [x] File load, open, save, close and shutdown callbacks. The x64 DLL
  fixture checks the timing of before-save edits and retains the same
  buffer ID until the final view of a cloned document closes.
- [x] Original-header MSVC x64 external lexer with extension precedence,
  language menu exclusions, XML styles and keywords, folding, tab and
  comment settings, shared views, session restore and lexer release.
- [x] Native `NPPM_ENCODESCI` and `NPPM_DECODESCI` for shared byte buffers.
  Original-header x64 DLLs verify Unicode, ASCII, explicit legacy
  encoding, read-only protection, exact saves, and cloned recovery.
  Dirty plugin byte buffers can be recovered in JSON or XML sessions. XML
  keeps a shared raw sidecar for clones and rejects missing or wrong-size data.
  New XML sessions record SHA-256 and reject same-size replacement. Existing
  size-only XML remains readable.

| Family | Existing basis | Remaining parity checks |
| --- | --- | --- |
| Loading, commands, notifications | Mandatory C exports and layout, explicit and opt-in installed discovery, plugin menus/checks, default and configured accelerators, allocated IDs, modeless registration, interplugin messages, Scintilla and file lifecycle events, local and forwarded Unicode command-line plugin notification | Broader third-party coverage, full NPPN_* payload and reentrancy coverage |
| Views and documents | Stable main/secondary HWNDs, shared buffer IDs, view/index/count/activation, current paths and text, open/switch/save/copy/reload, open-file listing, forced dirty and untitled names, XML session file listing/save/load, current/buffer language, encoding and EOL operations, private Scintilla controls and NPPM_CREATELEXER | Special flags and errors, path variants, view/document state, comprehensive DLL tests across architectures |
| Editor/UI host | Current macro state, default editor colors, marker/indicator allocations, tabbed and floating docks with persisted layout, light and dark toolbar icons, status text and menu/toolbar visibility, document list columns, tab colors, line-number sizing, smooth font, border, Find in Files launch and modified flags | Remaining dark-mode services and bookmark and lexer/notification flags |
| Version and configuration | Actual port/Windows version, command line, executable and settings/plugin paths | Exercise old two-call buffer conventions, return codes and legacy IDs across architectures; verify version-gated DLL behavior and native language/theme/cloud APIs as the corresponding features land |
| External lexers | Original MSVC ILexer5 factory, XML extensions/styles/keywords, extension priority, language metadata, indent mode and session restore; GNU external lexer DLL loading excluded by support policy | External style authoring and additional third-party DLLs on MSVC only |

Fixtures should compile against the unmodified C++ headers on x64 and ARM64.
Verify layout, calling convention, pointer ownership, GUI-thread
callbacks, rejected cross-thread pointer messages, control/window lifetimes,
callback order, and real plugin behavior. Include representative bundled
plugins once plugin administration and deployment exist.

## 7. Packaging and release acceptance

The current Lexilla catalogue registers 142 built-in lexer IDs, all with
Rust implementations behind the existing C++ ABI. The final 66-ID migration
covers 57 original source files; together with the earlier 76 IDs, all 128
original lexer source files are excluded from production compilation.
The build rejects any remaining original lexer source. Adapters retain
the original ABI, property/style metadata and common document/word list
interfaces. UDL import/edit/export and external DLL loading retain their
existing application paths; the catalogue's `user` lexer also runs Rust.
See [LEXERS.md](LEXERS.md) for every registered name, numeric ID and source.

- [x] Python styling and folding in Rust with the original properties,
  keyword lists and substyle ABI. The Windows x64 fixtures compare Python
  strings, indentation diagnostics, folds and partial reanalysis against
  the original. The app fixture also checks a cloned document and undo.
- [x] C-family lexers `cpp` and `cppnocase` in Rust, including preprocessor
  directives, macro history, conditional branches, and line caches for
  raw strings and template literals. Windows x64 fixtures compare byte
  styles, folds and dirty ranges reported during incremental lexing.
- [x] `hypertext`, `xml` and `phpscript` lexers in Rust, including document
  traversal, markup, SGML, CDATA, embedded script states and folding.
  Windows x64 fixtures cover whole and incremental styling, PHP heredoc,
  JS regular expressions and templates, VBScript, Python, Mako and Django.

The final migration fixtures compare the original native metadata, keywords,
properties, byte styles, indicators, fold levels, line states and incremental
invalidation. Coverage includes original sample files, LF/CRLF/CR, full/line/
partial requests, edits, malformed UTF-8, embedded NULs and numeric catalogue
lookup. Magik and ASM have known nonterminating native partial-comment
requests; those cases check Rust progress and request boundaries, while
normal requests still compare the original.

The final Windows x64 GNU native regression run passed 160 tests. The 66-ID
suite passed 84,480 original comparisons and 200 Rust request-boundary
safety checks. These are separate counts; boundary checks do not claim
style parity for native requests that fail to terminate. Logs are
`target/verification/lexer-native-final.log` and
`target/verification/lexer-all66-final.log`.

The canonical Windows x64 release at `target/release/NoteX.exe` passed
155 application regression tests. An original-header helper DLL activated
all 66 migrated IDs in the actual editor; their 198 full/edit/undo snapshots
matched the pre-migration executable's byte styles, folds, line states,
language names and numeric IDs. UDL import, shared views, undo, plugin IDs,
restart and legacy language preferences also passed. The release build,
live comparison report, tests and executable SHA-256 are recorded under
`target/verification/remaining-lexers-complete-x64/`.

The earlier Python checkpoint passed 157 native reference tests each on
MSVC x64 and GNU x64. The Python desktop comparison also covered split
views and undo. The completed C-family migration passed 400 standalone
Windows x64 GNU comparisons, including 152 live-edit comparisons and 112
matching invalidation notifications within those edits. The completed
HTML/XML/PHP migration passed 372 standalone Windows x64 GNU comparisons,
including Shift-JIS and simultaneous Mako and Django options.
The final Windows 11 MSVC x64 release executable matched the original lexer
build after open, edit and undo for C++, HTML, XML, PHP and Python. Additional
desktop passes covered embedded script transitions with LF and CR-only input.
An original-header x64 DLL verified that external lexer loading, shared views
and restart still work. The final MSVC x64 and GNU x64 regression runs each
passed 154 app tests and 159 native reference tests. Logs are under
`target/verification/remaining-lexers-x64`.

- [x] Port all 142 built-in lexer IDs to Rust and pass the original lexer
  comparison suite on Windows x64, with no original language lexer sources
  linked in production. Keep the original sources for reference tests.
- [x] Finish runtime engine algorithms/policies outside language lexing.
  Rust owns the editor, common lexer support, Boost-compatible matching and
  uchardet/EncodingMapper algorithms. Original implementation TUs are excluded
  from the product. Retain native ABI, typed ownership/containers, exception
  unwinding, SDK/COM/graphics/CRT primitives and constant-evaluation compatibility.
  Final batch 24 passed GNU/MSVC x64 167 application and 411 native reference
  tests each, plus the seven live gates. See [acceptance](NATIVE_ENGINE_MIGRATION.md).
- [x] Port Lexilla PropSetSimple, CharacterSet string functions, InList,
  Unicode categories/identifier predicates and WordList storage/matching to
  Rust. Exclude those five original .cxx files from product builds and keep
  thin C++ class adapters. Compare against untouched reference namespaces,
  including full Unicode, signed bytes, CRT numeric values, pointer lifetime,
  keyword prefixes, abbreviations and abridged patterns. Reuse the existing
  WordList index and one verified Unicode data table. Source/enumeration
  divergence between Lexilla and Scintilla fails the build.
- [x] Move built-in catalogue ownership/search, shared style metadata bounds,
  keyword-description assembly and incremental-fold restart policy to Rust.
  Exclude LexerBase, DefaultLexer, LexerModule, LexerSimple and Lexilla.cxx
  from production. Retain native class/vtable ownership, constant ILexer defaults
  and document/factory calls as ABI adapters. Compare the original catalogue and
  shared classes independently, including short buffers, duplicate registration,
  factory reentrancy, option interfaces and invalid-index rejection.
- [x] Port Accessor/LexAccessor ranges, case matching, indentation, style-buffer
  policy and StyleContext cursor/relative-character algorithms to Rust. Generate
  ABI-identical header declarations in Cargo output; keep vendored headers and
  original .cxx files unchanged for the independent reference namespace. Native
  callbacks contain C++ exceptions before returning to Rust. Check callback
  order and live field observations, 4,000-byte boundaries, embedded NUL, EOF,
  UTF-8 and DBCS cursor state. C++ retains document calls and storage ownership.
- [x] Port OptionSet registration, lookup, raw-value storage, word-list descriptions
  and typed change policy to Rust. Retain the original native class size,
  alignment and virtual slots; keep opaque member-pointer restoration and C++
  field assignment in the ABI adapter. Compare bool/int/string/enum options,
  CRT conversion, duplicate/empty names, copy/assignment, pointer lifetime and
  registry cleanup with the original header. Standalone GNU/MSVC tests also
  inject native string-allocation failure without unwinding through Rust.
- [x] Port CharacterSetArray initialization, base-set assembly, Add/AddString and
  Contains bit operations to Rust using the original inline native storage.
  Preserve size, alignment, trivial copies, signed-char promotion and valueAfter
  behavior. Compare 15 sizes, all valid base flags, bit boundaries, embedded NUL,
  aliased input and copy/relocation against the untouched original template on
  GNU/MSVC x64. Invalid release Add inputs are safely ignored; their undefined
  original behavior is excluded from differential comparison. Other constexpr
  CharacterSet.h classification helpers remain native.
- [x] Rust Properties, Diff, Makefile, YAML, JSON, TOML, Registry, PowerShell,
  CMake, Forth, R, Batch, Smalltalk, Inno Setup, KiXtart, Null, Indent, ASN.1,
  SORCUS, Maxima, Apache configuration, Rust source, Gettext PO, SPICE,
  nnCrontab, MPT LOT, MMIXAL, Csound, EScript, PL/M, Lout and Lisp lexers
  with native adapters. Original-header DLLs and live documents exercise their existing
  names and IDs. Differential tests compare original byte styles, fold
  levels and partial update behavior.
- [x] Rust Scintilla character classification and style-range updates with
  native ABI adapters. GNU x64 and MSVC x86 differential and GUI tests cover
  style merges, boundary insertions, sparse offsets and hidden lines.
- [x] Rust Scintilla visible-line mapping and DBCS byte classification.
  Original comparison covers fold text, sparse positions, wrap heights and
  native DBCS case maps. Native editor checks cover wrapped and folded lines.
- [x] Rust Scintilla geometry, XPM/RGBA images, indicator storage and drawing,
  and font comparison. Native checks cover hit testing, painted marker pixels,
  multiple indicator values and cached font changes.
- [x] Rust Scintilla completion, call-tip placement, position caching and
  edit history. Original comparisons and native checks cover completion
  navigation, wrapping, save points, grouped undo and detached revisions.
- [x] Rust Scintilla packed undo vectors and undo grouping. Original
  comparisons and native editor checks cover large offsets, coalescing,
  exact redo text and detached save points.
- [x] Rust Scintilla fold marker geometry. Original comparison and native
  Windows pixel checks cover fold styles and expanded or collapsed states.
- [x] Rust Scintilla selection position and range arithmetic. Original
  comparison and native checks cover multi-caret edits, rectangular
  selection and virtual space.
- [x] Rust line wrapping, horizontal hit testing and special character
  representations. Native checks cover visual row boundaries, pixel and
  caret positions, and custom representations through the Scintilla API.
- [x] Rust Scintilla per-line marker and annotation storage policies.
  Native checks cover edit/undo line ownership, marker handles, UTF-8
  annotation rows and byte style changes.
- [x] Rust Scintilla fold levels and custom tab-stop policies. Native
  checks cover nested fold parents, line insertion and deletion, and
  per-line tab stops through undo.
- [x] Rust document character decoding and character/UTF-16 unit counts.
  Native comparisons cover incomplete UTF-8, DBCS, embedded NULs and
  ranges crossing both the Scintilla gap and the Rust reader blocks.
- [x] Rust document column lookup and clipboard line-ending conversion.
  Native comparisons cover custom tab widths, mixed line endings, and
  embedded NUL behavior. Native editor checks include rectangular insertion.
- [x] Rust document minimal replacement trims the shared prefix and suffix
  across the storage gap. Native checks cover exact target ranges, grouped
  undo and redo, and no-op replacement.
- [x] Rust forward case-sensitive literal document search across the native
  split buffer. Native checks cover matching across the gap, embedded NUL,
  and whole-word boundaries in UTF-8 and Windows code pages.
- [x] Rust CellBuffer line-break scanning, index widths, full line-index
  reset, and line edits. Native x64/x86 checks cover Unicode line ending
  policy, split CRLF, UTF-16/UTF-32 positions, markers, and undo/redo.
- [x] Rust caret drawing policy for line, block, and overstrike modes.
  Native x64/x86 comparisons check placement, pixels, and visibility.
- [x] Rust wrapped-subline lookup for positions and coordinates. Native
  x64/x86 checks cover long wrapped lines, wrap modes, and Home/End movement.
- [x] GNU x64 portable ZIP with branded executable and upstream engine
  notices. Verified the archive and ran its executable with an adjacent profile.
- [x] MSVC x64 portable ZIP with static C++ runtimes. The archive was
  extracted and launched with an adjacent profile.
- [x] Rust native UTF conversion and character case mapping. The Windows
  differential includes exhaustive Unicode scalar lookups and malformed
  UTF-8/UTF-16 input alongside the editor's existing Unicode fixtures.
- [x] Opt-in per-user Open with and Edit with NoteX registration. A Windows
  fixture tests repeated registration and removal in an isolated volatile
  registry key.
- [x] Installer and uninstaller for portable releases. Isolated
  PowerShell 5.1 and 7 fixtures cover install, launch, same-architecture
  upgrades, interrupted update rollback, and removal with profile retention.
  Since the release after 0.1.16 it installs for all users under Program Files
  and moves an earlier per-user installation; fixtures cover that move.
- [x] Windows x64 setup EXE, setup ZIP and portable ZIP with NoteX version
  metadata and bundled license notices. The release verifier checks the
  executable architecture, archived bytes, embedded setup payload and
  SHA-256 release manifest.
- [x] Local Windows 11 x64 release verification with MSVC and MinGW. Each
  toolchain passed 154 application tests and 152 native reference tests.
  Installed MSVC x64 builds were started with a fixture document and upgraded
  in place from an earlier build. Uninstall, rollback after interruption,
  retry after a locked shortcut, and package reproduction were verified.
- [x] Build local Azure-signed x64 portable/setup packages from the canonical
  release executable. Verify app/script/setup signatures and embedded bytes,
  then test isolated signed 0.1.0-to-0.1.1 installation/update/removal and launch.
  Regenerate these artifacts after any subsequent executable changes.
- [x] Sign the release executables and validate the signed user-initiated
  application upgrade flow. Final 0.1.7 app/script/setup signatures, Microsoft
  timestamps and real 0.1.6-to-0.1.7 update/launch/removal passed Windows x64.
  Signing infrastructure now separates Development/Production packaging,
  signs app/script/setup in order, requires Windows Authenticode trust,
  publisher SHA-256 pins and timestamps, validates the production setup's
  envelope before execution, and persists signed-update policy. Local tests
  cover real trusted/tampered PEs and installer policy transitions without
  adding trust-store certificates. Local Azure Artifact Signing now signs the
  canonical application and generated script/setup as Seizia with verified Microsoft timestamps; this
  project uses local Azure CLI authentication, not a CI signing runner. The
  Azure path uses an explicitly enrolled profile EKU, full Seizia subject,
  Microsoft root identity and trusted Authenticode timestamps instead of
  pinning daily leaf certificates. Real signed install/update/removal, caller
  policy isolation, foreign-profile rejection and tamper rejection passed x64.
  See [SIGNING.md](SIGNING.md). Automatic download
  and an authenticated remote update manifest remain separate future work.
- [ ] Implement automatic update discovery/download using an authenticated
  remote manifest. The official distribution server is not yet specified;
  local signing and signed user-initiated upgrade acceptance are complete.
- [ ] Match the applicable Windows OS matrix. The vendored
  [OS table](../SUPPORTED_SYSTEM.md) lists Windows 8.1, 10 and 11 as supported.
  Validate the minimum OS and compiler/runtime dependencies with installed
  artifacts.
- [ ] Run the [Rust Windows workflow](../.github/workflows/notex.yml) for
  MSVC x64 and ARM64 and MinGW x64 in Debug and Release. Run the test corpus and exercise
  clean Windows installs, portable mode, upgrade/profile migration, and
  architecture-specific plugin DLLs. The original
  [CI](../.github/workflows/CI_build.yml#L205) builds these MSVC architectures
  and runs XML, Function List and URL checks. The Rust port needs its own
  comparable gates.

Reference: [original build guide](../BUILD.md),
[NSIS installer](../PowerEditor/installer/nppSetup.nsi),
[MSI installer](../PowerEditor/installer/msi/nppInstall.wxs),
and [CI test steps](../.github/workflows/CI_build.yml#L253).

## 8. UI replacement

- [x] Put open documents in a resizable list on the left. Split views have
  independent groups in the same column. Windows x64 fixtures cover mouse
  and keyboard activation, pinning, drag order, shared edits and undo,
  closing a single view, workspace coexistence, and session restore.
- [x] Use SVG for NoteX toolbar and file icons, close and pin buttons,
  dirty indicators, panel glyphs and the application brand. The build
  generates the EXE resource and setup derives its icon from the EXE.
  Profile artwork and native plugin icons still load in their defined formats.
- [x] Replace the main window caption, menu strip, toolbar and editor scrollbars
  with an app-drawn title bar, command menu, activity bar and thin scrollbars.
  The Explorer uses compact open document groups and a file and folder tree.
  Explicit editor themes take precedence. Windows x64 checks cover caption
  controls, the plugin menu handle, both scrollbar axes, file picker navigation
  and the shared split action in light and dark appearances.
- [x] Verify the native toolbar and plugin docking on Windows x64, including
  icon registration, nonmodal panels, floating groups and restart.
- [x] Use the dark palette for the open-document picker, Ctrl+Tab switcher,
  search and settings dialogs, including their borders, tabs and inputs.
- [x] Restyle app dialogs, auxiliary panels and confirmations through shared
  component tokens and skins in both appearances. Version 0.1.9 passed 227
  application tests, native state/RTL/GDI checks and Windows x64 GUI acceptance.
  Windows common dialogs, UAC, system menus and plugin-owned UI keep their
  defined ownership boundaries. See [UI acceptance](UI_STANDARDIZATION.md).
- [ ] Verify the sidebar and SVG icons across multiple physical monitor DPI
  settings, plus high-contrast, IME composition and screen reader navigation.
  Windows x64 checks covered keyboard navigation and the current monitor.

## Incremental implementation

Keep the original executable and assets available as the behavioral reference.
Retain the vendored Scintilla, Lexilla and Boost.Regex boundary during the
application port so changes can be checked against the same editor/lexer/regex
semantics. For each slice, enumerate reachable command IDs, UI entry points and
plugin messages, implement the shared operation in Rust, then compare the
result, side effects and cancellation behavior on identical fixtures. Mark a
slice complete only after those checks run on the applicable Windows builds.

Document/storage contracts and repeatable differential fixtures unblock the
other slices. Editing commands, language tooling and panels can proceed in
parallel with separate modules. Full plugin and deployment parity depends on
the underlying document, panel and settings features being real and tested.
GNU x64 and MSVC x64 smoke tests provide regression evidence for their
covered paths on the local Windows host. ARM64 and the Windows version
matrix still need independent verification.

### Resumed Windows checkpoint

The last pre-resume source writes were `file_dialog_settings.rs` and
`file_dialog_native.rs` at 05:53:21 Korea time on 2026-11-10. The pre-resume
x86 and x64 portable archives were produced at 05:52:18 and 05:52:19.
The two dialog modules still needed App integration. The independently tested
Null and Indent ports still needed to enter the linked lexer catalogue.
The original archives were checked and launched with isolated adjacent
profiles before those integrations. The current portable archives are
recreated from the verified release executables by `package-portable.ps1`.

The 11:20 Korea time checkpoint passed 38 app tests and 53 native
reference tests on both GNU x64 and MSVC x86. The matching MSVC x86 and
x64 releases also passed the separate native UI checks for the shared
Search Results dock, language visibility, large-file preferences, and
plugin visibility messages. Build outputs are under `rust-port/target`.

The 11:55 Korea time release checkpoint passed 50 app tests and 62 native
reference tests on both GNU x64 and MSVC x86. Both static MSVC releases
were extracted and launched. Separate x86 and x64 GUI checks covered UDL
import, shared panes and undo, plugin buffer and visibility messages, SPICE
and nnCrontab styles, search result selection, and byte-exact legacy saves.

The 12:11 Korea time release checkpoint passed 56 app tests and 65 native
reference tests on both GNU x64 and MSVC x86. Both MSVC portable ZIPs were
extracted and launched. Separate x64 and x86 GUI checks covered original
column guides and recorded Split Lines, declared XML encoding in the
editor and Finder, and case-sensitive native search across the storage gap.

The 12:36 Korea time release checkpoint passed 68 app tests and 70 native
reference tests on both GNU x64 and MSVC x86. Both matching MSVC ZIPs were
extracted and launched. Native x86/x64 checks covered fold markers, declared
HTML encoding, plugin byte conversions and cloned recovery, and incremental
line-index edits across the storage gap.

The 12:52 Korea time release checkpoint passed 76 app tests and 74 native
reference tests on both GNU x64 and MSVC x86, plus strict GNU Clippy.
Both matching MSVC ZIPs were extracted and launched. Separate native
x86/x64 checks covered same-size XML backup replacement, whole-line editing
and drag preferences, caret pixels, and wrapped-row coordinates.
The 13:01 Korea time release checkpoint passed 80 app tests and 77 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. The
Windows checks covered EScript highlighting and folding, keyboard conversion
from a rectangular selection, Finder match highlighting and exact occurrence
navigation, and wrap-marker and brace-guide rendering.

The 13:08 Korea time release checkpoint passed 82 app tests and 78 native
reference tests on GNU x64 and MSVC x86. The matching ZIPs were extracted
and launched. Windows x86/x64 checks covered migrated toolbar settings, all
five icon choices, legacy and dark-mode plugin images, and explicit reopen
encoding across manual, external, plugin, and JSON/XML session paths.

The 13:15 Korea time release checkpoint passed 83 app tests and 80 native
reference tests on GNU x64 and MSVC x86 after correcting the PL/M test's
exception injection point. Strict GNU Clippy passed. The matching portable
ZIPs were extracted and launched. Separate native checks covered PL/M
through an original-header plugin, search-group deletion and navigation,
and exact end-of-line annotation placement across 12 visual modes.

The 13:27 Korea time release checkpoint passed 85 app tests and 82 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy.
Both portable ZIPs were extracted and launched. Independent x86/x64
Windows checks covered the 32-button toolbar and overflow, per-source
Finder fold and exact occurrence navigation, multiline annotation painting,
and guarded direct Save for text, raw bytes, existing, and vacant targets.

The 13:35 Korea time release checkpoint passed 85 app tests and 84 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted and launched. Windows checks exercised Lout
through the original plugin ABI, toolbar command state while editing and
recording, and widest annotation row layout across folded and styled text.

The 13:43 Korea time release checkpoint passed 91 app tests and 86 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both ZIPs
were extracted and launched. Native Windows fixtures covered Lisp byte
styles and folding, document indentation and grouped undo, and optional
per-file Finder headings with exact occurrence navigation.

The corrected 13:52 Korea time release checkpoint passed 94 app tests and
88 native reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy.
Both ZIPs were extracted and launched. Native x86/x64 checks covered both
Eiffel lexer variants, theme-specific toolbar choices, reverse and
boundary-aware literal search, clipped Finder previews and restored file
headings, and six guarded Save As and Save a Copy scenarios.

### 14:01 resumption after the interruption

The last integrated source writes were at 13:57:30 Korea time on
2026-11-10. They wired the BibTeX lexer and its reference fixture. Toolbar
visibility and folded UTF-8 search had already entered the shared build.
The 13:57:37 write was the separate legacy folded-search reference fixture.
That path had no production or aggregate-test wiring at the interruption.

The 13:52:33 x64 and 13:52:34 x86 verified archives were copied to
target/verification/verified-eiffel-13-52 and the copies matched the
original SHA-256 hashes. At resumption there was no active port build.
The source snapshot was captured for GNU x64 tests and Clippy, MSVC x86
tests, and both portable Windows builds before applying any staged patches.
The separate Finder theme and startup-path create changes were located
with their native x86 and x64 fixture evidence.

The 14:04 Korea time resumed packages were extracted and launched. GNU
x64 and MSVC x86 each passed 94 app tests and 90 native reference tests,
plus strict GNU Clippy. A test-only cleanup and name retry fixed a stale
session fixture directory after Windows reused a process ID. Both portable
architectures passed toolbar visibility and BibTeX through a plugin built
against the original headers. The four Windows binaries each passed
14,400 native folded UTF-8 search requests.

The 14:13 Korea time combined checkpoint passed 96 app tests and 91
native reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy.
The rebuilt portable ZIPs were extracted and launched. Native Windows
tests covered Finder default, dark, and custom theme pixels, eight
startup-path cases on each architecture, and 69,682 exact and folded
search requests per Windows binary. The portable ZIPs are preserved in
target/verification/verified-finder-startup-14-13.

The corrected 14:23 Korea time checkpoint passed 96 app tests and 92
native reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy.
Both portable ZIPs were extracted and launched and preserved in
target/verification/verified-bullant-14-23. Native x86/x64 fixtures covered
Bullant through an original-header plugin, the toolbar split button and
overflow at the actual Windows DPI, Finder paths after close and rename,
and checked Recycle Bin operations. The toolbar reserve uses the measured
native content height. The Bullant port preserves the original cached byte
after a comment terminator during partial updates.

The 14:30 Korea time checkpoint passed 98 app tests and 94 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted and launched and preserved in
target/verification/verified-stata-14-30. Original-header plugins exercised
the Rust Stata lexer and raw encodings on both architectures. The four
Windows builds each matched 6,650 original smart Home and paragraph
movement snapshots. Native x86/x64 checks also covered shared-document
undo and recovery, UDL import, same-handle read provenance, and exact
Finder reopen after checking file identity and content.

The 14:39 Korea time checkpoint passed 98 app tests and 96 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted and launched and preserved in
target/verification/verified-ave-14-39. Native x86/x64 checks covered
Avenue styling and folding through an original-header plugin, Finder
viewport navigation, and Save All confirmation through the menu and
plugin API. Four Windows builds each matched 48,720 native byte,
code point, and UTF-16 position responses. Both packages passed UDL
import, shared views and undo, plugin encoding, and cloned recovery.

The 14:47 Korea time checkpoint passed 98 app tests and 98 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/verified-gap-14-47. Native x86/x64 checks covered GAP
through the original plugin headers, local custom toolbar artwork and
fallback, bulk close confirmation and recovery, and exact Finder archive
scroll restoration, including wrapped rows and a canceled scan. Four
Windows builds each matched 19,635 original word-part navigation traces.
Both packages passed UDL import, shared views and undo, plugin encoding,
and cloned recovery. The x64 toolbar popup fixture passed when rerun
without concurrent foreground-window automation.

The 14:56 Korea time checkpoint passed 98 app tests and 101 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/verified-asy-apdl-14-56. Native x86/x64 fixtures verified
Asymptote and APDL through an original-header plugin, Finder current-line
colors, and 12 configured session-extension cases per architecture.
Four Windows builds matched lazy styling and folding of the 1,313-line
reference document. APDL compares the original fold implementation within
its ASCII table range and treats other bytes as outside the fold alphabet.
Both packages passed UDL import, shared views and undo, plugin encoding,
and cloned recovery.

The 15:05 Korea time checkpoint passed 100 app tests and 102 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/verified-function-list-15-05. Native x86/x64 fixtures
verified the Function List panel and CLI against the same profile rules,
including named UDLs, and Finder line-number styling without changing hit
geometry. Named sessions use the same handle to identify and read the
format. Four named session routes and five original-header XML recovery
groups passed per architecture. Four Windows builds matched 38 native
fold-highlight states. Both packages passed UDL import, shared views and
undo, plugin encoding, and cloned recovery.

The 15:13 Korea time checkpoint passed 100 app tests and 105 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/verified-sas-avs-15-13. Native x86/x64 fixtures verified
SAS and AviSynth through original-header plugins and one-click file group
folding in Finder. All four Windows builds matched 23,583 native word
movement and selection snapshots. Both packages passed UDL import, shared
views and undo, plugin encoding, and cloned recovery.

The 15:23 Korea time checkpoint passed 101 app tests and 107 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/verified-gui4cli-function-panel-15-23. Native x86/x64
fixtures covered Gui4Cli through the original headers, Function List
search and sort, exact symbol navigation, safe session picker overwrite,
and Finder viewport restoration while regrouping. All four Windows builds
matched 44,472 live word classification results. Both packages passed
UDL import, shared views and undo, plugin encoding, and cloned recovery.

The 15:31 Korea time checkpoint passed 102 app tests and 108 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/verified-function-state-workspace-15-31. Native x86/x64
fixtures covered document-specific Function List state and shared clones,
root-scoped workspace expansions in JSON and XML, and Finder caret-only
copy and open commands. Four Windows builds matched 208 EOL conversion,
selection, and undo states, and returned from read-only conversion
requests without changing the document. Both packages passed UDL import,
shared views and undo, plugin encoding, and cloned recovery.

The 15:39 Korea time checkpoint passed 103 app tests and 110 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/verified-dmis-default-sort-15-39. Native x86/x64
fixtures covered DMIS through the original headers, Function List default
ordering and restart, exact current-file selection in Folder as Workspace,
and folded Finder summary commands. Four Windows builds matched 23,583
word movement snapshots and 44,472 classification and whole-word results
after the backward character migration. Both packages passed UDL import,
shared views and undo, plugin encoding, and cloned recovery.

The 15:48 Korea time checkpoint passed 104 app tests and 112 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/verified-specman-panel-15-48. Native x86/x64 fixtures
covered Specman E through the original headers, legacy and native Function
List visibility, exact workspace Refresh, and Finder Select All across
file folds. Four Windows builds matched 701 line-end ranges, 1,402 caret
observations, 448 edge probes, and 6,650 paragraph navigation records.
Both packages passed UDL import, shared views and undo, plugin encoding,
and cloned recovery.

The 15:57 Korea time checkpoint passed 104 app tests and 114 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/verified-dmap-workspace-15-57. Native x86/x64 fixtures
covered DMAP fixed columns and folding, Project Panel collapsed state
through an edit and XML save, the Workspace context menu, and Finder
bulk folding with archived groups. Four Windows builds matched 480
whole-line move scenarios. Both packages passed UDL import, shared views
and undo, plugin encoding, and cloned recovery. Both PE version resources
report product and internal name `NoteX` and original filename `NoteX.exe`.

The 16:06 Korea time checkpoint passed 104 app tests and 116 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/verified-pov-16-06. Native x86/x64 fixtures covered
POV-Ray lexer styles and folds, Function List keyboard focus and
navigation, Workspace automatic and manual refresh, and refinement across
closed UTF-16 files and open dirty documents. Four Windows executables
matched 288 case conversion scenarios each. Both packages passed UDL
import, shared views and undo, plugin encoding, and cloned recovery.

The 16:15 Korea time checkpoint passed 104 app tests and 118 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/verified-opal-rectangle-16-15. Native x86/x64
fixtures covered OPAL through the original plugin headers and Finder
Delete for the unselected caret and folded file groups. Four Windows
executables matched 288 rectangular-paste states and 180 grouped undo
and redo checks each. Both packages passed UDL import, shared views and
undo, plugin encoding, and cloned recovery.

The 16:24 Korea time checkpoint passed 104 app tests and 123 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. The
MSVC x86 test build passed after a same-source retry following a
cc-rs hard-link creation failure. Both portable ZIPs were extracted,
launched, and preserved in target/verification/verified-searchresult-sml-16-24.
Native x86/x64 fixtures covered Standard ML, Finder result lexer styles,
folds and malformed input, Finder Enter and F4, Workspace keys, and
session viewport coordinates including independently scrolled clone panes.
Four Windows executables matched 360 line join scenarios each. Both
packages passed UDL import, shared views and undo, plugin encoding, and
cloned recovery.

The 16:34 Korea time checkpoint passed 104 app tests and 127 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/verified-sinex-edifact-16-34. Native x86/x64
fixtures covered SINEX and EDIFACT through the original headers,
independent stream, rectangle, line and thin selection modes in
sessions, and Finder file grouping after restart. Four Windows
executables matched 324 wrapped line split scenarios each. Both packages
passed UDL import, shared views and undo, plugin encoding, and cloned recovery.

The corrected 16:48 Korea time checkpoint passed 104 app tests and 132
native reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy.
An earlier integration exposed a Standard ML partial-coloring regression
on invalid UTF-8. The correction preserves its original low-byte numeric
prefix test and was also checked against 12,544 isolated OCaml and SML
comparisons. Both portable ZIPs were extracted, launched, and preserved
in target/verification/verified-caml-metapost-smlfix-16-48. Original-header
x86/x64 fixtures covered OCaml and MetaPost. Native app fixtures covered
Word Wrap persistence and stale refined Finder results. Four Windows
executables matched 300 line reversal scenarios each. Both packages
passed UDL import, shared views and undo, plugin encoding, and cloned recovery.

The 16:55 Korea time checkpoint passed 104 app tests and 135 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/checkpoint-rebol-tal-16-55. Native x86/x64 fixtures
covered REBOL, TAL and TACL through the original plugin headers, wrapped
session viewport and zoom restore, shared refinement options, and
compact Find, Replace and Mark. All four Windows executables matched
300 line transpose scenarios after the fixture was insulated from native
focus changes. Both packages passed UDL import, shared views and undo,
plugin encoding, and cloned recovery.

The 17:04 Korea time checkpoint passed 104 app tests and 138 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. The
optional reference harness initially repeated the transpose symbol;
the declaration and invocation now both use the line selection symbol.
Both portable ZIPs were extracted, launched, and preserved in
target/verification/checkpoint-sttxt-vb-17-04. Native x86/x64 fixtures
covered Structured Text, Visual Basic and VBScript, Find dialog placement,
and retained clone viewport and selection when switching off wrapping.
Four Windows executables matched 432 native line selection scenarios.
Both packages passed UDL import, shared views and undo, plugin encoding,
and cloned recovery.

The 17:14 Korea time checkpoint passed 104 app tests and 140 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/checkpoint-mssql-cil-17-14. Native x86/x64 fixtures
covered MSSQL and CIL through the original headers, Unicode CIL line-end
support, persisted character marks through document switches and restart,
and active-document folder selection in Find in Files. Both packages
passed UDL import, shared views and undo, plugin encoding, and cloned recovery.

The 17:24 Korea time checkpoint passed 104 app tests and 143 native
reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy. Both
portable ZIPs were extracted, launched, and preserved in
target/verification/checkpoint-ada-scriptol-17-24. Native x86/x64
fixtures covered Ada and Scriptol through the original plugin headers,
persisted wrap markers, and Shift+Enter direction and macro replay.
Four Windows executables matched 216 margin selection scenarios each,
and the persistent reference fixture matched 65,536 original ranges.
Both packages passed UDL import, shared views and undo, plugin encoding,
and cloned recovery.

The 17:41 Korea time portable checkpoint passed 104 app tests and 149
native reference tests on GNU x64 and MSVC x86, plus strict GNU Clippy.
The first X12 comparison exposed a difference in property lookup. The Rust
adapter now returns the original empty string for recognized and unknown names.
This checkpoint covers X12, FlagShip/Harbour and Tcl/Tk, per-language
indent guides, the four original end-of-line marker appearances, and Find
history deletion and draft restoration. Four Windows executables matched
108 word-selection drag scenarios and 315 word and line deletion scenarios
each. Both portable ZIPs were extracted, launched and preserved in
target/verification/checkpoint-tcl-eol-history-delete-wordline-17-41.
Both passed UDL import, shared views and undo, plugin encoding, and cloned
recovery. The Rust lexer count is 66 of 128 original Lexilla source files.

The 18:12 Korea time document checkpoint passed 109 app tests, 152 native
reference tests and strict GNU x64 Clippy. The x64 portable ZIP is preserved in
target/verification/checkpoint-documents-menu-stream-session-18-12. Native x64
checks cover cross-volume rename and replacement, cancellation and target races,
the File menu and untitled naming, bounded Shift-JIS reads, failed startup
recovery, and original-header plugin behavior. Local and loopback SMB tests
confirm that approved saves remove temporary staging, and the original 8.4.6
app round-trips BMP paths and cloned view state through legacy XML. The old
app cannot reopen standards-compliant XML references for supplementary paths.

The 18:20 Korea time x64-only checkpoint passed 115 app tests, 152 native
reference tests and strict Clippy. The x64 ZIP in
target/verification/checkpoint-document-x64-policy-18-20 was extracted and
launched. Native checks covered automatic legacy encoding detection, opt-out
and preference persistence, startup recovery plugin notification order, and
supplementary file names imported from old session XML. The package documents
the 64-bit Windows support policy.

The 18:27 Korea time x64 document checkpoint passed 118 app tests and
strict Clippy. Native checks covered bounded loading of large BOM-marked
UTF-8 documents, malformed-tail rejection without opening a partial tab,
recent-file order and cloned view closure, and all five close scenarios
after a recovery write failure. The x64 ZIP is preserved in
target/verification/checkpoint-document-x64-loader-recent-close-18-27.

The 18:35 Korea time x64 document checkpoint passed 120 app tests and
strict Clippy. Native checks covered detached UTF-16 LE/BE loading,
unavailable and deleted files excluded from recent history, real Save As
and Save a Copy, and opening or moving a saved document into a separate
instance while preserving the exact path, profile, caret and language.
The x64 portable ZIP is preserved in
target/verification/checkpoint-document-x64-functions-18-35.

The 19:11 Korea time x64 recovery checkpoint passed 121 app tests and
strict Clippy. JSON checkpoints stream to the staged file and enforce the
limit on serialized bytes. A failed oversized write preserves the prior
checkpoint. Eight native scenarios verified the original corruption-backup
fallback, relocated dirty sidecars, clone state, and precedence and failure
handling. The original XML files are preserved when recovery migrates to JSON.

The 19:53 Korea time x64 recovery checkpoint passed 125 app tests, strict
Clippy, and 21 native startup and shutdown scenarios. Startup resolves exact
approved backup references before relocated names. It also reads the selected
profile's original `cloud/choice` for exact timestamped backups in an ordinary
local cloud settings directory. Named imports retain their existing approved
roots. Backup reads verify the open file and reject conflicting clone recovery
references. Automatic JSON saves recheck the destination before replacement.

The 20:00 Korea time x64 recovery checkpoint passed 127 app tests and
strict Clippy. Automatic recovery produces an owned legacy XML mirror with
adjacent per-document sidecars and retains the previous generation. Native
tests verified periodic generation, continued JSON writes while the mirror
was locked, retention, clean checkpoint behavior, and preservation of
imported originals. A private original Notepad++ 8.4.6 startup restored the
exact unsaved Korean text from the generated XML and backup. Raw plugin
buffers remain recoverable by NoteX. The protected-save transaction was
verified separately in six x64 NTFS scenarios. It has no elevated entry point
in the unsigned per-user release.

Later x64 acceptance connected the protected-save transaction to a minimal
UAC helper in the signed 0.1.1 build. Only immutable anonymous memory crosses
the process boundary; the helper verifies the actual parent image and original
save-target state before replacement. Real administrator consent saved exact
UTF-16 bytes while preserving both editor views and undo; declining the app
prompt retained the dirty document and original disk bytes. Local disks and
encoded payloads up to 1 GiB were supported at that checkpoint.

The 0.1.8 helper uses immutable 8 MiB sections instead of a whole encoded
packet. GNU/MSVC actual encoders and child receivers pass above 1 GiB. A
Seizia-signed x64 app passes human UAC cancellation and approval, exact SHA256
of a 1,073,750,020-byte UTF-16LE file, shared document identity and Undo/Redo.
Section backing remains proportional to output size; this is a bounded mapped
view, not an 8 MiB whole-app memory claim. The existing local-path policy remains.
See [1–3 acceptance](REMAINING_123.md) for final build and signed package evidence.
