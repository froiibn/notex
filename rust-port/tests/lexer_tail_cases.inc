namespace Original_nim {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_nim.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_nim {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_nim.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_nix {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_nix.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
}
namespace Port_nix {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_nix.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
}
namespace Original_opal {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_opal.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Port_opal {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_opal.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Original_pascal {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_pascal.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_pascal {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_pascal.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_perl {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_perl.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_perl {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_perl.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_po {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_po.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_po {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_po.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_pov {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_pov.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_pov {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_pov.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_progress {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_progress.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_progress {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_progress.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_props {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_props.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_props {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_props.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_python {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_python.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_python {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_python.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_r {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_r.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_r {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_r.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_raku {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_raku.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_raku {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_raku.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_rebol {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_rebol.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_rebol {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_rebol.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_registry {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_registry.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_registry {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_registry.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_ruby {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_ruby.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_ruby {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_ruby.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_rust {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_rust.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_rust {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_rust.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_scriptol {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_scriptol.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_scriptol {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_scriptol.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_sml {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_sml.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_sml {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_sml.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_spice {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_spice.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Port_spice {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_spice.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Original_sql {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_sql.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_sql {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_sql.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_tcl {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_tcl.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Port_tcl {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_tcl.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Original_verilog {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_verilog.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_verilog {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_verilog.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Original_visualprolog {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_visualprolog.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
}
namespace Port_visualprolog {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_visualprolog.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
}
namespace Original_yaml {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_yaml.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_yaml {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_yaml.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_zig {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_zig.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
}
namespace Port_zig {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_zig.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
}

static const Case cases[]={
{"nim_Case1",Original_nim::InvokeCase1,Port_nim::InvokeCase1},
{"nix_Case0",Original_nix::InvokeCase0,Port_nix::InvokeCase0},
{"opal_Case0",Original_opal::InvokeCase0,Port_opal::InvokeCase0},
{"pascal_Case1",Original_pascal::InvokeCase1,Port_pascal::InvokeCase1},
{"perl_Case1",Original_perl::InvokeCase1,Port_perl::InvokeCase1},
{"po_Case0",Original_po::InvokeCase0,Port_po::InvokeCase0},
{"po_Case1",Original_po::InvokeCase1,Port_po::InvokeCase1},
{"pov_Case0",Original_pov::InvokeCase0,Port_pov::InvokeCase0},
{"pov_Case1",Original_pov::InvokeCase1,Port_pov::InvokeCase1},
{"progress_Case0",Original_progress::InvokeCase0,Port_progress::InvokeCase0},
{"progress_Case1",Original_progress::InvokeCase1,Port_progress::InvokeCase1},
{"props_Case0",Original_props::InvokeCase0,Port_props::InvokeCase0},
{"props_Case1",Original_props::InvokeCase1,Port_props::InvokeCase1},
{"python_Case0",Original_python::InvokeCase0,Port_python::InvokeCase0},
{"python_Case1",Original_python::InvokeCase1,Port_python::InvokeCase1},
{"r_Case1",Original_r::InvokeCase1,Port_r::InvokeCase1},
{"raku_Case1",Original_raku::InvokeCase1,Port_raku::InvokeCase1},
{"rebol_Case0",Original_rebol::InvokeCase0,Port_rebol::InvokeCase0},
{"rebol_Case1",Original_rebol::InvokeCase1,Port_rebol::InvokeCase1},
{"registry_Case0",Original_registry::InvokeCase0,Port_registry::InvokeCase0},
{"registry_Case1",Original_registry::InvokeCase1,Port_registry::InvokeCase1},
{"ruby_Case1",Original_ruby::InvokeCase1,Port_ruby::InvokeCase1},
{"rust_Case0",Original_rust::InvokeCase0,Port_rust::InvokeCase0},
{"rust_Case1",Original_rust::InvokeCase1,Port_rust::InvokeCase1},
{"scriptol_Case0",Original_scriptol::InvokeCase0,Port_scriptol::InvokeCase0},
{"scriptol_Case1",Original_scriptol::InvokeCase1,Port_scriptol::InvokeCase1},
{"sml_Case0",Original_sml::InvokeCase0,Port_sml::InvokeCase0},
{"sml_Case1",Original_sml::InvokeCase1,Port_sml::InvokeCase1},
{"spice_Case0",Original_spice::InvokeCase0,Port_spice::InvokeCase0},
{"sql_Case0",Original_sql::InvokeCase0,Port_sql::InvokeCase0},
{"sql_Case1",Original_sql::InvokeCase1,Port_sql::InvokeCase1},
{"tcl_Case0",Original_tcl::InvokeCase0,Port_tcl::InvokeCase0},
{"verilog_Case0",Original_verilog::InvokeCase0,Port_verilog::InvokeCase0},
{"verilog_Case1",Original_verilog::InvokeCase1,Port_verilog::InvokeCase1},
{"visualprolog_Case0",Original_visualprolog::InvokeCase0,Port_visualprolog::InvokeCase0},
{"yaml_Case0",Original_yaml::InvokeCase0,Port_yaml::InvokeCase0},
{"yaml_Case1",Original_yaml::InvokeCase1,Port_yaml::InvokeCase1},
{"zig_Case0",Original_zig::InvokeCase0,Port_zig::InvokeCase0}
};
