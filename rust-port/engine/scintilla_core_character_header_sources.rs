use std::{fs,path::Path};

fn body(source:&mut String,signature:&str,replacement:&str,keep_constexpr:bool) {
    let signature_start=source.find(signature).unwrap_or_else(||panic!("missing character header {signature}"));
    let start=signature_start+source[signature_start..].find('{').unwrap()+1;
    let mut depth=1;
    let mut end=start;
    for (offset,ch) in source[start..].char_indices() {
        match ch { '{'=>depth+=1,'}'=>depth-=1,_=>{} }
        if depth==0 {end=start+offset;break;}
    }
    assert!(end>start);
    if keep_constexpr {
        source.insert_str(start,&format!("\nif (!__builtin_is_constant_evaluated()) {{ {replacement} }}\n"));
    } else {source.replace_range(start..end,replacement);}
}

pub fn generate(repository:&Path,output:&Path) {
    let unicode=fs::read_to_string(repository.join("scintilla/src/UniConversion.cxx")).unwrap().replace("\r\n","\n");
    let start=unicode.find("const unsigned char UTF8BytesOfLead[256] = {").unwrap();
    let end=start+unicode[start..].find("};").unwrap()+2;
    fs::write(output.join("notex_reference_core_utf8_table.inc"),&unicode[start..end]).unwrap();
    fs::write(output.join("notex_core_character_header_abi.h"),r#"
#ifndef NOTEX_CORE_CHARACTER_HEADER_ABI
#define NOTEX_CORE_CHARACTER_HEADER_ABI
#include <cstddef>
#include <cstdint>
#include <type_traits>
extern "C" {
bool notex_character_predicate(unsigned int,int,int) noexcept;
long long notex_character_case_signed(long long,bool) noexcept;
unsigned long long notex_character_case_unsigned(unsigned long long,bool) noexcept;
struct NotexCoreCharacterPair { unsigned long long left,right; };
bool notex_core_character_any(const NotexCoreCharacterPair *,size_t) noexcept;
bool notex_core_character_predicate(unsigned int,int) noexcept;
int notex_core_unicode_decode(const unsigned char *) noexcept;
unsigned int notex_core_unicode_predicate(unsigned int,unsigned int,unsigned int,unsigned int) noexcept;
bool notex_core_unicode_sequence(unsigned int,const unsigned char *) noexcept;
bool notex_core_dbcs_page(int) noexcept;
uint16_t notex_core_dbcs_index(unsigned char,unsigned char) noexcept;
bool notex_core_is_word(unsigned char) noexcept;
bool notex_core_is_protected(bool,bool) noexcept;
bool notex_core_null_or_empty(const char *) noexcept;
int notex_core_category_for(void*,const unsigned char*,size_t,int,int(*)(void*,int)noexcept) noexcept;
int notex_core_category_size(int) noexcept;
}
template<typename T> constexpr auto NotexCoreCharacterNumber(T value)noexcept{
if constexpr(std::is_enum_v<T>)return static_cast<std::underlying_type_t<T>>(value);else return value;
}
template<typename A,typename B>constexpr NotexCoreCharacterPair NotexCoreCharacterComparison(A a,B b)noexcept{
using Common=decltype(+NotexCoreCharacterNumber(a)+ +NotexCoreCharacterNumber(b));
return {static_cast<unsigned long long>(static_cast<Common>(NotexCoreCharacterNumber(a))),static_cast<unsigned long long>(static_cast<Common>(NotexCoreCharacterNumber(b)))};
}
#endif
"#).unwrap();
    for name in ["CharacterType.h","UniConversion.h","DBCS.h","CharClassify.h","Style.h","CharacterCategoryMap.h","UniqueString.h"] {
        let mut source=fs::read_to_string(repository.join("scintilla/src").join(name)).unwrap().replace("\r\n","\n");
        source.insert_str(0,"#include \"notex_core_character_header_abi.h\"\n");
        match name {
            "CharacterType.h"=>{
                for (signature,op) in [("IsASpace(int",0),("IsSpaceOrTab(int",1),("IsADigit(int ch)",2),("IsADigit(int ch, int base)",5),("IsASCII(int",6),("IsLowerCase(int",7),("IsUpperCase(int",8),("IsUpperOrLowerCase(int",9),("IsAlphaNumeric(int",10)] {
                    body(&mut source,signature,&format!("return notex_character_predicate({op},ch,{});",if op==5{"base"}else{"0"}),true);
                }
                for (signature,op) in [("IsControl(int",0),("IsEOLCharacter(int",1),("IsBreakSpace(int",2),("IsPunctuation(int",3)] {body(&mut source,signature,&format!("return notex_core_character_predicate({op},ch);"),true);}
                // Primitive/enum instantiations have no overloaded operators or temporaries.
                // Other template contracts retain the original native C++ operators.
                let signature="constexpr bool AnyOf(T t, Args... args) noexcept";
                let pos=source.find(signature).unwrap();
                let open=pos+source[pos..].find('{').unwrap()+1;
                source.insert_str(open,r#"
if constexpr ((std::is_integral_v<T>||std::is_enum_v<T>)&&sizeof(T)<=8&&(((std::is_integral_v<Args>||std::is_enum_v<Args>)&&sizeof(Args)<=8)&&...)) {
if (!__builtin_is_constant_evaluated()) {
const NotexCoreCharacterPair pairs[]={{0,0},NotexCoreCharacterComparison(t,args)...};
return notex_core_character_any(pairs+1,sizeof...(Args));
}}
"#);
                for (signature,upper) in [("constexpr T MakeUpperCase(T ch)",true),("constexpr T MakeLowerCase(T ch)",false)] {
                    let pos=source.find(signature).unwrap();let open=pos+source[pos..].find('{').unwrap()+1;
                    source.insert_str(open,&format!(r#"
if constexpr(std::is_integral_v<T>&&sizeof(T)<=8){{if(!__builtin_is_constant_evaluated()){{
if constexpr(std::is_signed_v<T>)return static_cast<T>(notex_character_case_signed(ch,{upper}));
else return static_cast<T>(notex_character_case_unsigned(ch,{upper}));
}}}}
"#));
                }
            },
            "UniConversion.h"=>{
                body(&mut source,"inline int UnicodeFromUTF8(const unsigned char *us)","return notex_core_unicode_decode(us);",false);
                for (signature,op,args) in [("UTF8IsTrailByte(unsigned",0,"ch,0,0"),("UTF8IsFirstByte(unsigned",1,"ch,0,0"),("UTF8IsAscii(unsigned",2,"ch,0,0"),("UTF8IsAscii(char",2,"static_cast<unsigned char>(ch),0,0"),("UTF8IsMultibyteLineEnd(unsigned",5,"ch0,ch1,ch2"),("IsSurrogate(wchar_t",6,"static_cast<unsigned int>(uch),0,0"),("UTF16CharLength(wchar_t",7,"static_cast<unsigned int>(uch),0,0"),("UTF16LengthFromUTF8ByteCount(unsigned",8,"byteCount,0,0")] {
                    body(&mut source,signature,&format!("return notex_core_unicode_predicate({op},{args});"),true);
                }
                body(&mut source,"UTF8IsSeparator(const unsigned char *us)","return notex_core_unicode_sequence(3,us);",true);
                body(&mut source,"UTF8IsNEL(const unsigned char *us)","return notex_core_unicode_sequence(4,us);",true);
            },
            "DBCS.h"=>{
                body(&mut source,"IsDBCSCodePage(int codePage)","return notex_core_dbcs_page(codePage);",true);
                body(&mut source,"DBCSIndex(char ch1, char ch2)","return notex_core_dbcs_index(static_cast<unsigned char>(ch1),static_cast<unsigned char>(ch2));",true);
            },
            "CharClassify.h"=>body(&mut source,"bool IsWord(unsigned char ch)","return notex_core_is_word(static_cast<unsigned char>(charClass[ch]));",false),
            "Style.h"=>body(&mut source,"bool IsProtected() const noexcept","return notex_core_is_protected(changeable,visible);",false),
            "UniqueString.h"=>body(&mut source,"IsNullOrEmpty(const char *text)","return notex_core_null_or_empty(text);",true),
            "CharacterCategoryMap.h"=>body(&mut source,"CharacterCategory CategoryFor(int character)",r#"return static_cast<CharacterCategory>(notex_core_category_for(nullptr,dense.data(),dense.size(),character,[](void*,int value)noexcept->int{return CategoriseCharacter(value);}));"#,false),
            _=>unreachable!()
        }
        fs::write(output.join(name),source).unwrap();
    }
}

// The small category optimization controller is an existing native ABI adapter,
// not vendor source. Preserve its vector allocation and replace only the clamp.
pub fn category_adapter(manifest:&Path,output:&Path)->std::path::PathBuf {
    let original=fs::read_to_string(manifest.join("engine/scintilla_character.cxx")).unwrap().replace("\r\n","\n");
    assert!(original.contains("std::clamp(countCharacters, 256, 0x110000)"));
    let generated=original.replace("std::clamp(countCharacters, 256, 0x110000)","notex_core_category_size(countCharacters)");
    let path=output.join("notex_scintilla_character.cxx");fs::write(&path,generated).unwrap();path
}
