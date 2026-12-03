use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, replacement) in [
        (
            "void SCI_METHOD Document::StartStyling(Sci_Position position)",
            START,
        ),
        (
            "bool SCI_METHOD Document::SetStyleFor(Sci_Position length, char style)",
            FILL,
        ),
        (
            "bool SCI_METHOD Document::SetStyles(Sci_Position length, const char *styles)",
            COPY,
        ),
        ("void Document::EnsureStyledTo(Sci::Position pos)", ENSURE),
        ("void Document::IncrementStyleClock() noexcept", CLOCK),
    ] {
        let start = source
            .find(signature)
            .expect("original document styling method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("end original document styling method")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let replacement = replacement.replace("CALLBACK", CALLBACK);
        ported.push_str(&replacement);
        ported.push('\n');
        source.replace_range(start..end, &replacement);
    }
    let start = source
        .find("void SCI_METHOD Document::StartStyling(")
        .expect("document styling ABI position");
    source.insert_str(start, DECLARATIONS);
    fs::write(
        output.join("notex_reference_document_styling.inc"),
        original,
    )
    .expect("write document styling reference");
    fs::write(output.join("notex_document_styling_adapter.inc"), ported)
        .expect("write document styling adapter");
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
}
const DECLARATIONS: &str = r#"
struct NotexDocumentStyleReply {Sci::Position value,start,end;};
using NotexDocumentStyleCall = bool (*)(void *,int,Sci::Position,Sci::Position,NotexDocumentStyleReply *) noexcept;
extern "C" bool notex_document_style_dispatch(void *,NotexDocumentStyleCall,bool,Sci::Position) noexcept;
extern "C" void notex_document_ensure_styled(void *,NotexDocumentStyleCall,Sci::Position) noexcept;
extern "C" int notex_document_style_clock(int) noexcept;
extern "C" void notex_document_start_styling(Sci::Position *,Sci::Position) noexcept;
"#;
const START: &str = r#"
void SCI_METHOD Document::StartStyling(Sci_Position position) {
	notex_document_start_styling(&endStyled,position);
}
"#;
const FILL: &str = r#"
bool SCI_METHOD Document::SetStyleFor(Sci_Position length, char style) {
	struct Context {Document &cells;Sci::Position length;char value;const char *styles;std::exception_ptr failure;};
	Context context{*this,length,style,nullptr,{}};
CALLBACK
	const bool result=notex_document_style_dispatch(&context,native,false,length);
	if(context.failure)std::rethrow_exception(context.failure);
	return result;
}
"#;
const COPY: &str = r#"
bool SCI_METHOD Document::SetStyles(Sci_Position length, const char *styles) {
	struct Context {Document &cells;Sci::Position length;char value;const char *styles;std::exception_ptr failure;};
	Context context{*this,length,0,styles,{}};
CALLBACK
	const bool result=notex_document_style_dispatch(&context,native,true,length);
	if(context.failure)std::rethrow_exception(context.failure);
	return result;
}
"#;
const ENSURE: &str = r#"
void Document::EnsureStyledTo(Sci::Position pos) {
	struct Context {Document &cells;Sci::Position length;char value;const char *styles;std::exception_ptr failure;};
	Context context{*this,pos,0,nullptr,{}};
CALLBACK
	notex_document_ensure_styled(&context,native,pos);
	if(context.failure)std::rethrow_exception(context.failure);
}
"#;
const CLOCK: &str = r#"
void Document::IncrementStyleClock() noexcept {
	styleClock=notex_document_style_clock(styleClock);
}
"#;
const CALLBACK: &str = r#"
	const auto native=[](void *opaque,int operation,Sci::Position a,Sci::Position b,NotexDocumentStyleReply *reply) noexcept {
		auto &context=*static_cast<Context *>(opaque);if(context.failure)return false;
		try {
			auto &cells=context.cells;
			switch(operation) {
			case 0:reply->value=cells.enteredStyling;break;
			case 1:cells.enteredStyling=static_cast<int>(a);break;
			case 2:{const ChangedRange changed=a?cells.cb.SetStyles(cells.endStyled,context.styles,context.length):cells.cb.SetStyleFor(cells.endStyled,context.length,context.value);reply->start=changed.start;reply->end=changed.end;break;}
			case 3:reply->value=cells.GetEndStyled();break;
			case 4:cells.endStyled=a;break;
			case 5:cells.NotifyModified(DocModification(ModificationFlags::ChangeStyle|ModificationFlags::User,a,b));break;
			case 6:reply->value=cells.pli!=nullptr;break;
			case 7:reply->value=cells.pli->UseContainerLexing();break;
			case 8:reply->value=cells.LineStartPosition(a);break;
			case 9:cells.pli->Colourise(a,b);break;
			case 10:reply->value=cells.watchers.size();break;
			case 11:{if(static_cast<size_t>(a)>=cells.watchers.size())return false;const auto watcher=cells.watchers[static_cast<size_t>(a)];watcher.watcher->NotifyStyleNeeded(&cells,watcher.userData,b);break;}
			case 12:cells.IncrementStyleClock();break;
			}
			return true;
		}catch(...){context.failure=std::current_exception();return false;}
	};
"#;
