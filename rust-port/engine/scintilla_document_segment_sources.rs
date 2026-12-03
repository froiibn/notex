use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn prepare(repository: &Path, output: &Path) -> PathBuf {
    let original = repository.join("scintilla/src/Document.cxx");
    println!("cargo:rerun-if-changed={}", original.display());
    let mut source = fs::read_to_string(original)
        .expect("read Scintilla Document")
        .replace("\r\n", "\n");
    let mut reference = String::new();
    for (start, end) in [
        (
            "\n// Remove any extra bytes after the last valid character.",
            "\nconstexpr Sci::Position NextTab(",
        ),
        (
            "\nbool Scintilla::Internal::DiscardLastCombinedCharacter(",
            "\nEncodingFamily Document::CodePageFamily(",
        ),
    ] {
        let first = source
            .find(start)
            .expect("start of migrated Scintilla segmentation");
        let last = first
            + source[first..]
                .find(end)
                .expect("end of migrated Scintilla segmentation");
        reference.push_str(&source[first..last]);
        source.replace_range(first..last, "");
    }
    fs::write(
        output.join("notex_reference_document_segments.inc"),
        reference,
    )
    .expect("write original Scintilla segmentation fixture");
    super::scintilla_document_decode_sources::strip(&mut source, output);
    super::scintilla_document_count_sources::strip(&mut source, output);
    super::scintilla_document_columns_sources::strip(&mut source, output);
    super::scintilla_document_eol_sources::strip(&mut source, output);
    super::scintilla_document_convert_eols_sources::replace(&mut source, output);
    super::scintilla_document_find_sources::strip(&mut source, output);
    super::scintilla_document_boundary_find_sources::replace(&mut source, output);
    super::scintilla_document_folded_find_sources::replace(&mut source, output);
    super::scintilla_document_legacy_find_sources::replace(&mut source, output);
    super::scintilla_document_paragraph_sources::replace(&mut source, output);
    super::scintilla_document_position_sources::replace(&mut source, output);
    super::scintilla_document_character_before_sources::replace(&mut source, output);
    super::scintilla_document_word_part_sources::replace(&mut source, output);
    super::scintilla_document_word_move_sources::replace(&mut source, output);
    super::scintilla_document_word_class_sources::replace(&mut source, output);
    super::scintilla_document_last_child_sources::replace(&mut source, output);
    super::scintilla_document_fold_highlight_sources::replace(&mut source, output);
    super::scintilla_document_trim_sources::strip(&mut source, output);
    super::scintilla_document_indent_sources::replace(&mut source, output);
    super::scintilla_document_backspace_sources::replace(&mut source, output);
    super::scintilla_lex_interface_sources::replace(&mut source, output);
    super::scintilla_document_styling_sources::replace(&mut source, output);
    super::scintilla_document_watchers_sources::replace(&mut source, output);
    super::scintilla_document_mutation_sources::replace(&mut source, output);
    super::scintilla_document_undo_sources::replace(&mut source, output);
    super::scintilla_document_annotations_sources::replace(&mut source, output);
    super::scintilla_document_configuration_sources::replace(&mut source, output);
    super::scintilla_document_markers_sources::replace(&mut source, output);
    super::scintilla_document_sequence_sources::replace(&mut source, output);
    super::scintilla_document_character_policy_sources::replace(&mut source, output);
    super::scintilla_document_indent_control_sources::replace(&mut source, output);
    super::scintilla_document_brace_sources::replace(&mut source,
        &repository.join("rust-port"), output);
    super::scintilla_document_defaults_sources::replace(&mut source, output);
    super::scintilla_document_clock_sources::replace(&mut source, output);
    super::scintilla_document_transform_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_document_helpers_sources::replace(&mut source, output);
    super::scintilla_document_eol_controller_sources::replace(&mut source, repository, output);
    super::scintilla_document_guards_sources::replace(&mut source, output);
    super::scintilla_document_find_policy_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_unused_regex_sources::remove(&mut source);
    let document = output.join("notex_scintilla_document.cxx");
    fs::write(&document, source).expect("write remaining Scintilla Document source");
    document
}
