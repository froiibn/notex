use std::{fs, path::Path};
pub fn replace(source: &mut String, repository: &Path, output: &Path) {
    let reference = fs::read_to_string(repository.join("scintilla/src/CellBuffer.cxx"))
        .expect("read original basic cell editing")
        .replace("\r\n", "\n");
    let widths_start = reference
        .find("CountWidths CountCharacterWidthsUTF8(")
        .expect("original basic edit UTF8 widths");
    let widths_end = widths_start
        + reference[widths_start..]
            .find("\n}\n")
            .expect("end UTF8 widths")
        + 2;
    fs::write(
        output.join("notex_reference_cell_basic_widths.inc"),
        &reference[widths_start..widths_end],
    )
    .expect("write basic edit widths fixture");
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, insert) in [
        (
            "void CellBuffer::BasicInsertString(Sci::Position position, const char *s, Sci::Position insertLength)",
            true,
        ),
        (
            "void CellBuffer::BasicDeleteChars(Sci::Position position, Sci::Position deleteLength)",
            false,
        ),
    ] {
        let original_start = reference
            .find(signature)
            .expect("original basic cell method");
        let original_end = original_start
            + reference[original_start..]
                .find("\n}\n")
                .expect("end original basic cell method")
            + 2;
        original.push_str(&reference[original_start..original_end]);
        original.push('\n');
        let start = source.find(signature).expect("migrated basic cell method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("end migrated basic cell method")
            + 2;
        let setup = if insert {
            "if (insertLength == 0) return;\n\tPLATFORM_ASSERT(insertLength > 0);\n\tNotexCellBasicContext context{*this,position,insertLength,s,std::string{},CountWidths{},{}};"
        } else {
            "if (deleteLength == 0) return;\n\tNotexCellBasicContext context{*this,position,deleteLength,nullptr,std::string{},CountWidths{},{}};"
        };
        let invoke = if insert {
            "notex_cell_basic_insert(&context,native,position,s,insertLength);"
        } else {
            "notex_cell_basic_delete(&context,native,position,deleteLength);"
        };
        let replacement = format!(
            "{signature} {{\n\t{setup}\n{CALLBACK}\n\t{invoke}\n\tif (context.failure) std::rethrow_exception(context.failure);\n}}\n"
        );
        ported.push_str(&replacement);
        source.replace_range(start..end, &replacement);
    }
    let start = source
        .find("void CellBuffer::BasicInsertString(")
        .expect("basic cell ABI declaration position");
    source.insert_str(start, DECLARATIONS);
    fs::write(output.join("notex_reference_cell_basic.inc"), original)
        .expect("write original basic editing reference");
    fs::write(output.join("notex_cell_basic_adapter.inc"), ported)
        .expect("write basic editing adapter reference");
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
}
const DECLARATIONS: &str = r#"
using NotexCellBasicCall = bool (*)(void *,int,Sci::Position,Sci::Position,const Sci::Position *,size_t,Sci::Position *) noexcept;
extern "C" void notex_cell_basic_insert(void *,NotexCellBasicCall,Sci::Position,const char *,Sci::Position) noexcept;
extern "C" void notex_cell_basic_delete(void *,NotexCellBasicCall,Sci::Position,Sci::Position) noexcept;
extern "C" size_t notex_cell_count_deleted_lines(const char *,size_t,const char *,size_t,size_t,size_t,bool,bool) noexcept;
struct NotexCellBasicContext {CellBuffer &cells;Sci::Position position,length;const char *input;std::string text;CountWidths widths;std::exception_ptr failure;};
"#;
const CALLBACK: &str = r#"
	const auto native=[](void *opaque,int operation,Sci::Position a,Sci::Position b,const Sci::Position *positions,size_t count,Sci::Position *result) noexcept {
		auto &context=*static_cast<NotexCellBasicContext *>(opaque);
		if(context.failure) return false;
		try {
			auto &cells=context.cells;
			switch(operation) {
			case 0:*result=cells.substance.ValueAt(a);break;
			case 1:*result=cells.utf8LineEnds==LineEndType::Unicode;break;
			case 2:*result=cells.UTF8LineEndOverlaps(a);break;
			case 3:*result=cells.plv->LineFromPosition(a);break;
			case 4:*result=cells.MaintainingLineCharacterIndex();break;
			case 5:*result=cells.utf8Substance;break;
			case 6:*result=cells.UTF8IsCharacterBoundary(a);break;
			case 7:*result=UTF8IsValid(std::string_view(context.input,context.length));break;
			case 8:cells.substance.InsertFromArray(context.position,context.input,0,context.length);break;
			case 9:*result=cells.hasStyles;break;
			case 10:cells.style.InsertValue(context.position,context.length,0);break;
			case 11:*result=cells.plv->LineStart(a);break;
			case 12:cells.plv->InsertText(a,b);break;
			case 13:cells.InsertLine(a,b,count!=0);break;
			case 14:cells.plv->InsertLines(a,positions,count,b!=0);break;
			case 15:cells.RemoveLine(a);break;
			case 16:cells.plv->SetLineStart(a,b);break;
			case 17:context.widths=CountCharacterWidthsUTF8(std::string_view(context.input,context.length));break;
			case 18:cells.plv->InsertCharacters(a,b ? -context.widths:context.widths);break;
			case 19:cells.RecalculateIndexLineStarts(a,b);break;
			case 20:cells.plv->Init();break;
			case 21:{
				const SplitView view=cells.AllView();
				const size_t rightLength=view.length-view.length1;
				const char *right=rightLength ? view.segment2+view.length1:nullptr;
				*result=notex_cell_count_deleted_lines(view.segment1,view.length1,right,rightLength,context.position,context.length,a!=0,cells.utf8LineEnds==LineEndType::Unicode);break;}
			case 22:
				context.text.assign(context.length,'\0');
				cells.GetCharRange(context.text.data(),context.position,context.length);
				*result=UTF8IsValid(context.text);break;
			case 23:context.widths=CountCharacterWidthsUTF8(context.text);break;
			case 24:cells.substance.DeleteRange(context.position,context.length);break;
			case 25:cells.style.DeleteRange(context.position,context.length);break;
			case 26:*result=cells.substance.Length();break;
			}
			return true;
		}catch(...){context.failure=std::current_exception();return false;}
	};
"#;
