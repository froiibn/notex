use std::path::Path;

/// Compile the original editor window (ScintillaWin.cxx) with all of Scintilla that it
/// needs, unchanged, as the oracle for the Rust port in `src/sci/win32/scintilla_win`
/// (`tests/sci_scintilla_win_oracle_reference.rs`). Surfaces, fonts, Direct2D and the Hanja
/// dictionary are the harness's. Defining `Scintilla` renames its namespace so it cannot
/// meet the product's adapted copies or the other reference archives, and the names
/// outside it are renamed one by one.
pub fn build(repository: &Path, manifest: &Path, native: &cc::Build) {
    let tests = manifest.join("tests");
    let harness = tests.join("native_sci_scintilla_win_oracle.cxx");
    let platform = tests.join("native_sci_scintilla_win_platform.cxx");
    let editor = tests.join("native_sci_editor_original.cxx");
    let edit_view = tests.join("native_sci_edit_view_original.cxx");
    let system = tests.join("native_sci_scintilla_win_system.h");
    let fake_clock = tests.join("native_sci_fake_clock.h");
    let win32 = repository.join("scintilla/win32");
    let originals = [
        "Geometry.cxx",
        "Style.cxx",
        "Indicator.cxx",
        "LineMarker.cxx",
        "XPM.cxx",
        "ViewStyle.cxx",
        "PositionCache.cxx",
        "UniqueString.cxx",
        "Selection.cxx",
        "DBCS.cxx",
        "CellBuffer.cxx",
        "UndoHistory.cxx",
        "ChangeHistory.cxx",
        "RunStyles.cxx",
        "UniConversion.cxx",
        "Document.cxx",
        "PerLine.cxx",
        "Decoration.cxx",
        "CharClassify.cxx",
        "CaseFolder.cxx",
        "CaseConvert.cxx",
        "CharacterCategoryMap.cxx",
        "CharacterType.cxx",
        "RESearch.cxx",
        "ContractionState.cxx",
        "EditModel.cxx",
        "MarginView.cxx",
        "KeyMap.cxx",
        "AutoComplete.cxx",
        "CallTip.cxx",
        "ScintillaBase.cxx",
    ]
    .map(|file| repository.join("scintilla/src").join(file));
    let list_box = win32.join("ListBox.cxx");
    let included = ["ScintillaWin.cxx", "ScintillaWin.h", "SurfaceD2D.h", "HanjaDic.h", "PlatWin.cxx", "PlatWin.h", "WinTypes.h", "ListBox.h"].map(|file| win32.join(file));
    for file in [&harness, &platform, &editor, &edit_view, &system, &fake_clock, &list_box].into_iter().chain(&originals).chain(&included) {
        println!("cargo:rerun-if-changed={}", file.display());
    }
    let mut base = native.clone();
    base.define("Scintilla", "NotexWinOracle")
        .define("LineVector", "NotexWinOracleLineVector")
        .define("LineStartIndex", "NotexWinOracleLineStartIndex")
        .define("BuiltinRegex", "NotexWinOracleBuiltinRegex")
        .define("ListBoxX", "NotexWinOracleListBoxX")
        .define("PositionCacheEntry", "NotexWinOraclePositionCacheEntry")
        .define("PositionCache", "NotexWinOraclePositionCache")
        .define("g_exceptionMessage", "notexWinOracleExceptionMessage")
        .define("Scintilla_RegisterClasses", "notex_win_oracle_register_classes")
        .define("Scintilla_ReleaseResources", "notex_win_oracle_release_resources")
        .define("NotexOracleClock", "NotexWinOracleClock");
    let force = if base.get_compiler().is_like_msvc() { "/FI" } else { "-include" };
    base.flag(force).flag(&fake_clock);
    let mut window = base.clone();
    window.flag(force).flag(&system);
    window.clone().define("NOTEX_WIN_ORACLE_WINDOW", None).file(harness).compile("notex_sci_scintilla_win_oracle");
    window.file(platform).file(list_box).compile("notex_sci_scintilla_win_platform_oracle");
    // The macro for the fake function also renames `Window::SetCursor`, everywhere.
    base.define("SetCursor", "notex_win_set_cursor");
    base.file(edit_view).file(editor).files(originals).compile("notex_sci_scintilla_win_editor_oracle");
}
