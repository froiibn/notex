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

static const Case cases[]={
{"rust_Case0",Original_rust::InvokeCase0,Port_rust::InvokeCase0},
{"rust_Case1",Original_rust::InvokeCase1,Port_rust::InvokeCase1},
};
