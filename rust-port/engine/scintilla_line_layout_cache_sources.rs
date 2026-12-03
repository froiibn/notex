use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    let repository = manifest.parent().unwrap();
    let header = fs::read_to_string(repository.join("scintilla/src/PositionCache.h")).unwrap().replace("\r\n", "\n");
    let class = header.find("class LineLayoutCache {").unwrap();
    let end = class + header[class..].find("\n};").unwrap() + 3;
    fs::write(output.join("notex_line_layout_cache_class.inc"), &header[class..end]).unwrap();
    let helpers = source.find("constexpr size_t AlignUp(").unwrap();
    let helpers_end = helpers + source[helpers..].find("constexpr bool GraphicASCII(").unwrap();
    fs::write(output.join("notex_line_layout_cache_helpers.inc"), &source[helpers..helpers_end]).unwrap();
    let first = source.find("size_t LineLayoutCache::EntryForLine(").expect("layout cache entry method");
    let retrieve = first + source[first..].find("std::shared_ptr<LineLayout> LineLayoutCache::Retrieve(").expect("layout cache retrieve");
    let last = retrieve + source[retrieve..].find("\n}\n").expect("layout cache end") + 2;
    fs::write(output.join("notex_reference_line_layout_cache.inc"), &source[first..last]).unwrap();
    let file = manifest.join("engine/line_layout_cache_adapter.inc");
    println!("cargo:rerun-if-changed={}", file.display());
    let adapter = fs::read_to_string(file).unwrap();
    fs::write(output.join("notex_line_layout_cache_adapter.inc"), &adapter).unwrap();
    source.replace_range(first..last, &adapter);
    source.insert_str(0, "#include <exception>\n");
}
