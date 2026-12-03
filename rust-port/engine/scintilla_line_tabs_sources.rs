use std::{fs, path::Path};
pub fn replace(source: &mut String, repository: &Path, manifest: &Path, output: &Path) {
    let start = source
        .find("\nvoid LineTabstops::Init()")
        .expect("original tabstop methods");
    let original = fs::read_to_string(repository.join("scintilla/src/PerLine.cxx"))
        .expect("original tabstop oracle").replace("\r\n", "\n");
    let original_start = original.find("\nvoid LineTabstops::Init()").expect("original tabstop section");
    fs::write(
        output.join("notex_reference_line_tabs.inc"),
        &original[original_start..],
    )
    .expect("write tabstop oracle");
    let header = fs::read_to_string(repository.join("scintilla/src/PerLine.h"))
        .expect("read tabstop class")
        .replace("\r\n", "\n");
    let a = header
        .find("typedef std::vector<int> TabstopList;")
        .expect("native tab list");
    let b = a + header[a..].find("\n};").expect("tab class end") + 3;
    fs::write(output.join("notex_line_tabs_class.inc"), &header[a..b])
        .expect("tabstop class fixture");
    let adapter = manifest.join("engine/line_tabs_adapter.inc");
    println!("cargo:rerun-if-changed={}", adapter.display());
    let adapter = fs::read_to_string(adapter).expect("read tabstop native bindings");
    fs::write(output.join("notex_line_tabs_adapter.inc"), &adapter)
        .expect("write tabstop native fixture");
    source.replace_range(start.., &adapter);
    source.insert_str(0, "#include <exception>\n#include <type_traits>\n");
}
