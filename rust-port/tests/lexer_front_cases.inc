namespace Original_apdl {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_apdl.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_apdl {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_apdl.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_asm {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_asm.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_asm {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_asm.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_baan {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_baan.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_baan {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_baan.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_bash {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_bash.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_bash {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_bash.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_basic {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_basic.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_basic {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_basic.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_bibtex {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_bibtex.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Port_bibtex {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_bibtex.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Original_cmake {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_cmake.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_cmake {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_cmake.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_conf {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_conf.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Port_conf {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_conf.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Original_cpp {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_cpp.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_cpp {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_cpp.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_crontab {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_crontab.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Port_crontab {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_crontab.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Original_d {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_d.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_d {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_d.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_dart {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_dart.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_dart {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_dart.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_dmap {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_dmap.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_dmap {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_dmap.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_dmis {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_dmis.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_dmis {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_dmis.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_edifact {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_edifact.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_edifact {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_edifact.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_escript {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_escript.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_escript {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_escript.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_flagship {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_flagship.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_flagship {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_flagship.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_fsharp {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_fsharp.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_fsharp {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_fsharp.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_gdscript {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_gdscript.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_gdscript {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_gdscript.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_gui4cli {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_gui4cli.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_gui4cli {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_gui4cli.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_haskell {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_haskell.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_haskell {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_haskell.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_hollywood {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_hollywood.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
}
namespace Port_hollywood {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_hollywood.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
}
namespace Original_html {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_html.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
}
namespace Port_html {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_html.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
}
namespace Original_julia {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_julia.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_julia {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_julia.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_lisp {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_lisp.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_lisp {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_lisp.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_lot {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_lot.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_lot {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_lot.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_lout {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_lout.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_lout {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_lout.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_make {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_make.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
}
namespace Port_make {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_make.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
}

static const Case cases[]={
{"apdl_Case1",Original_apdl::InvokeCase1,Port_apdl::InvokeCase1},
{"asm_Case0",Original_asm::InvokeCase0,Port_asm::InvokeCase0},
{"asm_Case1",Original_asm::InvokeCase1,Port_asm::InvokeCase1},
{"baan_Case0",Original_baan::InvokeCase0,Port_baan::InvokeCase0},
{"baan_Case1",Original_baan::InvokeCase1,Port_baan::InvokeCase1},
{"bash_Case0",Original_bash::InvokeCase0,Port_bash::InvokeCase0},
{"bash_Case1",Original_bash::InvokeCase1,Port_bash::InvokeCase1},
{"basic_Case1",Original_basic::InvokeCase1,Port_basic::InvokeCase1},
{"bibtex_Case0",Original_bibtex::InvokeCase0,Port_bibtex::InvokeCase0},
{"cmake_Case0",Original_cmake::InvokeCase0,Port_cmake::InvokeCase0},
{"cmake_Case1",Original_cmake::InvokeCase1,Port_cmake::InvokeCase1},
{"conf_Case0",Original_conf::InvokeCase0,Port_conf::InvokeCase0},
{"cpp_Case0",Original_cpp::InvokeCase0,Port_cpp::InvokeCase0},
{"cpp_Case1",Original_cpp::InvokeCase1,Port_cpp::InvokeCase1},
{"crontab_Case0",Original_crontab::InvokeCase0,Port_crontab::InvokeCase0},
{"d_Case1",Original_d::InvokeCase1,Port_d::InvokeCase1},
{"dart_Case1",Original_dart::InvokeCase1,Port_dart::InvokeCase1},
{"dmap_Case0",Original_dmap::InvokeCase0,Port_dmap::InvokeCase0},
{"dmap_Case1",Original_dmap::InvokeCase1,Port_dmap::InvokeCase1},
{"dmis_Case1",Original_dmis::InvokeCase1,Port_dmis::InvokeCase1},
{"edifact_Case0",Original_edifact::InvokeCase0,Port_edifact::InvokeCase0},
{"edifact_Case1",Original_edifact::InvokeCase1,Port_edifact::InvokeCase1},
{"escript_Case0",Original_escript::InvokeCase0,Port_escript::InvokeCase0},
{"escript_Case1",Original_escript::InvokeCase1,Port_escript::InvokeCase1},
{"flagship_Case0",Original_flagship::InvokeCase0,Port_flagship::InvokeCase0},
{"flagship_Case1",Original_flagship::InvokeCase1,Port_flagship::InvokeCase1},
{"fsharp_Case1",Original_fsharp::InvokeCase1,Port_fsharp::InvokeCase1},
{"gdscript_Case0",Original_gdscript::InvokeCase0,Port_gdscript::InvokeCase0},
{"gdscript_Case1",Original_gdscript::InvokeCase1,Port_gdscript::InvokeCase1},
{"gui4cli_Case1",Original_gui4cli::InvokeCase1,Port_gui4cli::InvokeCase1},
{"haskell_Case0",Original_haskell::InvokeCase0,Port_haskell::InvokeCase0},
{"haskell_Case1",Original_haskell::InvokeCase1,Port_haskell::InvokeCase1},
{"hollywood_Case0",Original_hollywood::InvokeCase0,Port_hollywood::InvokeCase0},
{"html_Case0",Original_html::InvokeCase0,Port_html::InvokeCase0},
{"julia_Case0",Original_julia::InvokeCase0,Port_julia::InvokeCase0},
{"julia_Case1",Original_julia::InvokeCase1,Port_julia::InvokeCase1},
{"lisp_Case0",Original_lisp::InvokeCase0,Port_lisp::InvokeCase0},
{"lisp_Case1",Original_lisp::InvokeCase1,Port_lisp::InvokeCase1},
{"lot_Case0",Original_lot::InvokeCase0,Port_lot::InvokeCase0},
{"lot_Case1",Original_lot::InvokeCase1,Port_lot::InvokeCase1},
{"lout_Case1",Original_lout::InvokeCase1,Port_lout::InvokeCase1},
{"make_Case0",Original_make::InvokeCase0,Port_make::InvokeCase0}
};
