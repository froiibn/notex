use std::{fs, path::Path};

/// Compile the original window side of the Win32 platform layer, unchanged, as the oracle
/// for the Rust port in `src/sci/win32` (`tests/sci_platwin_oracle_reference.rs`). The
/// harness includes PlatWin.cxx and ListBox.cxx. Defining `Scintilla` renames its
/// namespace so it cannot meet the product's adapted copies or the other reference
/// archives; the classes that the originals define outside it are renamed one by one.
pub fn build(repository: &Path, manifest: &Path, output: &Path, native: &cc::Build) {
    let harness = manifest.join("tests/native_sci_platwin_oracle.cxx");
    let win32 = repository.join("scintilla/win32");
    let window = win32.join("ScintillaWin.cxx");
    let originals = ["Geometry.cxx", "UniConversion.cxx", "XPM.cxx"].map(|file| repository.join("scintilla/src").join(file));
    let included = ["PlatWin.cxx", "PlatWin.h", "WinTypes.h", "ListBox.cxx", "ListBox.h"].map(|file| win32.join(file));
    println!("cargo:rerun-if-changed={}", harness.display());
    println!("cargo:rerun-if-changed={}", window.display());
    for source in originals.iter().chain(&included) {
        println!("cargo:rerun-if-changed={}", source.display());
    }
    // The list box needs one function of ScintillaWin.cxx, which is not part of this.
    let text = fs::read_to_string(&window).expect("read ScintillaWin.cxx").replace("\r\n", "\n");
    let start = text.find("UINT CodePageFromCharSet(").expect("the original CodePageFromCharSet");
    let end = start + text[start..].find("\n}\n").expect("the end of CodePageFromCharSet") + 3;
    fs::write(output.join("notex_platwin_code_page.inc"), &text[start..end]).expect("write CodePageFromCharSet");
    native
        .clone()
        .define("Scintilla", "NotexPlatWinOracle")
        .define("ListBoxX", "NotexPlatWinOracleListBoxX")
        .file(harness)
        .files(originals)
        .compile("notex_sci_platwin_oracle");
}
