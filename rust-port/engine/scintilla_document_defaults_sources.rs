use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    let signature = "Document::Document(DocumentOption options)";
    let start = source.find(signature).expect("Document constructor");
    let end = start
        + source[start..]
            .find("\n}\n")
            .expect("Document constructor end")
        + 2;
    let mut body = source[start..end].to_owned();
    original.push_str(&body);
    original.push('\n');
    for (old, new) in [
        (
            "cb(!FlagSet(options, DocumentOption::StylesNone), FlagSet(options, DocumentOption::TextLarge))",
            "cb(notex_document_defaults(static_cast<int>(options)).styles, notex_document_defaults(static_cast<int>(options)).large)",
        ),
        (
            "#ifdef _WIN32\n\teolMode(EndOfLine::CrLf),\n#else\n\teolMode(EndOfLine::Lf),\n#endif",
            "eolMode(static_cast<EndOfLine>(notex_document_defaults(static_cast<int>(options)).eol)),",
        ),
        (
            "dbcsCodePage(CpUtf8)",
            "dbcsCodePage(notex_document_defaults(static_cast<int>(options)).codePage)",
        ),
        (
            "lineEndBitSet(LineEndType::Default)",
            "lineEndBitSet(static_cast<LineEndType>(notex_document_defaults(static_cast<int>(options)).lineEnds))",
        ),
        (
            "tabInChars(standardTabSize)",
            "tabInChars(notex_document_defaults(static_cast<int>(options)).tabs)",
        ),
        (
            "indentInChars(0)",
            "indentInChars(notex_document_defaults(static_cast<int>(options)).indent)",
        ),
        (
            "actualIndentInChars(standardTabSize)",
            "actualIndentInChars(notex_document_defaults(static_cast<int>(options)).actualIndent)",
        ),
        (
            "useTabs(true)",
            "useTabs(notex_document_defaults(static_cast<int>(options)).useTabs)",
        ),
        (
            "tabIndents(true)",
            "tabIndents(notex_document_defaults(static_cast<int>(options)).tabIndents)",
        ),
        (
            "backspaceUnindents(false)",
            "backspaceUnindents(notex_document_defaults(static_cast<int>(options)).backspaceUnindents)",
        ),
        (
            "durationStyleOneByte(styleOneByteExpected, styleOneByteMinimum, styleOneByteMaximum)",
            "durationStyleOneByte(notex_document_defaults(static_cast<int>(options)).duration, notex_document_defaults(static_cast<int>(options)).minimum, notex_document_defaults(static_cast<int>(options)).maximum)",
        ),
        (
            "cb.SetUTF8Substance(CpUtf8 == dbcsCodePage);",
            "cb.SetUTF8Substance(notex_document_initial_unicode(dbcsCodePage));",
        ),
    ] {
        assert!(body.contains(old), "Document constructor shape {old}");
        body = body.replace(old, new);
    }
    source.replace_range(start..end, &body);
    ported.push_str(&body);
    ported.push('\n');
    for (signature, replacement) in [
        ("DocumentOption Document::Options() const noexcept", OPTIONS),
        (
            "const char *Document::SubstituteByPosition(const char *text, Sci::Position *length)",
            SUBSTITUTE,
        ),
        (
            "bool Document::IsWordPartSeparator(unsigned int ch) const",
            SEPARATOR,
        ),
        (
            "int SCI_METHOD Document::AddData(const char *data, Sci_Position length)",
            ADD_DATA,
        ),
    ] {
        let start = source
            .find(signature)
            .expect("Document defaults policy method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("Document defaults policy end")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        source.replace_range(start..end, replacement);
        ported.push_str(replacement);
        ported.push('\n');
    }
    let start = source
        .find("Document::Document(")
        .expect("Document defaults declaration position");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(
        output.join("notex_reference_document_defaults.inc"),
        original,
    )
    .expect("Document defaults reference");
    fs::write(output.join("notex_document_defaults_adapter.inc"), ported)
        .expect("Document defaults adapter");
}
const DECLARATIONS: &str = r#"
static_assert(static_cast<int>(DocumentOption::StylesNone)==1&&static_cast<int>(DocumentOption::TextLarge)==0x100&&static_cast<int>(EndOfLine::CrLf)==0&&CpUtf8==65001&&static_cast<int>(LineEndType::Default)==0&&Document::standardTabSize==8);
static_assert(static_cast<int>(Status::Ok)==0&&static_cast<int>(Status::BadAlloc)==2&&static_cast<int>(Status::Failure)==1&&static_cast<int>(CharacterClass::word)==2);
struct NotexDocumentDefaults {bool styles,large;int eol,codePage,lineEnds,tabs,indent,actualIndent;bool useTabs,tabIndents,backspaceUnindents;double duration,minimum,maximum;};
extern "C" NotexDocumentDefaults notex_document_defaults(int) noexcept;
extern "C" int notex_document_options(bool,bool) noexcept;
extern "C" int notex_document_add_status(int) noexcept;
extern "C" bool notex_document_word_separator(int,unsigned int) noexcept;
extern "C" bool notex_document_initial_unicode(int) noexcept;
using NotexDocumentSubstituteCall=bool (*)(void *,int,const char **) noexcept;
extern "C" const char *notex_document_substitute(void *,NotexDocumentSubstituteCall) noexcept;
"#;
const OPTIONS: &str = r#"
DocumentOption Document::Options() const noexcept {return static_cast<DocumentOption>(notex_document_options(IsLarge(),cb.HasStyles()));}
"#;
const SEPARATOR: &str = r#"
bool Document::IsWordPartSeparator(unsigned int ch) const {return notex_document_word_separator(static_cast<int>(WordCharacterClass(ch)),ch);}
"#;
const ADD_DATA: &str = r#"
int SCI_METHOD Document::AddData(const char *data, Sci_Position length) {
 try {const Sci::Position position=Length();InsertString(position,data,length);}
 catch(std::bad_alloc &){return notex_document_add_status(1);}
 catch(...){return notex_document_add_status(2);}
 return notex_document_add_status(0);
}
"#;
const SUBSTITUTE: &str = r#"
const char *Document::SubstituteByPosition(const char *text,Sci::Position *length) {
 struct Context {Document &d;const char *text;Sci::Position *length;std::exception_ptr failure;};Context context{*this,text,length,{}};
 const auto native=[](void *opaque,int op,const char **result)noexcept{auto &c=*static_cast<Context *>(opaque);try{if(op==0)return c.d.regex!=nullptr;*result=c.d.regex->SubstituteByPosition(&c.d,c.text,c.length);return true;}catch(...){c.failure=std::current_exception();return false;}};
 const char *result=notex_document_substitute(&context,native);if(context.failure)std::rethrow_exception(context.failure);return result;
}
"#;
