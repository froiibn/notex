# Native engine migration — item 10

> This is the record of the migration that kept C++ for the engine's classes. Since
> 2026-12-13 the product uses the Rust engine in `src/sci/` instead, and on 2026-12-15 the
> C++ and the comparisons described here were deleted. See `CPP_REMOVAL_PLAN.md`.

Status: **complete — functional runtime algorithms/policies and Windows x64 acceptance, 2026-11-26**.
This is the engine migration milestone; other application backlog categories remain separate.
C++ remains for class/vtable/plugin ABI, typed object/container ownership, RAII and
native exceptions, Windows/COM/graphics/CRT primitives, generic value operators
and C++17 constant evaluation. This is not a claim that all C++ files were removed.
Vendor `scintilla/` and `lexilla/` were not modified; original implementation TUs
are excluded from the product.

## Final acceptance — batch 24

- GNU x64: **167 application + 411 native reference tests passed, zero failures**.
- MSVC x64 static CRT: **167 + 411 passed, zero failures**.
- Exact normal local release command passed:
  `cargo build --locked --release --manifest-path rust-port/Cargo.toml`.
- All **187 production sources and 124 effective headers** match across the fresh
  GNU test, MSVC test and normal MSVC builds. Actual preprocessing confirms the
  generated OptionSet/count headers; repeated LexerModule generation is stable.
- Separate review covered all 125 effective lexer TUs and retained native boundaries.
- Seven actual DLL/runtime gates passed on their first final attempt: 66 lexer IDs /
  198 edit/Undo snapshots, five priority-language samples, external MSVC lexer
  lifecycle, preferences/RTL, Finder, regex **310 / 2,144** and completion
  **360 / 2,520** exact snapshots. The completion API fixture fixes host position
  and clears only its private thread keyboard focus; actual focus-loss cancellation
  remains separately covered. Assertions were retained.
- Canonical executable imports OS libraries only. Application and setup embedded
  ICOs match the approved seven-frame asset exactly.
- Application, install script and setup have verified **Seizia** Azure signatures
  with Microsoft timestamps. Clean installation and real signed **0.1.6 → 0.1.7**
  update, installed application launch, repeated removal, private-file preservation
  and tamper/unsigned/foreign-publisher rejection all passed.
- Legacy seven-member packages/ownership records and the new eleven-member format
  have exact-set compatibility and rollback checks in PowerShell 7 and 5.1.

Canonical signed executable: `target/release/NoteX.exe`.
Unsigned immutable runtime SHA256: `E8F5DBCCC5D85C18DC15C7BF5E3B7D203A7B94FE4202EC4477F00E9469AA0B25`.
Signed canonical SHA256: `12281C33ECDE0D3D9874B50905F6F593E3B75D87605E09CAABCD8A526B13C579`.
Local signed installer: `target/dist/azure/notex-release-0bf63f214eb140cd94bd45846bc0bb5c/notex-0.1.7-windows-x64-setup.exe`.
Acceptance index: `target/verification/native-engine-x64/final-acceptance.json`.
Runtime report: `target/verification/native-engine-x64/runtime24/results/runtime-gates-batch24.json`.
Final core review: `target/verification/core-final-audit/FINAL-NO-KNOWN-UNCLOSED-CORE-ALGORITHMS.json`.

The rejected initial combined MSVC batch 23 run exposed test-only paint mock ODR
collisions. Both link orders reproduced the heap corruption; unique mock namespaces
and a real Action definition fixed it. Batch 24 fully reran both compilers. Failed
or concurrency/geometry-interrupted live attempts remain recorded and are not
counted as acceptance passes.

ARM64 remains in the 64-bit release matrix; actual execution here was x64.
Nothing was uploaded or published publicly.

## Historical checkpoints

The following records describe their state at that time. Pending/unsigned/in-progress
statements below are superseded by the final acceptance above.


Status: **in progress, not complete**. The last signed release remains 0.1.6.
This document records development checkpoints, not a release acceptance claim.
Vendor directories `scintilla/` and `lexilla/` remain unchanged.

Latest integration, 2026-11-26: batch 23 GNU Windows x64 passed **167 application
and 411 native reference tests**. The integrated MSVC static-runtime test run
and final normal release/runtime/package acceptance are still pending.
Batch 22b previously passed 167 / 404. All seven final groups are wired:
SparseState traversal; HTML constructor variants; Ave/GAP/Csound initial styles;
streamed document counting; Editor dispatch/line-join arithmetic; CellBuffer
line endings and layout coordinates; complete fold-child styling scheduling.
Independent GNU/MSVC comparisons include an 8,589,934,611-byte virtual stream,
native allocation/exception behavior and exact callback schedules.

The batch 23 core audit uses the actual **187 production inputs** and **124
reachable effective headers**, rather than stale output globs. It found no
unclosed identified core domain algorithms after manual classification. Actual
preprocessing confirmed generated OptionSet and count headers take precedence.
The 125 effective lexer translation units were reviewed separately. Retained
C++ boundaries cover ABI, typed ownership/containers, exception unwinding,
SDK/COM/graphics dispatch and constant-evaluation compatibility. These reviews
do not replace final build and live acceptance. Earlier pending statements
below are historical checkpoints, superseded by this latest status.

The first combined MSVC batch 23 run is **rejected**: application tests passed,
but two paint oracle TUs declared incompatible mock classes in the same named
namespaces. Pair-linking them in opposite orders reproduced the exact heap
corruption; unique EditView paint namespaces fixed both orders in GNU/MSVC.
A separate unused fake Action type was replaced with the real CellBuffer header.
No test cases/assertions were removed. Full batch 24 rebuilds are required.
Repeated header generation also now resets LexerModule from its pristine input;
eight composed pipeline repetitions match the fresh MSVC header byte-for-byte.

Latest accepted regression checkpoints: batch 17 **167 application / 330 native
reference tests**; batch 18b **167 / 340**. Editor defaults, all notifications,
Selection/Indicator runtime headers, platform DPI, sparse vectors and core
character headers are included. Batch 18 initially exposed an oracle wiring
mistake: a header-pinning rule also redirected three port namespaces to vendor
headers. Those port includes are corrected; only original/reference namespaces
are pinned. The passing 18b run uses independently generated port headers.

Batch 19 passed **167 application / 354 native reference tests** and the exact
MSVC static-runtime release build. Its immutable executable is
`target/verification/native-engine-x64/batch19/notex.exe`, SHA256
`943D44D8FB99B94FFF8B0E55F448F83CFD721B74F47705685A27BC210C2E7BA8`.
The actual completion DLL gate passed **360 cases / 2,520 snapshots** against
signed 0.1.6 (report `target/verification/autocomplete-live/report-msvc19.json`).
It checks selection/completion/Undo, popup drawing, all rendering technologies,
ordering/case, images, minimum/maximum/hit tests, wheel and resizing.
Batch 19 adds complete
CallTip, AutoComplete/ListBox, scaled storage, change-stack, annotation and
GDI draw controllers, D2D state/basic drawing, and platform resources/geometry.
Test-only Windows includes, native int-zero success conventions and the
original CallTip namespace's Window stubs were corrected during integration.
No failed integration attempt is counted as a passing checkpoint.

Batch 20 integrates the remaining change-log, image and small storage controllers;
Geometry.h runtime arithmetic/colour policies; platform cursor drawing and
registry policy; D2D bitmap/text/font/inline object policies. A final effective
source audit found the previously missed EnsureLineVisible implementation;
its new Rust controller passed 110,592 original recursive folding/scrolling,
mutation and failure traces in each compiler. Combined 20 regression is running.
Integration caught an FFI symbol collision with the existing lexer substring
copy API; the new range validator now has the distinct
`notex_lexer_adapter_valid_range` name. The cursor test loads its test D2D factory
dynamically, matching the product's optional SDK binding without adding a
product import dependency. Failed integration attempts are not accepted gates.

The final effective-body audit also found remaining PerLine lookups/metadata,
UndoHistory, margin-marker drawing, ViewStyle construction and engine defaults.
These are being closed with dedicated original comparisons. In particular,
the margin shape/text/image/custom/folding controller now passed 230,400
original callback/mutation/failure traces in both compilers before integration.
`engine/native_surface_abi_review.json` enumerates the actual remaining native
surface boundaries; the D2D global pass is validated but still awaits wiring.

Batch 20c is accepted: **167 application / 374 native reference tests** and the
exact MSVC static-runtime release build. Immutable unsigned executable:
`target/verification/native-engine-x64/batch20/notex.exe`, SHA256
`0382C8395E0DF862EA9ACA33B9578D9AAAE898BC7445296DEC76DF93EAD97CA8`.
Live Windows gates passed 66 lexer IDs / 198 edit/Undo snapshots; all five
priority language samples; an actual external MSVC lexer DLL; preferences/RTL;
Finder selection/stale-file/bookmark Undo; regex 310 / 2,144 and completion
360 / 2,520 snapshots. Reports/logs use the `batch20` suffix.

Batch 21 integrates 19 additional reference gates, including all remaining
UndoHistory, PerLine metadata/search, constructor, range, pointer and position
policies, D2D global policies and common lexer header/access/base/word-list
controllers. Its first run passed 167 / 393. A test-only global mock XPM type
was replaced with the actual image header to prevent an ODR conflict with the
product's native deleter instantiations; repeat 21b acceptance is required and
currently running. This fixture correction does not alter product image code.
Root scalar line-length comparison also verified the GNU/MSVC operand-order
difference under a mutating callback; the Rust controller preserves each.
The final wrap-adapter group and derived lexer controllers remain pending the
next integration, so item 10 is still open.

Batch 16 supersedes the pending regression statements below: full GNU
Windows x64 regression passed **167 application / 321 native reference tests**,
then the exact local release command passed with MSVC and static CRT. Logs:
`target/verification/native-engine-x64/regression-batch16.log` and
`msvc-batch16.log`. Immutable unsigned development executable:
`target/verification/native-engine-x64/batch16/notex.exe`, SHA256
`D2962113BF06EBEF88E1D59FC6824072139A2C32BEEF55A4347CB71A02FA69F5`.
Live acceptance passed 66 lexer IDs / 198 open-edit-undo snapshots, priority
C/C++/HTML/XML/PHP/Python, actual external MSVC lexer DLL, preferences/RTL,
Finder selection/stale-file/bookmark Undo, and actual SCI regex 310 cases /
2,144 API/capture/replacement/Undo snapshots. Each has a batch16 log/report.

Batch 15 passed 167 / 309; batch 14 passed 167 / 300; batch 13 passed
167 / 289. Rendering creation tests subsequently exposed an early retained
technology read across a client-rectangle/scale callback. The fixed order
passed **2,621,440** original cases in GNU and MSVC and is accepted in 15/16.
PaintDC/WndPaint/CTPaint and rendering-parameter dispatch passed 92,553
target-loss/lifetime/mutation/failure cases per compiler before integration.
Windows render lifecycle/target priority/scaled geometry (67,328 cases) and
monitor/contrast/DPI/allocation/COM refresh (344,064 cases) are also integrated.

Still open: accepting batch 20 and subsequent groups, D2D global
support, the additional core methods above, effective lexer adapters/headers and the final whole-product
native boundary audit. Native API,
container ownership, fixed POD records and constexpr-only expressions are
separate boundaries, not a waiver for these remaining runtime algorithms.

Latest checkpoints: batch 11 passed 167 application / 263 native reference
tests; batch 12b passed 167 / 277 (logs under
`target/verification/native-engine-x64/`). Batch 12 initially failed in a
generator because TransformLineEnds already had a Rust-backed adapter. The
replacement now preserves the previous oracle and char-pointer overload,
and uses native string append/push allocation timing with a Rust controller.

Batch 13 is integrated; its expanded genuine Editor oracle passed 4,988
message scenarios, comparing original whole handlers against actual current
Editor objects, complete output buffers, document/selection/property state,
and macro/notification traces. All 721 message routes now have Rust control
flow, including scoped native storage for Undo/string/selection lifetimes.
Full 13 regression is running; this is not whole-item acceptance. New groups
also include full FindText control, clipboard metadata, viewport/header and
RunThreads policy, and Windows caret/cursor/region/codec/fold/COM control.

Not yet integrated: Windows render-basic recovery/resize/full-paint/DC
controllers passed 245,760 original scenarios in both GNU and MSVC x64,
and both real Windows translation units compiled. Further rendering,
Windows messages, Editor paint/notifications/editing, and lifecycle/default
and support-header audits remain open. Final release/package signing has
not started; the current executable remains unsigned development output.

## Validated and integrated development batch 1

- SparseState index/search/merge decisions; generic native value ownership and
  exception-containing comparisons remain in the C++ ABI adapter.
- SubStyles/WordClassifier maps and allocation/identifier policies in Rust.
- Integral runtime CharacterSet helpers in Rust. C++17 constant evaluation and
  generic user-defined type operator contracts retain required native adapters.
- Exact uchardet statistical/state-machine port and EncodingMapper in Rust;
  all original detector/mapper C++ compilation removed from the product.
  GNU and MSVC compare 68,008 detector cases, 60,253 table scalars, 19 f32
  ratios, 735 aliases and the complete u16 reverse mapping domain.
- Selection multi-range queries, compaction, duplicate removal, truncation,
  session parsing/formatting and tentative selection policy in Rust. Native
  vector/string allocation and exceptions remain outside Rust frames.
- UTF-16 document iterator and regex continuation/range/empty-match policies.
- CellBuffer style-byte updates and gap splitting.

Full GNU Windows x64 regression: **167 app tests, 170 native reference tests**.
Log: `target/verification/native-engine-x64/regression-batch1.log`.
Dedicated new components also passed MSVC static-CRT comparisons.

## Validated and integrated development batch 2

- EditModel/ModelState policies (native constructor/destructor ownership kept).
- LineStartIndex and LineVector algorithms with native Partitioning storage.
- CellBuffer insert/delete/undo/redo sequencing and live callback re-reads.
- UniqueString copy and interning lookup policy, using native allocation and
  vector/unique_ptr ownership to preserve pointer lifetime and allocation errors.
- KeyMap default initialization, ordering and missing-key policy. The native
  std::map remains the typed container/API view; lookup complexity is retained.
  ScintillaBase is copied into build output to use the same generated KeyMap
  header as the other product translation units; its algorithms remain pending.
- Boost-compatible replacement formatter, including captures, conditionals,
  escapes and case conversion; 240,000 generated templates per compiler.

All these components passed dedicated GNU/MSVC x64 comparisons before integration.
Full GNU Windows x64 regression: **167 app tests, 177 native reference tests**.
Log: `target/verification/native-engine-x64/regression-batch2.log`.
The unsigned development executable uses version 0.1.7; it is not a signed release.
KeyMap's C++-only original oracle explicitly declares throwing C-linkage calls
`noexcept(false)` because MSVC `/EHsc` otherwise assumes they cannot throw.
Fault injection macros are standalone-only and must not be set in Cargo's
combined native reference harness.

## Required remaining work

Development batch 6 passed full GNU regression: **167 app / 218 native
reference tests**, log `target/verification/native-engine-x64/regression-batch6.log`.
MSVC static-CRT product build passed, followed by live66/198 snapshots,
priority-five languages, actual external MSVC lexer DLL, preferences/RTL and
Finder selection/stale-file/bookmark+undo smoke tests. Immutable copy:
`target/verification/native-engine-x64/batch6/notex.exe`, SHA256
`BF8FA52653A6A05CD6BE9473A029C8E302B783049E98ADB9B74FF32661019B8E`.
It is **unsigned 0.1.7 development**, not the last signed release. Its imported
dependencies are OS libraries only (no dynamic MSVC/UCRT runtime), and its
embedded ICO matches the approved multi-frame asset exactly. Library members
show `rust_regex_search` and no original Boost matcher/detector objects.
Actual Windows SCI regex message comparison against signed 0.1.6 passed:
**310 cases / 2,144 API/capture/replacement/Undo snapshots identical**,
`target/verification/regex-live-msvc-batch6.json`. It exercises FINDTEXT,
FINDTEXTFULL, SEARCHINTARGET, GETTAG, REPLACETARGETRE, repeated empty matches,
CRLF/backward ranges, edits+Undo, UTF-8/ANSI/949, recursion/subroutines, compile
errors, embedded NUL and a 2MiB document. The fixture uses a real static-MSVC
plugin DLL inside isolated copies of both apps.

Batch 8 passed full GNU regression: **167 app / 236 native reference tests**,
then the MSVC static-CRT release build. Live66/198, priority-five languages,
actual MSVC external DLL, preferences/RTL, Finder and actual SCI regex
310/2,144 all passed against that canonical executable. Immutable MSVC copy:
`target/verification/native-engine-x64/batch8/notex.exe`, SHA256
`2FC3C8465378120F29CE5C060F1056FB396EE60F9C0AB962C1916E35E25A1518`.
Its approved embedded ICO and absence of dynamic MSVC/UCRT dependencies were
verified. It remains unsigned 0.1.7 development.

Batch 9 is wired. Its product C++ and Rust compile, but combined reference
linking found duplicate generic Windows fixture globals/shims. File-unique
fixture namespaces are being applied before the next full regression; this
is not a passed batch. It adds full base completion-start/message dispatch,
Windows drag/drop/clipboard/paste, Editor input/indent, and further caret/EOL/
fold/indicator rendering. No whole-item completion is implied.

Batch 10b supersedes the pending batches 9/10 integration: full GNU
regression passed **167 app / 254 native reference tests**. The duplicate
Windows fixture names and sort oracle feature gate are corrected. All
combined reference archives link and run successfully. MSVC product build
for this batch is in progress. New sort compatibility has separate GNU/MSVC
identity-permutation gates (7,600 cases) and 22 tracked in-place sort calls
over up to 65,536 records with zero allocations. Its required complete
license notices are now included by the portable packaging manifest.
Whole item 10 remains incomplete: the precise Editor and Windows inventories
still identify meaningful native bodies, and EditView has three remaining
large bodies at the last inventory checkpoint.

Batch 7 passed full GNU regression: **167 app / 230 native reference tests**.
Log: `target/verification/native-engine-x64/regression-batch7.log`. It adds the remaining
Document constructor/default/options/status/word decisions and the old decoder
adapter's controllers, CountWidths/SplitView/ChangedRange header policies,
Windows key/drag/drop/horizontal-range policies, 13 base shell/IME/notification
methods, 25 LexState instance guards/defaults/notifications, Editor caret/
selection/positioning and EditView selection painting/guides/line drawing.
Original-side CellBuffer header includes are pinned to the untouched vendor
header. New header generation always starts from vendor input, so reruns retain
independent oracles and do not duplicate ABI declarations.

Validated in batch 8: full CallTipShow style,
placement and display control (GNU/MSVC 5,096 traces, native RAII unwind timing,
real-header MSVC object); Windows scroll/message and clipboard FORMATETC/drag
policies; Editor rectangular expansion; EditView annotation and block caret.
Further groups remain in development. Do not equate this queue with completion.

Additional root files ready and validated standalone for the next batch:
`scintilla_base_completion_start` (wired in batch 9: Rust module, source generator, native typed
adapter and original fixture). Full AutoCompleteStart single-choice scanning,
show/scroll/style sequencing, initial and desired popup geometry now run in Rust.
GNU and static-MSVC compare **67,584** list/null/entered-length/style/geometry/
reentrancy/exception traces; real-header MSVC production object compiles. Native
standard string_view bounds checking, optional string/ListOptions ownership and
AutoSurface scoped measurement remain outside Rust. No Rust borrow of the
list survives a native callback. Its batch 9 combined acceptance remains pending.

New root group validated and queued: SpecialRepresentations map mutation,
lookups and byte/CRLF/style/colour metadata policy. GNU/static-MSVC compare
24,000 mixed operations, leading-zero key aliases, counter wrap behavior and
allocation-failure state; real-header production object compiles. Native map/
string ownership remains unchanged. Remaining PositionCache BreakFinder
algorithms and other Editor/Windows/View policies are still explicit work.

Batch 3 integrated GNU regression passed: **167 app / 187 native reference tests**.
It includes full ViewStyle and MarginView policies, cell history/measurement/
basic edits/range controls/style setters, document brace/style traversal and
adaptive timing, and six completion/input policies. Batch 3's MSVC static-CRT
product passed live66/198,
priority-five, actual external lexer DLL and preferences/RTL smoke checks.

Development batches 4/5 are wired, regression is in progress. They include
Document LexInterface, styling/watchers/mutation/undo/annotations/configuration/
markers, SplitVector/Partitioning generated headers (plus combined RunStyles
comparison), EditView state/hit/measurement/layout/styled text/fill, four more
completion policies, LineTabstops, document Range/ForwardRange and sequence
policies, full LineLayoutCache placement/invalidation, and Editor keyboard
commands. Each new group passed dedicated GNU and MSVC x64 comparisons.
Batch 4 found duplicate tab-stop symbols in the old partial adapter; this was
removed and the new oracle now reads the untouched vendor source directly.
Batch 5 initially lacked the regex fixture ABI include; the generator now
copies that header and regression is running again (batch5b log).
The canonical development executable is not a signed release.

The compatible Rust regex parser/backtracking VM and document controller are
now wired into production, replacing the Boost matcher translation units.
Dedicated GNU/MSVC gates passed 12,190 accepted cases; the expanded controller
also compares all fixture byte endpoint ranges, UTF-8/ANSI/949, capture and
replacement continuation and 4MiB documents without duplicating the document.
Two MSVC ANSI trait cases have proven original uninitialized-tail behavior;
the Rust implementation uses deterministic initialized data. Nonterminating
original malformed-UTF8 replacement ranges are excluded explicitly, with
matching still compared. Full product regression and live validation remain
required before acceptance.

Validated in batch 6: remaining LineLayout lifecycle,
accumulated positions, ScreenLine counting/tab positions, SignificantLines
(12,000 reentrant position scenarios plus GNU/MSVC real-header compilation);
Document character/DBCS and indentation controllers; Editor scroll/navigation;
EditView decoration. Further native algorithm inventory is still active.

- Product regression and live acceptance of the compatible Rust pattern
  parser/matcher. A direct fancy-regex substitution failed 86/222 cases and
  is not used in production.
- Remaining Document algorithms and state transitions.
- Remaining Editor command/input/selection/scrolling and dispatch policies.
- Remaining EditView/MarginView layout, drawing orchestration and hit testing.
- ScintillaBase completion/call-tip/context/menu orchestration algorithms.
- Other reachable native support/header algorithms found by the build audit.
  CountWidths/SplitView helpers and residual layout methods are not exempted
  as mere native ownership. SplitVector/Partitioning, RunStyles, LineLayoutCache
  and LineTabstops now have Rust algorithms, with product acceptance pending.
- Review Windows-specific implementation: retain only necessary OS/graphics/
  vtable/storage calls and migrate remaining nontrivial policy/iteration.
- Final MSVC x64 product build, original/live regressions, real DLL tests and
  signed package lifecycle validation. Keep ARM64 configuration; no x86 builds.

ABI/storage ownership is not a waiver for native algorithms: substantial
generated Editor/View/ScintillaBase implementations remain residual.
Do not check off item 10 until the remaining reachable algorithm inventory and
final acceptance checks have passed.
