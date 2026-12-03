use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).unwrap();
    replace(&mut source, output);
    fs::write(path, source).unwrap();
}
pub fn replace(source: &mut String, output: &Path) {
    let signature = "bool ScintillaWin::ValidCodePage(int codePage) const";
    let first = source.find(signature).unwrap();
    let last = first + source[first..].find("\n}\n").unwrap() + 2;
    fs::write(
        output.join("notex_reference_windows_leaf.inc"),
        &source[first..last],
    )
    .unwrap();
    let body = "extern \"C\" bool notex_windows_valid_page(int)noexcept;\nbool ScintillaWin::ValidCodePage(int codePage)const{return notex_windows_valid_page(codePage);}";
    source.replace_range(first..last, body);
    fs::write(output.join("notex_windows_leaf_adapter.inc"), body).unwrap();
}
