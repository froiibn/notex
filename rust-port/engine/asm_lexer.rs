//! Native assembler metadata around the Rust implementation.
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn generate(original: &Path, output: &Path) -> PathBuf {
    println!("cargo:rerun-if-changed={}", original.display());
    let text = fs::read_to_string(original)
        .expect("read Asm metadata")
        .replace("\r\n", "\n");
    let includes = &text[..text.find("namespace {").unwrap()];
    let start = text.find("struct OptionsAsm").unwrap();
    let end = text.find("void SCI_METHOD LexerAsm::Lex(").unwrap();
    let metadata = &text[start..end];
    let generated = output.join("notex_asm_lexer.cxx");
    fs::write(&generated,format!("{includes}\n#include \"Accessor.h\"\nnamespace {{\n{metadata}\n{WRAPPER}\n}}\nextern const LexerModule lmAsm(SCLEX_ASM,LexerAsm::LexerFactoryAsm,\"asm\",asmWordListDesc);\nextern const LexerModule lmAs(SCLEX_AS,LexerAsm::LexerFactoryAs,\"as\",asmWordListDesc);\n")).expect("write assembler Rust adapter");
    generated
}
const WRAPPER: &str = r#"
extern "C" void notex_asm_lex(void *,const void *,size_t,size_t,int,int,int);
extern "C" void notex_asm_fold(void *,const void *,size_t,size_t,int,int,const char *,size_t,const char *,size_t);
void SCI_METHOD LexerAsm::Lex(Sci_PositionU start,Sci_Position length,int init,IDocument *document){
 Accessor accessor(document,nullptr);const auto size=static_cast<Sci_PositionU>(accessor.Length());
 if(length<0||start>size||static_cast<Sci_PositionU>(length)>size-start)return;
 WordList *words[]={&cpuInstruction,&mathInstruction,&registers,&directive,&directiveOperand,&extInstruction,&directives4foldstart,&directives4foldend};
 notex_asm_lex(&accessor,words,start,static_cast<size_t>(length),init,options.commentChar.empty()?commentChar:options.commentChar.front(),options.Delimiter());
}
void SCI_METHOD LexerAsm::Fold(Sci_PositionU start,Sci_Position length,int init,IDocument *document){
 Accessor accessor(document,nullptr);const auto size=static_cast<Sci_PositionU>(accessor.Length());
 if(length<0||start>size||static_cast<Sci_PositionU>(length)>size-start)return;
 WordList *words[]={&cpuInstruction,&mathInstruction,&registers,&directive,&directiveOperand,&extInstruction,&directives4foldstart,&directives4foldend};
 notex_asm_fold(&accessor,words,start,static_cast<size_t>(length),init,(options.fold?1:0)|(options.foldSyntaxBased?2:0)|(options.foldCommentMultiline?4:0)|(options.foldCommentExplicit?8:0)|(options.foldExplicitAnywhere?16:0)|(options.foldCompact?32:0),options.foldExplicitStart.data(),options.foldExplicitStart.size(),options.foldExplicitEnd.data(),options.foldExplicitEnd.size());
}
"#;
