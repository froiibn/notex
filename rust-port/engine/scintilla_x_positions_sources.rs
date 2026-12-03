use std::{fs, path::Path};

pub fn strip(source: &mut String, output: &Path) {
    let mut reference = String::new();
    for (start, end) in [
        (
            "\nvoid XPositions::SetPosition(",
            "\nvoid XPositions::SetValue(",
        ),
        (
            "\nint LineLayout::FindBefore(",
            "\nPoint LineLayout::PointFromPosition(",
        ),
    ] {
        let first = source
            .find(start)
            .expect("start of Scintilla x-position implementation");
        let last = first
            + source[first..]
                .find(end)
                .expect("end of Scintilla x-position implementation");
        reference.push_str(&source[first..last]);
        source.replace_range(first..last, "");
    }
    fs::write(output.join("notex_reference_x_positions.inc"), reference)
        .expect("write original Scintilla x-position fixture");
}
