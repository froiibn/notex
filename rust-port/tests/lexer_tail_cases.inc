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
namespace Original_plm {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_plm.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_plm {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_plm.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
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
namespace Original_powershell {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_powershell.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_powershell {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_powershell.inc"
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
namespace Original_ps {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_ps.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_ps {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_ps.inc"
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
namespace Original_sas {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_sas.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_sas {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_sas.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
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
namespace Original_search_result {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_search_result.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_search_result {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_search_result.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_sinex {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_sinex.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_sinex {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_sinex.inc"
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
namespace Original_sorcus {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_sorcus.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Port_sorcus {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_sorcus.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
}
namespace Original_specman {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_specman.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_specman {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_specman.inc"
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
namespace Original_stata {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_stata.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_stata {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_stata.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_sttxt {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_sttxt.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_sttxt {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_sttxt.inc"
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_tal {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_tal.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_tal {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_tal.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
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
namespace Original_toml {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_toml.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Port_toml {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_toml.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case0(start,length,initial,lists,accessor);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Accessor accessor(&document);WordList*lists[16]{};for(auto&p:lists)p=&keywords;Case1(start,length,initial,lists,accessor);}
}
namespace Original_vb {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_vb.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_vb {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_vb.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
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
namespace Original_x12 {
#include "lexer_tail_fixture.inc"
#include "notex_reference_lexer_tail_x12.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
}
namespace Port_x12 {
#include "lexer_tail_fixture.inc"
#include "notex_lexer_tail_x12.inc"
static void InvokeCase0(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case0(start,length,initial,&document);}
static void InvokeCase1(size_t start,ptrdiff_t length,int initial){Setup();IDocument document;Case1(start,length,initial,&document);}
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
{"plm_Case0",Original_plm::InvokeCase0,Port_plm::InvokeCase0},
{"plm_Case1",Original_plm::InvokeCase1,Port_plm::InvokeCase1},
{"po_Case0",Original_po::InvokeCase0,Port_po::InvokeCase0},
{"po_Case1",Original_po::InvokeCase1,Port_po::InvokeCase1},
{"pov_Case0",Original_pov::InvokeCase0,Port_pov::InvokeCase0},
{"pov_Case1",Original_pov::InvokeCase1,Port_pov::InvokeCase1},
{"powershell_Case1",Original_powershell::InvokeCase1,Port_powershell::InvokeCase1},
{"progress_Case0",Original_progress::InvokeCase0,Port_progress::InvokeCase0},
{"progress_Case1",Original_progress::InvokeCase1,Port_progress::InvokeCase1},
{"props_Case0",Original_props::InvokeCase0,Port_props::InvokeCase0},
{"props_Case1",Original_props::InvokeCase1,Port_props::InvokeCase1},
{"ps_Case1",Original_ps::InvokeCase1,Port_ps::InvokeCase1},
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
{"sas_Case1",Original_sas::InvokeCase1,Port_sas::InvokeCase1},
{"scriptol_Case0",Original_scriptol::InvokeCase0,Port_scriptol::InvokeCase0},
{"scriptol_Case1",Original_scriptol::InvokeCase1,Port_scriptol::InvokeCase1},
{"search_result_Case0",Original_search_result::InvokeCase0,Port_search_result::InvokeCase0},
{"search_result_Case1",Original_search_result::InvokeCase1,Port_search_result::InvokeCase1},
{"sinex_Case0",Original_sinex::InvokeCase0,Port_sinex::InvokeCase0},
{"sinex_Case1",Original_sinex::InvokeCase1,Port_sinex::InvokeCase1},
{"sml_Case0",Original_sml::InvokeCase0,Port_sml::InvokeCase0},
{"sml_Case1",Original_sml::InvokeCase1,Port_sml::InvokeCase1},
{"sorcus_Case0",Original_sorcus::InvokeCase0,Port_sorcus::InvokeCase0},
{"specman_Case0",Original_specman::InvokeCase0,Port_specman::InvokeCase0},
{"specman_Case1",Original_specman::InvokeCase1,Port_specman::InvokeCase1},
{"spice_Case0",Original_spice::InvokeCase0,Port_spice::InvokeCase0},
{"sql_Case0",Original_sql::InvokeCase0,Port_sql::InvokeCase0},
{"sql_Case1",Original_sql::InvokeCase1,Port_sql::InvokeCase1},
{"stata_Case1",Original_stata::InvokeCase1,Port_stata::InvokeCase1},
{"sttxt_Case1",Original_sttxt::InvokeCase1,Port_sttxt::InvokeCase1},
{"tal_Case0",Original_tal::InvokeCase0,Port_tal::InvokeCase0},
{"tal_Case1",Original_tal::InvokeCase1,Port_tal::InvokeCase1},
{"tcl_Case0",Original_tcl::InvokeCase0,Port_tcl::InvokeCase0},
{"toml_Case0",Original_toml::InvokeCase0,Port_toml::InvokeCase0},
{"toml_Case1",Original_toml::InvokeCase1,Port_toml::InvokeCase1},
{"vb_Case0",Original_vb::InvokeCase0,Port_vb::InvokeCase0},
{"vb_Case1",Original_vb::InvokeCase1,Port_vb::InvokeCase1},
{"verilog_Case0",Original_verilog::InvokeCase0,Port_verilog::InvokeCase0},
{"verilog_Case1",Original_verilog::InvokeCase1,Port_verilog::InvokeCase1},
{"visualprolog_Case0",Original_visualprolog::InvokeCase0,Port_visualprolog::InvokeCase0},
{"x12_Case0",Original_x12::InvokeCase0,Port_x12::InvokeCase0},
{"x12_Case1",Original_x12::InvokeCase1,Port_x12::InvokeCase1},
{"yaml_Case0",Original_yaml::InvokeCase0,Port_yaml::InvokeCase0},
{"yaml_Case1",Original_yaml::InvokeCase1,Port_yaml::InvokeCase1},
{"zig_Case0",Original_zig::InvokeCase0,Port_zig::InvokeCase0}
};
