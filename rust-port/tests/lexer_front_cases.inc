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

static const Case cases[]={
{"cpp_Case0",Original_cpp::InvokeCase0,Port_cpp::InvokeCase0},
{"cpp_Case1",Original_cpp::InvokeCase1,Port_cpp::InvokeCase1},
};
