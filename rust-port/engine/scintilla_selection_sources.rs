use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn prepare(repository: &Path, output: &Path) -> PathBuf {
    let original = repository.join("scintilla/src/Selection.cxx");
    println!("cargo:rerun-if-changed={}", original.display());
    let mut source = fs::read_to_string(original)
        .expect("read Scintilla Selection")
        .replace("\r\n", "\n");
    for (start, end) in [
        (
            "\nvoid SelectionPosition::MoveForInsertDelete(",
            "\nbool SelectionPosition::operator >(",
        ),
        (
            "\nvoid SelectionRange::MoveForInsertDelete(",
            "\nbool SelectionRange::Contains(",
        ),
        (
            "\nSelectionSegment SelectionRange::Intersect(",
            "\nvoid SelectionRange::Swap(",
        ),
        (
            "\nbool SelectionRange::Trim(",
            "\nstd::string SelectionRange::ToString(",
        ),
    ] {
        let first = source
            .find(start)
            .expect("start of migrated Scintilla selection arithmetic");
        let last = first
            + source[first..]
                .find(end)
                .expect("end of migrated Scintilla selection arithmetic");
        source.replace_range(first..last, "");
    }
    for signature in [
        "bool SelectionPosition::operator >(",
        "bool SelectionPosition::operator <=(",
        "bool SelectionPosition::operator >=(",
        "double SelectionPosition::VirtualSpaceWidth(",
        "Sci::Position SelectionRange::Length()",
        "bool Selection::IsRectangular()",
        "SelectionSegment Selection::LimitsForRectangularElseMain()",
        "SelectionPosition Selection::Start()",
        "void Selection::SetSelection(",
        "void Selection::AddSelection(",
        "void Selection::AddSelectionWithoutTrim(",
        "void Selection::RotateMain()",
        "InSelection Selection::RangeType(",
        "void Selection::Clear()",
        "void Selection::TentativeSelection(",
        "SelectionPosition::SelectionPosition(std::string_view &sv)",
        "SelectionRange::SelectionRange(std::string_view &sv)",
        "Selection::Selection(std::string_view sv)",
        "std::string SelectionPosition::ToString()",
        "std::string SelectionRange::ToString()",
        "std::string Selection::ToString()",
        "bool SelectionRange::Contains(Sci::Position pos)",
        "bool SelectionRange::Contains(SelectionPosition sp)",
        "bool SelectionRange::ContainsCharacter(Sci::Position posCharacter)",
        "bool SelectionRange::ContainsCharacter(SelectionPosition spCharacter)",
        "SelectionSegment Selection::Limits()",
        "bool Selection::Empty()",
        "SelectionPosition Selection::Last()",
        "Sci::Position Selection::Length()",
        "void Selection::MovePositions(",
        "void Selection::TrimSelection(",
        "void Selection::TrimOtherSelections(",
        "void Selection::DropSelection(",
        "InSelection Selection::CharacterInSelection(",
        "InSelection Selection::InSelectionForEOL(",
        "Sci::Position Selection::VirtualSpaceFor(",
        "void Selection::RemoveDuplicates()",
        "void Selection::Truncate(",
    ] {
        remove_method(&mut source, signature);
    }
    let helper = source
        .find("namespace {\n\n// Generically convert")
        .expect("old selection codec helper");
    let helper_end = helper
        + source[helper..]
            .find("\n}\n\n}")
            .expect("end of old selection codec")
        + "\n}\n\n}".len();
    source.replace_range(helper..helper_end, "");
    let selection = output.join("notex_scintilla_selection.cxx");
    fs::write(&selection, source).expect("write remaining Scintilla selection source");
    selection
}

fn remove_method(source: &mut String, signature: &str) {
    let start = source
        .find(signature)
        .expect("original selection method signature");
    let brace = start + source[start..].find('{').expect("selection method body");
    let mut depth = 0;
    let mut end = None;
    for (offset, byte) in source.as_bytes()[brace..].iter().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(brace + offset + 1);
                    break;
                }
            }
            _ => {}
        }
    }
    source.replace_range(start..end.expect("balanced selection method"), "");
}
