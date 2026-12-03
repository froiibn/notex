use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn prepare(repository: &Path, output: &Path) -> PathBuf {
    let original = repository.join("scintilla/src/Editor.cxx");
    println!("cargo:rerun-if-changed={}", original.display());
    let mut source = fs::read_to_string(original)
        .expect("read Scintilla Editor")
        .replace("\r\n", "\n");
    replace(&mut source, output);
    super::scintilla_editor_case_edit_sources::replace(&mut source, output);
    super::scintilla_editor_rectangular_paste_sources::replace(&mut source, output);
    super::scintilla_editor_lines_join_sources::replace(&mut source, output);
    super::scintilla_editor_lines_split_sources::replace(&mut source, output);
    super::scintilla_editor_line_reverse_sources::replace(&mut source, output);
    super::scintilla_editor_delete_word_line_sources::replace(&mut source, output);
    super::scintilla_editor_word_selection_sources::replace(&mut source, output);
    super::scintilla_editor_margin_line_selection_sources::replace(&mut source, output);
    super::scintilla_editor_line_selection_sources::replace(&mut source, output);
    super::scintilla_editor_line_transpose_sources::replace(&mut source, output);
    super::scintilla_editor_commands_sources::replace(&mut source, repository, &repository.join("rust-port"), output);
    super::scintilla_editor_scroll_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_navigation_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_caret_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_selection_core_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_positioning_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_rectangular_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_input_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_indent_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_character_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_pointer_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_mouse_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_mouse_move_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_legacy_full_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_helpers_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_viewport_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_transfer_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_clipboard_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_wrapping_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_paint_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_search_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_style_messages_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_styling_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_replace_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_history_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_selection_messages_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_text_io_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_folding_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_surface_geometry_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_visibility_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_caret_view_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_document_swap_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_results_sources::replace(&mut source, output);
    super::scintilla_editor_notifications_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_modified_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_remaining_state_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_defaults_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_editor_hover_sources::replace(&mut source, output);
    super::scintilla_editor_dispatch_sources::replace(&mut source, &repository.join("rust-port"), output);
    let editor = output.join("notex_scintilla_editor.cxx");
    fs::write(&editor, source).expect("write remaining Scintilla Editor source");
    editor
}

fn replace(source: &mut String, output: &Path) {
    let method = source
        .find("\nvoid Editor::MoveSelectedLines(")
        .expect("original Scintilla move selected lines method");
    let start = method
        + source[method..]
            .find("\n\t// if selection doesn't start at the beginning")
            .expect("original Scintilla whole-line selection calculation");
    let end = start
        + source[start..]
            .find("\n\tUndoGroup ug(pdoc);")
            .expect("end of Scintilla whole-line selection calculation");
    fs::write(
        output.join("notex_reference_editor_move_lines.inc"),
        &source[start..end],
    )
    .expect("write original Scintilla selected-line range fixture");
    source.replace_range(start..end, PLAN);
    let trim = method
        + source[method..]
            .find("if (lineDelta > 0 && selectionEnd == pdoc->LineStart(pdoc->LinesTotal() - 1))")
            .expect("original Scintilla trailing selected line trim");
    let trim_end = trim
        + source[trim..]
            .find(" {")
            .expect("end of Scintilla trailing selected line trim");
    source.replace_range(trim..trim_end, "if (plan.trimFinalEol)");
    source.insert_str(method, BRIDGE);
    fs::write(output.join("notex_editor_move_lines_bridge.inc"), BRIDGE)
        .expect("write migrated Scintilla selected-line range fixture");
    fs::write(output.join("notex_editor_move_lines_plan.inc"), PLAN)
        .expect("write migrated Scintilla selected-line planning fixture");
}

const BRIDGE: &str = r#"
namespace {

struct NotexMoveLinePositions {
	Sci::Position start;
	Sci::Position selectionEnd;
	Sci::Line endLine;
	Sci::Position endStart;
	Sci::Position followingPosition;
	Sci::Line followingLine;
	Sci::Position followingStart;
	Sci::Position length;
	Sci::Position lastStart;
};

struct NotexMoveLineRange {
	Sci::Position start;
	Sci::Position end;
	bool appendEol;
	bool trimFinalEol;
	bool active;
};

extern "C" NotexMoveLineRange notex_editor_move_line_range(NotexMoveLinePositions, int) noexcept;

}
"#;

const PLAN: &str = r#"
	const Sci::Position start = pdoc->LineStart(pdoc->SciLineFromPosition(SelectionStart().Position()));
	const Sci::Position rawEnd = SelectionEnd().Position();
	const Sci::Line endLine = pdoc->SciLineFromPosition(rawEnd);
	const Sci::Position followingPosition = pdoc->LineStart(endLine + 1);
	const Sci::Line followingLine = pdoc->SciLineFromPosition(followingPosition);
	const auto plan = notex_editor_move_line_range({
		start, rawEnd, endLine, pdoc->LineStart(endLine), followingPosition, followingLine,
		pdoc->LineStart(followingLine), pdoc->Length(), pdoc->LineStart(pdoc->LinesTotal() - 1)
	}, lineDelta);
	if (!plan.active)
		return;
	const Sci::Position selectionStart = plan.start;
	Sci::Position selectionEnd = plan.end;
	const bool appendEol = plan.appendEol;
"#;
