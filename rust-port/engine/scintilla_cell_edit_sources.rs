use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    let declaration = manifest.join("engine/cell_edit_adapter.h");
    println!("cargo:rerun-if-changed={}", declaration.display());
    let declarations = fs::read_to_string(declaration).expect("read cell edit ABI declarations");
    let mut original = String::new();
    let mut migrated = declarations.clone();
    for (signature, operation, prefix, suffix) in [
        (
            "const char *CellBuffer::InsertString(Sci::Position position, const char *s, Sci::Position insertLength, bool &startSequence)",
            0,
            "NotexCellEditContext context{*this, {}, position, insertLength, s, s, &startSequence, {}};",
            "return context.data;",
        ),
        (
            "const char *CellBuffer::DeleteChars(Sci::Position position, Sci::Position deleteLength, bool &startSequence)",
            1,
            "PLATFORM_ASSERT(deleteLength > 0);\n\tNotexCellEditContext context{*this, {}, position, deleteLength, nullptr, nullptr, &startSequence, {}};",
            "return context.data;",
        ),
        (
            "void CellBuffer::PerformUndoStep()",
            2,
            "const Action step = uh->GetUndoStep();\n\tNotexCellEditContext context{*this, step, step.position, step.lenData, step.data, nullptr, nullptr, {}};",
            "if (status == 1) throw std::runtime_error(\"CellBuffer::PerformUndoStep: deletion must be less than document length.\");",
        ),
        (
            "void CellBuffer::PerformRedoStep()",
            3,
            "const Action step = uh->GetRedoStep();\n\tNotexCellEditContext context{*this, step, step.position, step.lenData, step.data, nullptr, nullptr, {}};",
            "",
        ),
    ] {
        let start = source.find(signature).expect("original cell edit method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("end original cell edit method")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let replacement = format!(
            "{signature} {{\n\t{prefix}\n{CALLBACK}\n\t[[maybe_unused]] const int status = notex_cell_buffer_edit(&context,native,{operation},static_cast<int>(context.step.at),context.length);\n\tif (context.failure) std::rethrow_exception(context.failure);\n\t{suffix}\n}}\n"
        );
        migrated.push_str(&replacement);
        source.replace_range(start..end, &replacement);
    }
    let point = source
        .find("const char *CellBuffer::InsertString(")
        .expect("cell edit declaration position");
    source.insert_str(point, &declarations);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(output.join("notex_reference_cell_edit.inc"), original)
        .expect("write cell edit original reference");
    fs::write(output.join("notex_cell_edit_adapter.inc"), migrated)
        .expect("write cell edit migrated reference");
}
const CALLBACK: &str = r#"
	const auto native = [](void *opaque,int operation,Sci::Position a,Sci::Position b,Sci::Position *result) noexcept {
		auto &context = *static_cast<NotexCellEditContext *>(opaque);
		if (context.failure) return false;
		try {
			auto &cells = context.cells;
			switch (operation) {
			case 0:*result = cells.readOnly;break;
			case 1:*result = cells.collectingUndo;break;
			case 2:*result = cells.changeHistory!=nullptr;break;
			case 3:context.data = cells.uh->AppendAction(ActionType::insert,context.position,context.input,context.length,*context.startSequence);break;
			case 4:cells.BasicInsertString(context.position,context.input,context.length);break;
			case 5:*result = cells.uh->BeforeReachableSavePoint();break;
			case 6:cells.changeHistory->Insert(context.position,context.length,a!=0,b!=0);break;
			case 7:context.data = cells.substance.RangePointer(context.position,context.length);break;
			case 8:context.data = cells.uh->AppendAction(ActionType::remove,context.position,context.data,context.length,*context.startSequence);break;
			case 9:*result = cells.uh->AfterOrAtDetachPoint();break;
			case 10:cells.changeHistory->DeleteRangeSavingHistory(context.position,context.length,a!=0,b!=0);break;
			case 11:cells.BasicDeleteChars(context.position,context.length);break;
			case 12:*result = cells.uh->PreviousBeforeSavePoint();break;
			case 13:cells.changeHistory->StartReversion();break;
			case 14:*result = cells.substance.Length();break;
			case 15:*result = cells.uh->AfterDetachPoint();break;
			case 16:cells.changeHistory->DeleteRange(context.position,context.length,a!=0);break;
			case 17:cells.changeHistory->UndoDeleteStep(context.position,context.length,a!=0);break;
			case 18:cells.uh->CompletedUndoStep();break;
			case 19:*result = cells.uh->BeforeSavePoint();break;
			case 20:*result = cells.uh->AfterSavePoint();break;
			case 21:cells.changeHistory->EndReversion();break;
			case 22:cells.uh->CompletedRedoStep();break;
			}
			return true;
		} catch (...) {context.failure = std::current_exception(); return false;}
	};
"#;
