use std::{fs, path::Path};
/// Append after other CellBuffer transformations, which capture original types.
pub fn replace(source: &mut String, output: &Path) {
    let start = source
        .find("struct CountWidths {")
        .expect("CountWidths type");
    let end = start
        + source[start..]
            .find("\nclass ILineVector {")
            .expect("CountWidths end");
    let mut body = source[start..end].to_owned();
    fs::write(output.join("notex_reference_cell_width_type.inc"), &body)
        .expect("width type oracle");
    for (signature, value) in [
        (
            "CountWidths operator-() const noexcept",
            "const auto widths=notex_cell_width_negate(countBasePlane,countOtherPlanes);return CountWidths(widths.first,widths.second);",
        ),
        (
            "Sci::Position WidthUTF32() const noexcept",
            "return notex_cell_width_units(countBasePlane,countOtherPlanes,false);",
        ),
        (
            "Sci::Position WidthUTF16() const noexcept",
            "return notex_cell_width_units(countBasePlane,countOtherPlanes,true);",
        ),
        (
            "void CountChar(int lenChar) noexcept",
            "notex_cell_width_character(&countBasePlane,&countOtherPlanes,lenChar);",
        ),
    ] {
        method(&mut body, signature, value);
    }
    let replacement = format!("{WIDTH_DECLARATIONS}\n{body}");
    source.replace_range(start..end, &replacement);
    fs::write(
        output.join("notex_cell_width_type_adapter.inc"),
        replacement,
    )
    .expect("width type adapter");
}
pub fn generate_header(repository: &Path, output: &Path) {
    let path = output.join("CellBuffer.h");
    let mut source = fs::read_to_string(repository.join("scintilla/src/CellBuffer.h"))
        .expect("CellBuffer header")
        .replace("\r\n", "\n");
    let start = source.find("struct SplitView {").expect("SplitView header");
    let end = source
        .find("\nclass CellBuffer {")
        .expect("cell header view end");
    let mut types = source[start..end].to_owned();
    fs::write(output.join("notex_reference_cell_view_types.inc"), &types)
        .expect("cell header original types");
    for (signature, value) in [
        (
            "bool operator==(const SplitView &other) const noexcept",
            "return notex_cell_view_equal({segment1,length1,segment2,length},{other.segment1,other.length1,other.segment2,other.length});",
        ),
        (
            "char CharAt(size_t position) const noexcept",
            "return notex_cell_view_at({segment1,length1,segment2,length},position);",
        ),
        (
            "bool Empty() const noexcept",
            "return notex_cell_changed_empty(start);",
        ),
        (
            "void Merge(const ChangedRange &cr2) noexcept",
            "const auto merged=notex_cell_changed_merge(start,end,cr2.start,cr2.end);start=merged.first;end=merged.second;",
        ),
    ] {
        method(&mut types, signature, value);
    }
    let replacement = format!("{VIEW_DECLARATIONS}\n{types}");
    source.replace_range(start..end, &replacement);
    fs::write(
        output.join("notex_cell_view_types_adapter.inc"),
        replacement,
    )
    .expect("cell view type adapter");
    fs::write(path, source).expect("cell view header");
}
fn method(source: &mut String, signature: &str, body: &str) {
    let start = source.find(signature).expect("cell type method");
    let end = start + source[start..].find("\n\t}").expect("cell type method end") + 3;
    source.replace_range(start..end, &format!("{signature} {{\n\t\t{body}\n\t}}"));
}
const WIDTH_DECLARATIONS: &str = r#"
struct NotexCountWidthPair {Sci::Position first,second;};
extern "C" NotexCountWidthPair notex_cell_width_negate(Sci::Position,Sci::Position) noexcept;
extern "C" Sci::Position notex_cell_width_units(Sci::Position,Sci::Position,bool) noexcept;
extern "C" void notex_cell_width_character(Sci::Position *,Sci::Position *,int) noexcept;
"#;
const VIEW_DECLARATIONS: &str = r#"
struct NotexCellTypeView {const char *left;size_t first;const char *right;size_t length;};
struct NotexChangedRangePair {Sci::Position first,second;};
extern "C" bool notex_cell_view_equal(NotexCellTypeView,NotexCellTypeView) noexcept;
extern "C" char notex_cell_view_at(NotexCellTypeView,size_t) noexcept;
extern "C" bool notex_cell_changed_empty(Sci::Position) noexcept;
extern "C" NotexChangedRangePair notex_cell_changed_merge(Sci::Position,Sci::Position,Sci::Position,Sci::Position) noexcept;
"#;
