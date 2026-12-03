use std::{fs, path::Path};
fn extract(source: &mut String, signature: &str) -> String {
    let start = source.find(signature).expect("original ViewStyle method");
    let brace = start + source[start..].find('{').expect("ViewStyle method body");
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
    let end = end.expect("balanced ViewStyle body");
    let method = source[start..end].to_owned();
    source.replace_range(start..end, "");
    method
}

pub fn strip(source: &mut String, manifest: &Path, output: &Path) {
    write_fixture_bindings(source, manifest, output);
    let bindings = manifest.join("engine/scintilla_view_style_native.inc");
    let methods = manifest.join("engine/scintilla_view_style_methods.inc");
    for file in [&bindings, &methods] {
        println!("cargo:rerun-if-changed={}", file.display());
    }
    let mut reference = String::new();
    for signature in [
        "bool MarginStyle::ShowsFolding(",
        "void FontRealised::Realise(",
        "void ViewStyle::CalculateMarginWidthAndMask(",
        "void ViewStyle::Refresh(",
        "int ViewStyle::AllocateExtendedStyles(",
        "void ViewStyle::EnsureStyle(",
        "void ViewStyle::ClearStyles(",
        "int ViewStyle::ExternalMarginWidth(",
        "int ViewStyle::MarginFromLocation(",
        "bool ViewStyle::ValidStyle(",
        "void ViewStyle::CalcLargestMarkerHeight(",
        "int ViewStyle::GetFrameWidth(",
        "bool ViewStyle::IsLineFrameOpaque(",
        "ColourOptional ViewStyle::Background(",
        "bool ViewStyle::SelectionBackgroundDrawn(",
        "bool ViewStyle::SelectionTextDrawn(",
        "bool ViewStyle::WhitespaceBackgroundDrawn(",
        "bool ViewStyle::WhiteSpaceVisible(",
        "ColourRGBA ViewStyle::WrapColour(",
        "void ViewStyle::AddMultiEdge(",
        "ColourOptional ViewStyle::ElementColour(",
        "ColourRGBA ViewStyle::ElementColourForced(",
        "bool ViewStyle::ResetElement(",
        "bool ViewStyle::SetElementColour(",
        "bool ViewStyle::SetElementColourOptional(",
        "void ViewStyle::SetElementRGB(",
        "void ViewStyle::SetElementAlpha(",
        "bool ViewStyle::ElementIsSet(",
        "bool ViewStyle::ElementAllowsTranslucent(",
        "bool ViewStyle::SetElementBase(",
        "bool ViewStyle::SetWrapState(",
        "bool ViewStyle::SetWrapVisualFlags(",
        "bool ViewStyle::SetWrapVisualFlagsLocation(",
        "bool ViewStyle::SetWrapVisualStartIndent(",
        "bool ViewStyle::SetWrapIndentMode(",
        "void ViewStyle::AllocStyles(",
        "void ViewStyle::CreateAndAddFont(",
        "FontRealised *ViewStyle::Find(",
        "void ViewStyle::FindMaxAscentDescent(",
    ] {
        reference.push_str(&extract(source, signature));
        reference.push('\n');
    }
    // Remove the original native colour-change policy helpers as well.
    let first = source
        .find("namespace {\n\nbool IsDifferentColour(")
        .expect("original colour helper namespace");
    let end = first
        + source[first..]
            .find("\n}\n\n}")
            .expect("original colour helper end")
        + "\n}\n\n}".len();
    let helpers = source[first..end].to_owned();
    source.replace_range(first..end, "");
    reference.insert_str(0, &helpers);
    fs::write(
        output.join("notex_reference_view_style_policy.inc"),
        reference,
    )
    .expect("write original ViewStyle fixture");
    let copy_start = source
        .find("\tfor (Style &style : styles) {\n\t\t// Can't just copy fontName")
        .expect("original font-name copy loop");
    let copy_end = copy_start
        + source[copy_start..]
            .find("\n\t}")
            .expect("font-name loop end")
        + "\n\t}".len();
    source.replace_range(
        copy_start..copy_end,
        "\tCopyViewFontNames(*this, fontNames);",
    );
    fs::write(
        output.join("notex_view_style_ownership_fixture.inc"),
        ownership_bindings(source),
    )
    .expect("write native ownership fixture");
    let prefix = source
        .find("namespace {\n")
        .expect("ViewStyle private constants");
    source.insert_str(
        prefix,
        &fs::read_to_string(bindings).expect("read native ViewStyle bindings"),
    );
    source.push_str(&fs::read_to_string(methods).expect("read native ViewStyle methods"));
    source.insert_str(0, "#include <exception>\n");
}

fn ownership_bindings(original: &str) -> String {
    let mut source = original.to_owned();
    let mut result = String::new();
    for signature in [
        "MarginStyle::MarginStyle(",
        "ViewStyle::ViewStyle(size_t",
        "ViewStyle::ViewStyle(const ViewStyle &",
        "void ViewStyle::ReleaseAllExtendedStyles(",
        "void ViewStyle::ResetDefaultStyle(",
        "void ViewStyle::SetStyleFontName(",
        "void ViewStyle::SetFontLocaleName(",
        "bool ViewStyle::ProtectionActive(",
    ] {
        result.push_str(&extract(&mut source, signature));
        result.push('\n');
    }
    result.push_str("ViewStyle::~ViewStyle() = default;\n");
    result
}
fn header_body(source: &str) -> &str {
    let start = source
        .find("namespace Scintilla::Internal {")
        .expect("header namespace")
        + "namespace Scintilla::Internal {".len();
    &source[start..source.rfind("\n}").expect("header namespace end")]
}
fn write_fixture_bindings(original: &str, manifest: &Path, output: &Path) {
    let root = manifest.parent().expect("repository");
    let read = |name: &str| {
        let path = root.join("scintilla/src").join(name);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::read_to_string(path)
            .expect("read native binding fixture")
            .replace("\r\n", "\n")
    };
    fs::write(
        output.join("notex_reference_view_style_ownership.inc"),
        ownership_bindings(original),
    )
    .expect("write original ownership fixture");
    let style = read("Style.h");
    let start = style
        .find("class Style : public FontSpecification")
        .expect("Style class");
    let end = start + style[start..].find("\n};").expect("Style end") + 3;
    let mut classes = style[start..end].to_owned();
    classes.push_str("\nStyle::Style(const char *name) noexcept : FontSpecification(name, 1000) {}\nvoid Style::Copy(std::shared_ptr<Font> value, const FontMeasurements &metrics) noexcept { font=std::move(value); static_cast<FontMeasurements &>(*this)=metrics; }\n");
    for name in [
        "Indicator.h",
        "LineMarker.h",
        "UniqueString.h",
        "ViewStyle.h",
    ] {
        classes.push_str(header_body(&read(name)));
        classes.push('\n');
    }
    let mut markers = read("LineMarker.cxx");
    classes.push_str(&extract(
        &mut markers,
        "LineMarker::LineMarker(const LineMarker &",
    ));
    classes.push_str(&extract(
        &mut markers,
        "LineMarker &LineMarker::operator=(const LineMarker &",
    ));
    classes.push_str(header_body(&read("UniqueString.cxx")));
    fs::write(output.join("notex_view_style_fixture_classes.inc"), classes)
        .expect("write native fixture classes");
}
