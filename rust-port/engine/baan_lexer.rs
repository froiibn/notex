//! Baan properties and keyword ABI around the Rust implementation.
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn generate(original: &Path, output: &Path) -> PathBuf {
    println!("cargo:rerun-if-changed={}", original.display());
    let text = fs::read_to_string(original)
        .expect("read Baan metadata")
        .replace("\r\n", "\n");
    let includes = &text[..text.find("namespace {").unwrap()];
    let opts = &text[text.find("struct OptionsBaan").unwrap()
        ..text.find("static inline bool IsAWordChar").unwrap()];
    let class = &text[text.find("class LexerBaan").unwrap()
        ..text.find("void SCI_METHOD LexerBaan::Lex(").unwrap()];
    let generated = output.join("notex_baan_lexer.cxx");
    fs::write(&generated,format!("{includes}\n#include \"Accessor.h\"\nnamespace {{\n{opts}\nclass WordListAbridged:public WordList {{public:bool kwAbridged=false;bool kwHasSection=false;}};\n}}\n{class}\n{WRAPPER}\nextern const LexerModule lmBaan(SCLEX_BAAN,LexerBaan::LexerFactoryBaan,\"baan\",baanWordLists);\n")).expect("write Baan Rust adapter");
    generated
}
const WRAPPER: &str = r#"
extern "C" void notex_baan_lex(void *,const void *,size_t,size_t,int,unsigned,bool);
extern "C" void notex_baan_fold(void *,size_t,size_t,int,unsigned);
void SCI_METHOD LexerBaan::Lex(Sci_PositionU start,Sci_Position length,int init,IDocument *document){
 Accessor accessor(document,nullptr);const auto size=static_cast<Sci_PositionU>(accessor.Length());if(length<0||start>size||static_cast<Sci_PositionU>(length)>size-start)return;
 WordListAbridged *lists[]={&keywords,&keywords2,&keywords3,&keywords4,&keywords5,&keywords6,&keywords7,&keywords8,&keywords9};
 WordList *words[9];unsigned flags=0;for(unsigned i=0;i<9;i++){words[i]=lists[i];if(lists[i]->kwAbridged)flags|=1U<<i;if(lists[i]->kwHasSection)flags|=1U<<(i+9);}
 notex_baan_lex(&accessor,words,start,static_cast<size_t>(length),init,flags,options.baanStylingWithinPreprocessor);
}
void SCI_METHOD LexerBaan::Fold(Sci_PositionU start,Sci_Position length,int init,IDocument *document){
 Accessor accessor(document,nullptr);const auto size=static_cast<Sci_PositionU>(accessor.Length());if(length<0||start>size||static_cast<Sci_PositionU>(length)>size-start)return;
 const unsigned flags=(options.fold?1:0)|(options.foldComment?2:0)|(options.foldPreprocessor?4:0)|(options.foldCompact?8:0)|(options.baanFoldSyntaxBased?16:0)|(options.baanFoldKeywordsBased?32:0)|(options.baanFoldSections?64:0)|(options.baanFoldInnerLevel?128:0);
 notex_baan_fold(&accessor,start,static_cast<size_t>(length),init,flags);
}
"#;
