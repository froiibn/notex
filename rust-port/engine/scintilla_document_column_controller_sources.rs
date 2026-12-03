use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn prepare(manifest: &Path, output: &Path) -> PathBuf {
    let header = fs::read_to_string(manifest.join("engine/scintilla_document_columns.h"))
        .unwrap()
        .replace("\r\n", "\n");
    let first = header.find("template <typename Buffer>").unwrap();
    let end = first + header[first..].find("\n}\n").unwrap() + 2;
    fs::write(
        output.join("notex_reference_document_column_controller.inc"),
        &header[first..end],
    )
    .unwrap();
    fs::write(
        output.join("notex_document_column_controller_adapter.inc"),
        REPLACEMENT,
    )
    .unwrap();
    let mut generated = header;
    generated.replace_range(first..end, REPLACEMENT);
    fs::write(output.join("scintilla_document_columns.h"), generated).unwrap();
    let mut source =
        fs::read_to_string(manifest.join("engine/scintilla_document_columns.cxx")).unwrap();
    source = source
        .replace(
            "std::min(position, length)",
            "NotexDocumentColumns::notex_document_helper(9,position,length,0)",
        )
        .replace(
            "std::max<Sci::Position>(0, column)",
            "NotexDocumentColumns::notex_document_helper(10,column,0,0)",
        );
    let path = output.join("notex_scintilla_document_columns.cxx");
    fs::write(&path, source).unwrap();
    path
}
const REPLACEMENT: &str = r#"
using NotexDocumentColumnRead=void (*)(const void *,char *,Sci::Position,Sci::Position)noexcept;
extern "C" Sci::Position notex_document_column_line(const void *,NotexDocumentColumnRead,int,Sci::Position,Sci::Position,Sci::Position,Sci::Position,Sci::Position)noexcept;
extern "C" ptrdiff_t notex_document_helper(int,ptrdiff_t,ptrdiff_t,ptrdiff_t)noexcept;
template <typename Buffer>
Sci::Position ScanLine(const Buffer &buffer,int page,Sci::Position start,Sci::Position end,Sci::Position length,Sci::Position tabSize,Sci::Position goal)noexcept{
 const auto read=+[](const void *opaque,char *bytes,Sci::Position position,Sci::Position count)noexcept{static_cast<const Buffer *>(opaque)->GetCharRange(bytes,position,count);};
 return notex_document_column_line(&buffer,read,page,start,end,length,tabSize,goal);
}
"#;

