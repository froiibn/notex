use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn prepare(repository: &Path, output: &Path) -> PathBuf {
    let original = repository.join("scintilla/src/UndoHistory.cxx");
    println!("cargo:rerun-if-changed={}", original.display());
    let mut source = fs::read_to_string(original)
        .expect("read Scintilla UndoHistory")
        .replace("\r\n", "\n");
    for (start, end) in [
        (
            "\nconstexpr size_t byteBits",
            "\nUndoActionType::UndoActionType(",
        ),
        (
            "\nconst char *UndoHistory::AppendAction(",
            "\nvoid UndoHistory::BeginUndoAction(",
        ),
        (
            "\nint UndoHistory::StartUndo(",
            "\nAction UndoHistory::GetUndoStep(",
        ),
        (
            "\nint UndoHistory::StartRedo(",
            "\nAction UndoHistory::GetRedoStep(",
        ),
    ] {
        let first = source
            .find(start)
            .expect("start of migrated undo implementation");
        let last = first
            + source[first..]
                .find(end)
                .expect("end of migrated undo implementation");
        source.replace_range(first..last, "");
    }
    let undo = output.join("notex_scintilla_undo_history.cxx");
    fs::write(&undo, source).expect("write remaining Scintilla undo history source");
    undo
}
