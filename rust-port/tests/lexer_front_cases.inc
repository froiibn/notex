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
namespace Original_asy {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_asy.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_asy {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_asy.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_ave {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_ave.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_ave {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_ave.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_avs {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_avs.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_avs {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_avs.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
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
namespace Original_batch {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_batch.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
}
namespace Port_batch {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_batch.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
}
namespace Original_bullant {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_bullant.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Port_bullant {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_bullant.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Original_cil {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_cil.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_cil {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_cil.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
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
namespace Original_csound {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_csound.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_csound {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_csound.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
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
namespace Original_diff {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_diff.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_diff {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_diff.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_eiffel {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_eiffel.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
static void InvokeCase2(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case2(start,length,initial,lists,accessor);}
}
namespace Port_eiffel {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_eiffel.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
static void InvokeCase2(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case2(start,length,initial,lists,accessor);}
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
namespace Original_gap {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_gap.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_gap {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_gap.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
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
namespace Original_inno {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_inno.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_inno {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_inno.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_json {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_json.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_json {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_json.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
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
namespace Original_maxima {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_maxima.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Port_maxima {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_maxima.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Original_metapost {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_metapost.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_metapost {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_metapost.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_mssql {
#include "lexer_front_fixture.inc"
#include "notex_reference_lexer_front_mssql.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_mssql {
#include "lexer_front_fixture.inc"
#include "notex_lexer_front_mssql.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}

static const Case cases[]={
{"asm_Case0",Original_asm::InvokeCase0,Port_asm::InvokeCase0},
{"asm_Case1",Original_asm::InvokeCase1,Port_asm::InvokeCase1},
{"asy_Case1",Original_asy::InvokeCase1,Port_asy::InvokeCase1},
{"ave_Case1",Original_ave::InvokeCase1,Port_ave::InvokeCase1},
{"avs_Case0",Original_avs::InvokeCase0,Port_avs::InvokeCase0},
{"avs_Case1",Original_avs::InvokeCase1,Port_avs::InvokeCase1},
{"baan_Case0",Original_baan::InvokeCase0,Port_baan::InvokeCase0},
{"baan_Case1",Original_baan::InvokeCase1,Port_baan::InvokeCase1},
{"bash_Case0",Original_bash::InvokeCase0,Port_bash::InvokeCase0},
{"bash_Case1",Original_bash::InvokeCase1,Port_bash::InvokeCase1},
{"basic_Case1",Original_basic::InvokeCase1,Port_basic::InvokeCase1},
{"batch_Case0",Original_batch::InvokeCase0,Port_batch::InvokeCase0},
{"bullant_Case0",Original_bullant::InvokeCase0,Port_bullant::InvokeCase0},
{"cil_Case0",Original_cil::InvokeCase0,Port_cil::InvokeCase0},
{"cil_Case1",Original_cil::InvokeCase1,Port_cil::InvokeCase1},
{"cpp_Case0",Original_cpp::InvokeCase0,Port_cpp::InvokeCase0},
{"cpp_Case1",Original_cpp::InvokeCase1,Port_cpp::InvokeCase1},
{"csound_Case1",Original_csound::InvokeCase1,Port_csound::InvokeCase1},
{"d_Case1",Original_d::InvokeCase1,Port_d::InvokeCase1},
{"dart_Case1",Original_dart::InvokeCase1,Port_dart::InvokeCase1},
{"diff_Case0",Original_diff::InvokeCase0,Port_diff::InvokeCase0},
{"diff_Case1",Original_diff::InvokeCase1,Port_diff::InvokeCase1},
{"eiffel_Case1",Original_eiffel::InvokeCase1,Port_eiffel::InvokeCase1},
{"eiffel_Case2",Original_eiffel::InvokeCase2,Port_eiffel::InvokeCase2},
{"fsharp_Case1",Original_fsharp::InvokeCase1,Port_fsharp::InvokeCase1},
{"gap_Case1",Original_gap::InvokeCase1,Port_gap::InvokeCase1},
{"gdscript_Case0",Original_gdscript::InvokeCase0,Port_gdscript::InvokeCase0},
{"gdscript_Case1",Original_gdscript::InvokeCase1,Port_gdscript::InvokeCase1},
{"haskell_Case0",Original_haskell::InvokeCase0,Port_haskell::InvokeCase0},
{"haskell_Case1",Original_haskell::InvokeCase1,Port_haskell::InvokeCase1},
{"hollywood_Case0",Original_hollywood::InvokeCase0,Port_hollywood::InvokeCase0},
{"html_Case0",Original_html::InvokeCase0,Port_html::InvokeCase0},
{"inno_Case0",Original_inno::InvokeCase0,Port_inno::InvokeCase0},
{"inno_Case1",Original_inno::InvokeCase1,Port_inno::InvokeCase1},
{"json_Case0",Original_json::InvokeCase0,Port_json::InvokeCase0},
{"json_Case1",Original_json::InvokeCase1,Port_json::InvokeCase1},
{"julia_Case0",Original_julia::InvokeCase0,Port_julia::InvokeCase0},
{"julia_Case1",Original_julia::InvokeCase1,Port_julia::InvokeCase1},
{"maxima_Case0",Original_maxima::InvokeCase0,Port_maxima::InvokeCase0},
{"metapost_Case0",Original_metapost::InvokeCase0,Port_metapost::InvokeCase0},
{"metapost_Case1",Original_metapost::InvokeCase1,Port_metapost::InvokeCase1},
{"mssql_Case0",Original_mssql::InvokeCase0,Port_mssql::InvokeCase0},
{"mssql_Case1",Original_mssql::InvokeCase1,Port_mssql::InvokeCase1}
};
