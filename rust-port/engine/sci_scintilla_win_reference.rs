use std::path::Path;

/// Compile the original editor window (ScintillaWin.cxx) with all of Scintilla that it
/// needs, unchanged, as the oracle for the Rust port in `src/sci/win32/scintilla_win`
/// (`tests/sci_scintilla_win_oracle_reference.rs`). Surfaces, fonts and Direct2D are the
/// harness's, OLE and the Hanja dictionary the test's, but a test may have the original GDI
/// surface draw (`SurfaceGDI.cxx`), which `tests/sci_surface_gdi_oracle_reference.rs` also
/// compares by itself, and likewise the original Direct2D surface (`SurfaceD2D.cxx`,
/// `tests/sci_surface_d2d_oracle_reference.rs`). Defining `Scintilla` renames its namespace so it cannot
/// meet the product's adapted copies or the other reference archives, and the names
/// outside it are renamed one by one.
pub fn build(repository: &Path, manifest: &Path, native: &cc::Build) {
    let tests = manifest.join("tests");
    let harness = tests.join("native_sci_scintilla_win_oracle.cxx");
    let platform = tests.join("native_sci_scintilla_win_platform.cxx");
    let surface_harness = tests.join("native_sci_surface_gdi_oracle.cxx");
    let direct2d_harness = tests.join("native_sci_surface_d2d_oracle.cxx");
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
    let surface = win32.join("SurfaceGDI.cxx");
    let direct2d = win32.join("SurfaceD2D.cxx");
    let included = ["ScintillaWin.cxx", "ScintillaWin.h", "SurfaceD2D.h", "HanjaDic.cxx", "HanjaDic.h", "PlatWin.cxx", "PlatWin.h", "WinTypes.h", "ListBox.h", "SurfaceGDI.h"].map(|file| win32.join(file));
    for file in [&harness, &platform, &surface_harness, &direct2d_harness, &editor, &edit_view, &system, &fake_clock, &list_box, &surface, &direct2d].into_iter().chain(&originals).chain(&included) {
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
    // The harness has functions of these names too, and calls the original ones when a test
    // wants them.
    let mut drawing = window.clone();
    for (name, original) in [
        ("Allocate", "NotexD2dAllocate"),
        ("LoadD2D", "NotexD2dLoad"),
        ("ReleaseD2D", "NotexD2dRelease"),
        ("pD2DFactory", "notexD2dFactory"),
        ("pIDWriteFactory", "notexD2dWriteFactory"),
        ("CreateDCRenderTarget", "NotexD2dCreateDCRenderTarget"),
        ("CreateD3D", "NotexD2dCreateD3D"),
        ("BrushSolidCreate", "NotexD2dBrushSolidCreate"),
        ("GeometryCreate", "NotexD2dGeometryCreate"),
        ("GeometrySinkCreate", "NotexD2dGeometrySinkCreate"),
    ] {
        drawing.define(name, original);
    }
    drawing.file(direct2d_harness).file(direct2d).compile("notex_sci_surface_d2d_oracle");
    window.file(surface_harness).file(platform).file(list_box).file(surface).compile("notex_sci_scintilla_win_platform_oracle");
    // The macro for the fake function also renames `Window::SetCursor`, everywhere.
    base.define("SetCursor", "notex_win_set_cursor");
    base.file(edit_view).file(editor).files(originals).compile("notex_sci_scintilla_win_editor_oracle");
}
