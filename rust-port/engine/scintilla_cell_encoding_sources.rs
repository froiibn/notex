use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn prepare(repository: &Path, output: &Path) -> PathBuf {
    let original = repository.join("scintilla/src/CellBuffer.cxx");
    println!("cargo:rerun-if-changed={}", original.display());
    let mut source = fs::read_to_string(original)
        .expect("read Scintilla CellBuffer")
        .replace("\r\n", "\n");
    let widths = source
        .find("\nstruct CountWidths {")
        .expect("original Scintilla UTF-8 index widths");
    let widths_end = widths
        + source[widths..]
            .find("\nclass ILineVector {")
            .expect("end of original Scintilla UTF-8 index widths");
    let mut reference = source[widths..widths_end].to_owned();
    for (start, end, replacement) in [
        (
            "\nbool CellBuffer::ContainsLineEnd(",
            "\nvoid CellBuffer::SetPerLine(",
            "\nbool CellBuffer::ContainsLineEnd(const char *s, Sci::Position length) const noexcept {\n\treturn length > 0 && notex_cell_contains_line_end(s, length, utf8LineEnds == LineEndType::Unicode);\n}\n",
        ),
        (
            "\nbool CellBuffer::UTF8LineEndOverlaps(",
            "\nbool CellBuffer::UTF8IsCharacterBoundary(",
            "\nbool CellBuffer::UTF8LineEndOverlaps(Sci::Position position) const noexcept {\n\treturn notex_cell_utf8_line_end_overlap(substance.ValueAt(position - 2), substance.ValueAt(position - 1),\n\t\tsubstance.ValueAt(position), substance.ValueAt(position + 1));\n}\n",
        ),
        (
            "\nCountWidths CountCharacterWidthsUTF8(",
            "\n}\n\nbool CellBuffer::MaintainingLineCharacterIndex(",
            "\nCountWidths CountCharacterWidthsUTF8(std::string_view sv) noexcept {\n\tconst auto widths = notex_cell_utf8_index_widths(sv.data(), sv.size());\n\treturn CountWidths(widths.base, widths.supplementary);\n}\n",
        ),
    ] {
        let first = source
            .find(start)
            .expect("original Scintilla encoding helper");
        let last = first
            + source[first..]
                .find(end)
                .expect("end of original Scintilla encoding helper");
        reference.push_str(&source[first..last]);
        source.replace_range(first..last, replacement);
    }
    source.insert_str(
        widths,
        "\nnamespace {\nstruct NotexCellWidths {\n\tSci::Position base;\n\tSci::Position supplementary;\n};\nextern \"C\" bool notex_cell_utf8_line_end_overlap(unsigned char, unsigned char, unsigned char, unsigned char) noexcept;\nextern \"C\" bool notex_cell_contains_line_end(const char *, size_t, bool) noexcept;\nextern \"C\" NotexCellWidths notex_cell_utf8_index_widths(const char *, size_t) noexcept;\n}\n",
    );
    fs::write(output.join("notex_reference_cell_encoding.inc"), reference)
        .expect("write original Scintilla cell encoding fixture");
    super::scintilla_cell_line_end_reset_sources::replace(&mut source, output);
    super::scintilla_cell_insert_lines_sources::replace(&mut source, output);
    super::scintilla_cell_delete_lines_sources::replace(&mut source, output);
    super::scintilla_cell_line_end_sources::replace(&mut source, output);
    super::scintilla_cell_styles_sources::replace(&mut source, output);
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest"));
    super::scintilla_line_index_sources::replace(&mut source, &manifest, output);
    super::scintilla_line_vector_sources::replace(&mut source, &manifest, output);
    super::scintilla_cell_edit_sources::replace(&mut source, &manifest, output);
    super::scintilla_cell_history_sources::replace(&mut source, output);
    super::scintilla_cell_measure_sources::replace(&mut source, repository, output);
    super::scintilla_cell_basic_sources::replace(&mut source, repository, output);
    super::scintilla_cell_control_sources::replace(&mut source, repository, output);
    super::scintilla_cell_style_apply_sources::replace(&mut source, repository, output);
    super::scintilla_cell_types_sources::replace(&mut source, output);
    let migrated = output.join("notex_scintilla_cell_buffer.cxx");
    fs::write(&migrated, source).expect("write remaining Scintilla CellBuffer source");
    migrated
}
