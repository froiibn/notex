use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = String::new();
    for (signature, replacement) in [
        (
            "void RestoreChangeHistory(const UndoHistory *uh, ChangeHistory *changeHistory)",
            RESTORE,
        ),
        ("void CellBuffer::SetUndoCurrent(int action)", CURRENT),
        ("void CellBuffer::ChangeHistorySet(bool set)", ENABLE),
    ] {
        let start = source
            .find(signature)
            .expect("original cell history policy");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("end original cell history policy")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let replacement = replacement.replace("CALLBACK", CALLBACK);
        ported.push_str(&replacement);
        ported.push('\n');
        source.replace_range(start..end, &replacement);
    }
    fs::write(output.join("notex_reference_cell_history.inc"), original)
        .expect("write cell history original fixture");
    fs::write(output.join("notex_cell_history_adapter.inc"), ported)
        .expect("write cell history migrated fixture");
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
}
const RESTORE: &str = r#"
using NotexRestoreHistoryCall = bool (*)(void *,int,Sci::Position,Sci::Position,Sci::Position,bool,bool,Sci::Position *) noexcept;
extern "C" void notex_cell_restore_history(void *,NotexRestoreHistoryCall,int) noexcept;
void RestoreChangeHistory(const UndoHistory *uh, ChangeHistory *changeHistory) {
	struct Context {const UndoHistory *undo; ChangeHistory *history; std::exception_ptr failure;};
	Context context{uh,changeHistory,{}};
	const auto native = [](void *opaque,int operation,Sci::Position index,Sci::Position position,Sci::Position length,bool a,bool b,Sci::Position *result) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		if (context.failure) return false;
		try {
			switch (operation) {
			case 0:*result=context.undo->SavePoint();break;
			case 1:*result=context.undo->DetachPoint();break;
			case 2:*result=context.undo->Current();break;
			case 3:*result=context.undo->Actions();break;
			case 4:*result=context.undo->Type(static_cast<int>(index));break;
			case 5:*result=context.undo->Position(static_cast<int>(index));break;
			case 6:*result=context.undo->Length(static_cast<int>(index));break;
			case 7:context.history->Insert(position,length,a,b);break;
			case 8:context.history->DeleteRangeSavingHistory(position,length,a,b);break;
			case 9:context.history->Check();break;
			case 10:context.history->StartReversion();break;
			case 11:context.history->DeleteRange(position,length,a);break;
			case 12:context.history->UndoDeleteStep(position,length,a);break;
			}
			return true;
		} catch (...) {context.failure=std::current_exception();return false;}
	};
	notex_cell_restore_history(&context,native,coalesceFlag);
	if (context.failure) std::rethrow_exception(context.failure);
}
"#;
const CURRENT: &str = r#"
using NotexCellHistoryCall = bool (*)(void *,int,Sci::Position,Sci::Position *) noexcept;
extern "C" int notex_cell_history_policy(void *,NotexCellHistoryCall,int,Sci::Position) noexcept;
void CellBuffer::SetUndoCurrent(int action) {
	struct Context {CellBuffer &cells;std::exception_ptr failure;};
	Context context{*this,{}};
CALLBACK
	const int status=notex_cell_history_policy(&context,native,0,action);
	if (context.failure) std::rethrow_exception(context.failure);
	if (status==1) throw std::runtime_error("UndoHistory::SetCurrent: invalid undo history.");
}
"#;
const ENABLE: &str = r#"
void CellBuffer::ChangeHistorySet(bool set) {
	struct Context {CellBuffer &cells;std::exception_ptr failure;};
	Context context{*this,{}};
CALLBACK
	notex_cell_history_policy(&context,native,1,set);
	if (context.failure) std::rethrow_exception(context.failure);
}
"#;
const CALLBACK: &str = r#"
	const auto native=[](void *opaque,int operation,Sci::Position a,Sci::Position *result) noexcept {
		auto &context=*static_cast<Context *>(opaque);
		if (context.failure) return false;
		try {
			auto &cells=context.cells;
			switch(operation) {
			case 0:cells.uh->SetCurrent(static_cast<int>(a),cells.Length());break;
			case 1:*result=cells.changeHistory!=nullptr;break;
			case 2:*result=cells.uh->DetachPoint();break;
			case 3:*result=cells.uh->SavePoint();break;
			case 4:cells.uh->DeleteUndoHistory();break;
			case 5:cells.changeHistory.reset();break;
			case 6:*result=cells.Length();break;
			case 7:cells.changeHistory=std::make_unique<ChangeHistory>(a);break;
			case 8:RestoreChangeHistory(cells.uh.get(),cells.changeHistory.get());break;
			case 9:*result=cells.changeHistory->Length();break;
			case 10:*result=cells.uh->Delta(static_cast<int>(a));break;
			case 11:*result=cells.uh->CanUndo();break;
			}
			return true;
		} catch (...) {context.failure=std::current_exception();return false;}
	};
"#;
