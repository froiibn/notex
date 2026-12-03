use std::{fs, path::Path};
pub fn replace(source: &mut String, repository: &Path, output: &Path) {
    let reference = fs::read_to_string(repository.join("scintilla/src/CellBuffer.cxx"))
        .expect("read original style setters")
        .replace("\r\n", "\n");
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, replacement) in [
        (
            "ChangedRange CellBuffer::SetStyles(Sci::Position position, const char *styles, Sci::Position length) noexcept",
            COPY,
        ),
        (
            "ChangedRange CellBuffer::SetStyleFor(Sci::Position position, Sci::Position length, char value) noexcept",
            FILL,
        ),
    ] {
        let a = reference.find(signature).expect("original style setter");
        let b = a
            + reference[a..]
                .find("\n}\n")
                .expect("end original style setter")
            + 2;
        original.push_str(&reference[a..b]);
        original.push('\n');
        let start = source.find(signature).expect("style setter");
        let end = start + source[start..].find("\n}\n").expect("end style setter") + 2;
        source.replace_range(start..end, replacement);
        ported.push_str(replacement);
        ported.push('\n');
    }
    let start = source
        .find("ChangedRange CellBuffer::SetStyles(")
        .expect("style setter ABI position");
    source.insert_str(start, DECLARATIONS);
    fs::write(
        output.join("notex_reference_cell_style_apply.inc"),
        original,
    )
    .expect("write original setter fixture");
    fs::write(output.join("notex_cell_style_apply_adapter.inc"), ported)
        .expect("write migrated setter fixture");
}
const DECLARATIONS: &str = r#"
struct NotexCellStyleResult {Sci::Position start,end;};
using NotexCellStylePointer = char *(*)(void *,Sci::Position) noexcept;
extern "C" NotexCellStyleResult notex_cell_apply_styles(void *,NotexCellStylePointer,bool,Sci::Position,Sci::Position,Sci::Position,const char *,Sci::Position,unsigned char,bool) noexcept;
"#;
const COPY: &str = r#"
ChangedRange CellBuffer::SetStyles(Sci::Position position, const char *styles, Sci::Position length) noexcept {
	const auto pointer=[](void *opaque,Sci::Position at) noexcept {return &static_cast<CellBuffer *>(opaque)->style[at];};
	const auto changed=notex_cell_apply_styles(this,pointer,hasStyles,style.Length(),style.GapPosition(),position,styles,length,0,false);
	return {changed.start,changed.end};
}
"#;
const FILL: &str = r#"
ChangedRange CellBuffer::SetStyleFor(Sci::Position position, Sci::Position length, char value) noexcept {
	const auto pointer=[](void *opaque,Sci::Position at) noexcept {return &static_cast<CellBuffer *>(opaque)->style[at];};
	const auto changed=notex_cell_apply_styles(this,pointer,hasStyles,style.Length(),style.GapPosition(),position,nullptr,length,static_cast<unsigned char>(value),true);
	return {changed.start,changed.end};
}
"#;
