use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, out: &Path) {
    let original_path = manifest
        .parent()
        .unwrap()
        .join("scintilla/src/Document.cxx");
    let adapter_path = manifest.join("engine/scintilla_document_eol.cxx");
    for path in [&original_path, &adapter_path] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let original = fs::read_to_string(original_path)
        .unwrap()
        .replace("\r\n", "\n");
    let signature = "constexpr std::string_view EOLForMode(EndOfLine eolMode) noexcept";
    let start = original.find(signature).unwrap();
    let end = start + original[start..].find("\n}\n").unwrap() + 3;
    fs::write(
        out.join("notex_reference_document_transform_eol.inc"),
        &original[start..end],
    )
    .unwrap();
    let replacement = r#"struct NotexDocumentEol{const unsigned char*data;size_t length;};
extern "C" NotexDocumentEol notex_document_eol_bytes(int)noexcept;
std::string_view EOLForMode(EndOfLine eolMode) noexcept{const auto eol=notex_document_eol_bytes(static_cast<int>(eolMode));return std::string_view(reinterpret_cast<const char*>(eol.data),eol.length);}
"#;
    fs::write(out.join("notex_document_transform_eol.inc"), replacement).unwrap();
    let start = source
        .find(signature)
        .expect("original EOL helper retained after transform strip");
    let end = start + source[start..].find("\n}\n").unwrap() + 3;
    source.replace_range(start..end, replacement);
    let signature =
        "std::string Document::TransformLineEnds(std::string_view s, EndOfLine eolModeWanted)";
    let start = original.find(signature).unwrap();
    let end = start + original[start..].find("\n}\n").unwrap() + 3;
    fs::write(
        out.join("notex_reference_document_transform.inc"),
        &original[start..end],
    )
    .unwrap();
    let body = r#"
 std::string dest;
 const std::string_view eol=EOLForMode(eolModeWanted);
 struct Context{std::string&dest;std::exception_ptr failure;}context{dest,{}};
 const auto append=+[](void*opaque,bool single,const unsigned char*bytes,size_t length)noexcept{auto&context=*static_cast<Context*>(opaque);try{if(single)context.dest.push_back(static_cast<char>(*bytes));else context.dest.append(reinterpret_cast<const char*>(bytes),length);return true;}catch(...){context.failure=std::current_exception();return false;}};
 notex_document_transform_line_ends(&context,reinterpret_cast<const unsigned char*>(s.data()),s.size(),reinterpret_cast<const unsigned char*>(eol.data()),eol.size(),append);
 if(context.failure)std::rethrow_exception(context.failure);
 return dest;
"#;
    fs::write(out.join("notex_document_transform_body.inc"), body).unwrap();
    let declaration = "extern \"C\" void notex_document_transform_line_ends(void*,const unsigned char*,size_t,const unsigned char*,size_t,bool(*)(void*,bool,const unsigned char*,size_t)noexcept)noexcept;\n";
    let mut adapter = fs::read_to_string(adapter_path)
        .unwrap()
        .replace("\r\n", "\n");
    let old_declaration = "extern \"C\" size_t notex_document_transform_eol(const char *input, size_t length, int mode, char *output) noexcept;";
    assert!(adapter.contains(old_declaration));
    adapter = adapter.replacen(old_declaration, &format!("{replacement}\n{declaration}"), 1);
    let start = adapter
        .find("std::string Document::TransformLineEnds(std::string_view text, EndOfLine mode)")
        .unwrap();
    let end = start + adapter[start..].find("\n}\n").unwrap() + 3;
    adapter.replace_range(start..end, &format!("{signature} {{{body}}}\n"));
    fs::write(out.join("notex_scintilla_document_eol.cxx"), adapter).unwrap();
}
