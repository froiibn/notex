use std::{fs, path::Path};
pub fn replace(source: &mut String, repository: &Path, output: &Path) {
    let mut original = String::new();
    let mut ported = String::new();
    for (signature, replacement) in [
        (
            "bool CellBuffer::UTF8IsCharacterBoundary(Sci::Position position) const",
            BOUNDARY,
        ),
        (
            "void CellBuffer::RecalculateIndexLineStarts(Sci::Line lineFirst, Sci::Line lineLast)",
            RECALCULATE,
        ),
    ] {
        let start = source
            .find(signature)
            .expect("original cell measurement method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("end original cell measurement method")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        ported.push_str(replacement);
        ported.push('\n');
        source.replace_range(start..end, replacement);
    }
    let reference = fs::read_to_string(repository.join("scintilla/src/CellBuffer.cxx"))
        .expect("read original width calculation")
        .replace("\r\n", "\n");
    let start = reference
        .find("CountWidths CountCharacterWidthsUTF8(")
        .expect("original UTF8 width calculation");
    let end = start
        + reference[start..]
            .find("\n}\n")
            .expect("end UTF8 width calculation")
        + 2;
    fs::write(
        output.join("notex_reference_cell_measure_widths.inc"),
        &reference[start..end],
    )
    .expect("write original UTF8 widths helper");
    fs::write(output.join("notex_reference_cell_measure.inc"), original)
        .expect("write original cell measurement fixture");
    fs::write(output.join("notex_cell_measure_adapter.inc"), ported)
        .expect("write migrated cell measurement fixture");
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
}
const BOUNDARY: &str = r#"
extern "C" bool notex_cell_character_boundary(unsigned char) noexcept;
bool CellBuffer::UTF8IsCharacterBoundary(Sci::Position position) const {
	assert(position >= 0 && position <= Length());
	return notex_cell_character_boundary(substance.ValueAt(position));
}
"#;
const RECALCULATE: &str = r#"
using NotexCellMeasureCall = bool (*)(void *,int,Sci::Position,Sci::Position,Sci::Position *) noexcept;
extern "C" void notex_cell_recalculate_index(void *,NotexCellMeasureCall,Sci::Line,Sci::Line) noexcept;
void CellBuffer::RecalculateIndexLineStarts(Sci::Line lineFirst, Sci::Line lineLast) {
	struct Context {CellBuffer &cells;std::string text;CountWidths widths;std::exception_ptr failure;};
	Context context{*this,std::string{},CountWidths{},{}};
	const auto native=[](void *opaque,int operation,Sci::Position a,Sci::Position b,Sci::Position *result) noexcept {
		auto &context=*static_cast<Context *>(opaque);
		if(context.failure) return false;
		try {
			switch(operation) {
			case 0:*result=context.cells.LineStart(a);break;
			case 1:
				context.text.resize(b);
				context.cells.GetCharRange(context.text.data(),a,b);
				context.widths=CountCharacterWidthsUTF8(context.text);break;
			case 2:context.cells.plv->SetLineCharactersWidth(a,context.widths);break;
			}
			return true;
		}catch(...){context.failure=std::current_exception();return false;}
	};
	notex_cell_recalculate_index(&context,native,lineFirst,lineLast);
	if(context.failure) std::rethrow_exception(context.failure);
}
"#;
