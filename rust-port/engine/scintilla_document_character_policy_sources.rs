use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind) in [
        (
            "bool Document::IsDBCSLeadByteNoExcept(char ch) const noexcept",
            0,
        ),
        (
            "bool Document::IsDBCSTrailByteNoExcept(char ch) const noexcept",
            1,
        ),
        (
            "unsigned char Document::DBCSMinTrailByte() const noexcept",
            2,
        ),
        (
            "int Document::DBCSDrawBytes(std::string_view text) const noexcept",
            3,
        ),
        (
            "EncodingFamily Document::CodePageFamily() const noexcept",
            4,
        ),
        (
            "bool Document::NextCharacter(Sci::Position &pos, int moveDir) const noexcept",
            5,
        ),
        ("bool Document::IsWordStartAt(Sci::Position pos) const", 6),
        ("bool Document::IsWordEndAt(Sci::Position pos) const", 7),
        (
            "CharacterExtracted Document::ExtractCharacter(Sci::Position position) const noexcept",
            8,
        ),
        (
            "bool Document::IsDBCSDualByteAt(Sci::Position pos) const noexcept",
            9,
        ),
        (
            "bool Document::IsCrLf(Sci::Position pos) const noexcept",
            10,
        ),
    ] {
        let start = source.find(signature).expect("character policy method");
        let end = start + source[start..].find("\n}\n").expect("character policy end") + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let invoke=match kind{
   0=>"return notex_scintilla_dbcs_lead(dbcsCodePage,static_cast<unsigned char>(ch));".to_owned(),
   1=>"return notex_scintilla_dbcs_trail(dbcsCodePage,static_cast<unsigned char>(ch));".to_owned(),
   2=>"return notex_document_dbcs_minimum(dbcsCodePage);".to_owned(),
   3=>"return notex_document_dbcs_draw(dbcsCodePage,reinterpret_cast<const unsigned char *>(text.data()),text.length());".to_owned(),
   4=>"return static_cast<EncodingFamily>(notex_document_code_page_family(dbcsCodePage,CpUtf8));".to_owned(),
   5=>"return notex_document_character_update(&pos,NextPosition(pos,moveDir));".to_owned(),
   _=>{
    let call=if kind==8{"const auto result=notex_document_character_extract(&context,native,position);".to_owned()}else{format!("const bool result=notex_document_character_predicate(&context,native,{},pos,dbcsCodePage);",match kind{6=>0,7=>1,9=>2,_=>3})};
    let ret=if kind==8{"return {result.character,result.width};"}else{"return result;"};
    format!("struct Context {{const Document &d;std::exception_ptr failure;}};\nContext context{{*this,{{}}}};\n{CALLBACK}\n{call}\nif(context.failure)std::rethrow_exception(context.failure);\n{ret}")
   }
  };
        let body = format!("{signature} {{\n{invoke}\n}}");
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("bool Document::IsCrLf(")
        .expect("character declaration position");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(
        output.join("notex_reference_document_character_policy.inc"),
        original,
    )
    .expect("character policy reference");
    fs::write(
        output.join("notex_document_character_policy_adapter.inc"),
        ported,
    )
    .expect("character policy adapter");
}
const DECLARATIONS: &str = r#"
static_assert(static_cast<int>(CharacterClass::word)==2&&static_cast<int>(CharacterClass::punctuation)==3);
static_assert(static_cast<int>(EncodingFamily::eightBit)==0&&static_cast<int>(EncodingFamily::unicode)==1&&static_cast<int>(EncodingFamily::dbcs)==2);
using NotexDocumentCharacterCall=bool (*)(void *,int,Sci::Position,Sci::Position *) noexcept;
struct NotexDocumentPolicyCharacter {unsigned int character,width;};
extern "C" bool notex_scintilla_dbcs_lead(int,unsigned char) noexcept;
extern "C" bool notex_scintilla_dbcs_trail(int,unsigned char) noexcept;
extern "C" unsigned char notex_document_dbcs_minimum(int) noexcept;
extern "C" int notex_document_dbcs_draw(int,const unsigned char *,size_t) noexcept;
extern "C" int notex_document_code_page_family(int,int) noexcept;
extern "C" bool notex_document_character_update(Sci::Position *,Sci::Position) noexcept;
extern "C" bool notex_document_character_predicate(void *,NotexDocumentCharacterCall,int,Sci::Position,int) noexcept;
extern "C" NotexDocumentPolicyCharacter notex_document_character_extract(void *,NotexDocumentCharacterCall,Sci::Position) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,Sci::Position a,Sci::Position *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:*reply=d.cb.UCharAt(a);break;
 case 1:*reply=d.LengthNoExcept();break;
 case 2:*reply=d.CharacterAfter(a).character;break;
 case 3:*reply=d.CharacterBefore(a).character;break;
 case 4:*reply=static_cast<int>(d.WordCharacterClass(static_cast<unsigned int>(a)));break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
