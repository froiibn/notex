use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut migrated = DECLARATIONS.to_owned();
    for (signature, replacement) in [
        (
            "void LexInterface::Colourise(Sci::Position start, Sci::Position end)",
            COLOURISE,
        ),
        (
            "LineEndType LexInterface::LineEndTypesSupported()",
            LINE_ENDS,
        ),
        (
            "bool LexInterface::UseContainerLexing() const noexcept",
            CONTAINER,
        ),
    ] {
        let start = source
            .find(signature)
            .expect("original LexInterface method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("end original LexInterface method")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let replacement = replacement.replace("CALLBACK", CALLBACK);
        migrated.push_str(&replacement);
        migrated.push('\n');
        source.replace_range(start..end, &replacement);
    }
    let start = source
        .find("void LexInterface::Colourise(")
        .expect("LexInterface ABI position");
    source.insert_str(start, DECLARATIONS);
    fs::write(output.join("notex_reference_lex_interface.inc"), original)
        .expect("write original LexInterface fixture");
    fs::write(output.join("notex_lex_interface_adapter.inc"), migrated)
        .expect("write migrated LexInterface fixture");
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
}
const DECLARATIONS: &str = r#"
using NotexLexInterfaceCall = bool (*)(void *,int,Sci::Position,Sci::Position,int,Sci::Position *) noexcept;
extern "C" void notex_lex_interface_colourise(void *,NotexLexInterfaceCall,Sci::Position,Sci::Position) noexcept;
extern "C" int notex_lex_interface_line_ends(void *,NotexLexInterfaceCall) noexcept;
extern "C" bool notex_lex_interface_container(bool) noexcept;
"#;
const COLOURISE: &str = r#"
void LexInterface::Colourise(Sci::Position start, Sci::Position end) {
	struct Context {LexInterface &self;Sci::Position lengthDoc;std::exception_ptr failure;};
	Context context{*this,0,{}};
CALLBACK
	notex_lex_interface_colourise(&context,native,start,end);
	if(context.failure) std::rethrow_exception(context.failure);
}
"#;
const LINE_ENDS: &str = r#"
LineEndType LexInterface::LineEndTypesSupported() {
	struct Context {LexInterface &self;Sci::Position lengthDoc;std::exception_ptr failure;};
	Context context{*this,0,{}};
CALLBACK
	const int result=notex_lex_interface_line_ends(&context,native);
	if(context.failure) std::rethrow_exception(context.failure);
	return static_cast<LineEndType>(result);
}
"#;
const CONTAINER: &str = r#"
bool LexInterface::UseContainerLexing() const noexcept {
	return notex_lex_interface_container(instance!=nullptr);
}
"#;
const CALLBACK: &str = r#"
	const auto native=[](void *opaque,int operation,Sci::Position a,Sci::Position b,int style,Sci::Position *result) noexcept {
		auto &context=*static_cast<Context *>(opaque);if(context.failure)return false;
		try {
			auto &self=context.self;
			switch(operation) {
			case 0:*result=self.pdoc!=nullptr;break;
			case 1:*result=self.instance!=nullptr;break;
			case 2:*result=self.performingStyle;break;
			case 3:self.performingStyle=a!=0;break;
			case 4:context.lengthDoc=self.pdoc->Length();*result=context.lengthDoc;break;
			case 5:PLATFORM_ASSERT(a>=0);PLATFORM_ASSERT(b<=context.lengthDoc);break;
			case 6:*result=self.pdoc->StyleAt(a);break;
			case 7:self.instance->Lex(a,b,style,self.pdoc);break;
			case 8:self.instance->Fold(a,b,style,self.pdoc);break;
			case 9:*result=self.instance->LineEndTypesSupported();break;
			}
			return true;
		}catch(...){context.failure=std::current_exception();return false;}
	};
"#;
