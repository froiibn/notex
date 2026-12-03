use std::{fs, path::Path};
pub fn replace(source: &mut String, repository: &Path, output: &Path) {
    let reference = fs::read_to_string(repository.join("scintilla/src/CellBuffer.cxx"))
        .expect("read original cell control")
        .replace("\r\n", "\n");
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, operation, argument, result) in [
        (
            "void CellBuffer::SetLineEndTypes(LineEndType utf8LineEnds_)",
            0,
            "static_cast<int>(utf8LineEnds_)",
            "",
        ),
        (
            "void CellBuffer::AllocateLineCharacterIndex(LineCharacterIndexType lineCharacterIndex)",
            1,
            "static_cast<int>(lineCharacterIndex)",
            "",
        ),
        ("void CellBuffer::SetSavePoint()", 2, "0", ""),
        (
            "void CellBuffer::Allocate(Sci::Position newSize)",
            3,
            "newSize",
            "if (result.status==1) throw std::runtime_error(\"CellBuffer::Allocate: size of standard document limited to 2G.\");",
        ),
        (
            "Sci::Position CellBuffer::LineStart(Sci::Line line) const noexcept",
            4,
            "line",
            "return result.value;",
        ),
        (
            "int CellBuffer::EditionAt(Sci::Position pos) const noexcept",
            5,
            "pos",
            "return static_cast<int>(result.value);",
        ),
        (
            "Sci::Position CellBuffer::EditionEndRun(Sci::Position pos) const noexcept",
            6,
            "pos",
            "return result.value;",
        ),
        (
            "unsigned int CellBuffer::EditionDeletesAt(Sci::Position pos) const noexcept",
            7,
            "pos",
            "return static_cast<unsigned int>(result.value);",
        ),
        (
            "Sci::Position CellBuffer::EditionNextDelete(Sci::Position pos) const noexcept",
            8,
            "pos",
            "return result.value;",
        ),
        (
            "bool CellBuffer::SetUndoCollection(bool collectUndo) noexcept",
            9,
            "collectUndo",
            "return result.value!=0;",
        ),
        ("void CellBuffer::ResetLineEnds()", 10, "0", ""),
    ] {
        let a = reference
            .find(signature)
            .expect("original cell control method");
        let b = a
            + reference[a..]
                .find("\n}\n")
                .expect("end original cell control method")
            + 2;
        original.push_str(&reference[a..b]);
        original.push('\n');
        let start = source.find(signature).expect("cell control method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("end cell control method")
            + 2;
        let replacement = format!(
            "{signature} {{\n\tstruct Context {{CellBuffer &cells;std::exception_ptr failure;}};\n\tContext context{{const_cast<CellBuffer &>(*this),{{}}}};\n{CALLBACK}\n\t[[maybe_unused]] const auto result=notex_cell_control(&context,native,{operation},{argument});\n\tif(context.failure) std::rethrow_exception(context.failure);\n\t{result}\n}}\n"
        );
        ported.push_str(&replacement);
        source.replace_range(start..end, &replacement);
    }
    for (signature, replacement) in [
        (
            "void CellBuffer::GetCharRange(char *buffer, Sci::Position position, Sci::Position lengthRetrieve) const",
            CHAR_RANGE,
        ),
        (
            "void CellBuffer::GetStyleRange(unsigned char *buffer, Sci::Position position, Sci::Position lengthRetrieve) const",
            STYLE_RANGE,
        ),
        ("SplitView CellBuffer::AllView() const noexcept", VIEW),
    ] {
        let a = reference
            .find(signature)
            .expect("original cell range method");
        let b = a
            + reference[a..]
                .find("\n}\n")
                .expect("end original cell range method")
            + 2;
        original.push_str(&reference[a..b]);
        original.push('\n');
        let start = source.find(signature).expect("cell range method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("end cell range method")
            + 2;
        ported.push_str(replacement);
        ported.push('\n');
        source.replace_range(start..end, replacement);
    }
    let start = source
        .find("void CellBuffer::GetCharRange(")
        .expect("cell control declarations position");
    source.insert_str(start, DECLARATIONS);
    fs::write(output.join("notex_reference_cell_control.inc"), original)
        .expect("write original cell control fixture");
    fs::write(output.join("notex_cell_control_adapter.inc"), ported)
        .expect("write migrated cell control fixture");
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
}
const DECLARATIONS: &str = r#"
struct NotexCellControlView {const char *left;size_t leftLength;const char *right;size_t rightLength;bool unicode;};
using NotexCellControlCall = bool (*)(void *,int,Sci::Position,Sci::Position,Sci::Position *,NotexCellControlView *) noexcept;
struct NotexCellControlResult {Sci::Position value;int status;int reserved;};
extern "C" NotexCellControlResult notex_cell_control(void *,NotexCellControlCall,int,Sci::Position) noexcept;
extern "C" int notex_cell_range_request(Sci::Position,Sci::Position,Sci::Position,bool,bool) noexcept;
extern "C" void notex_cell_zero_style_range(unsigned char *,size_t) noexcept;
extern "C" size_t notex_cell_view_length(size_t,size_t) noexcept;
"#;
const CALLBACK: &str = r#"
	const auto native=[](void *opaque,int operation,Sci::Position a,Sci::Position b,Sci::Position *result,NotexCellControlView *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);if(context.failure) return false;
		try {
			auto &cells=context.cells;
			switch(operation) {
			case 0:*result=static_cast<int>(cells.utf8LineEnds);break;
			case 1:*result=static_cast<int>(cells.plv->LineCharacterIndex());break;
			case 2:cells.utf8LineEnds=static_cast<LineEndType>(a);break;
			case 3:cells.ResetLineEnds();break;
			case 4:cells.AllocateLineCharacterIndex(static_cast<LineCharacterIndexType>(a));break;
			case 5:*result=cells.utf8Substance;break;
			case 6:*result=cells.Lines();break;
			case 7:*result=cells.plv->AllocateLineCharacterIndex(static_cast<LineCharacterIndexType>(a),b);break;
			case 8:cells.RecalculateIndexLineStarts(a,b);break;
			case 9:cells.uh->SetSavePoint();break;
			case 10:*result=cells.changeHistory!=nullptr;break;
			case 11:cells.changeHistory->SetSavePoint();break;
			case 12:*result=cells.Length();break;
			case 13:*result=cells.plv->LineStart(a);break;
			case 14:*result=cells.largeDocument;break;
			case 15:cells.substance.ReAllocate(a);break;
			case 16:*result=cells.hasStyles;break;
			case 17:cells.style.ReAllocate(a);break;
			case 18:*result=cells.changeHistory->EditionAt(a);break;
			case 19:*result=cells.changeHistory->EditionEndRun(a);break;
			case 20:*result=cells.changeHistory->EditionDeletesAt(a);break;
			case 21:*result=cells.changeHistory->EditionNextDelete(a);break;
			case 22:cells.uh->DropUndoSequence();break;
			case 23:cells.collectingUndo=a!=0;break;
			case 24:*result=cells.collectingUndo;break;
			case 27:cells.plv->Init();break;
			case 28:cells.plv->AllocateLines(a);break;
			case 29:cells.plv->InsertText(a,b);break;
			case 30:{const SplitView view=cells.AllView();output->left=view.segment1;output->leftLength=view.length1;output->rightLength=view.length-view.length1;
				output->right=output->rightLength?view.segment2+view.length1:nullptr;output->unicode=cells.utf8LineEnds==LineEndType::Unicode;break;}
			case 31:cells.plv->SetLineStart(a,b);break;
			case 32:cells.InsertLine(a,b,true);break;
			}
			return true;
		}catch(...){context.failure=std::current_exception();return false;}
	};
"#;
const CHAR_RANGE: &str = r#"
void CellBuffer::GetCharRange(char *buffer, Sci::Position position, Sci::Position lengthRetrieve) const {
	const int request=notex_cell_range_request(position,lengthRetrieve,substance.Length(),false,true);
	if(request==-2) Platform::DebugPrintf("Bad GetCharRange %.0f for %.0f of %.0f\n",static_cast<double>(position),static_cast<double>(lengthRetrieve),static_cast<double>(substance.Length()));
	if(request==0) substance.GetRange(buffer,position,lengthRetrieve);
}
"#;
const STYLE_RANGE: &str = r#"
void CellBuffer::GetStyleRange(unsigned char *buffer, Sci::Position position, Sci::Position lengthRetrieve) const {
	const int request=notex_cell_range_request(position,lengthRetrieve,style.Length(),true,hasStyles);
	if(request==-2) Platform::DebugPrintf("Bad GetStyleRange %.0f for %.0f of %.0f\n",static_cast<double>(position),static_cast<double>(lengthRetrieve),static_cast<double>(style.Length()));
	if(request==0) style.GetRange(reinterpret_cast<char *>(buffer),position,lengthRetrieve);
	if(request==1) notex_cell_zero_style_range(buffer,lengthRetrieve);
}
"#;
const VIEW: &str = r#"
SplitView CellBuffer::AllView() const noexcept {
	const size_t length=substance.Length();const size_t length1=notex_cell_view_length(length,substance.GapPosition());
	return {substance.ElementPointer(0),length1,substance.ElementPointer(length1)-length1,length};
}
"#;
