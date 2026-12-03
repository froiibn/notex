// Differential checks against the untouched shared lexer implementations.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdlib>
#include <cstring>
#include <cstdio>
#include <memory>
#include <map>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include "ILexer.h"
#include "Scintilla.h"
#include "SciLexer.h"
#include "PropSetSimple.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "LexerModule.h"
#include "LexerBase.h"
#include "LexerSimple.h"
#include "OptionSet.h"
#include "DefaultLexer.h"
#include "Lexilla.h"
#include "TestDocument.h"
#undef PROPSETSIMPLE_H
#undef WORDLIST_H
#undef LEXACCESSOR_H
#undef ACCESSOR_H
#undef LEXERMODULE_H
#undef LEXERBASE_H
#undef LEXERSIMPLE_H
#undef OPTIONSET_H
#undef DEFAULTLEXER_H
#define Lexilla NotexReferenceLexilla
#include "PropSetSimple.h"
#include "WordList.h"
#include "../../lexilla/lexlib/LexAccessor.h"
#include "Accessor.h"
#include "LexerModule.h"
#include "LexerBase.h"
#include "LexerSimple.h"
#include "../../lexilla/lexlib/OptionSet.h"
#include "DefaultLexer.h"
#undef Lexilla

namespace {
namespace Original = NotexReferenceLexilla;
struct Range { size_t start; ptrdiff_t length; int style; };
Range portRange{}, originalRange{};
void PortFold(size_t start, ptrdiff_t length, int style, Lexilla::WordList *[], Lexilla::Accessor &) { portRange = {start, length, style}; }
void OriginalFold(size_t start, ptrdiff_t length, int style, Original::WordList *[], Original::Accessor &) { originalRange = {start, length, style}; }
void PortLex(size_t start, ptrdiff_t length, int, Lexilla::WordList *[], Lexilla::Accessor &accessor) {
    accessor.StartAt(start); accessor.StartSegment(start); accessor.ColourTo(start + length - 1, 7);
}
void OriginalLex(size_t start, ptrdiff_t length, int, Original::WordList *[], Original::Accessor &accessor) {
    accessor.StartAt(start); accessor.StartSegment(start); accessor.ColourTo(start + length - 1, 7);
}
bool Text(const char *a, const char *b) { return (!a || !b) ? a == b : std::strcmp(a, b) == 0; }
bool Defaults(Scintilla::ILexer5 *a, Scintilla::ILexer5 *b) {
    if (a->Version() != b->Version() || a->LineEndTypesSupported() != b->LineEndTypesSupported() ||
        a->NamedStyles() != b->NamedStyles() || !Text(a->GetName(), b->GetName()) || a->GetIdentifier() != b->GetIdentifier() ||
        !Text(a->PropertyNames(), b->PropertyNames()) || !Text(a->DescribeWordListSets(), b->DescribeWordListSets()) ||
        !Text(a->GetSubStyleBases(), b->GetSubStyleBases()) || a->DistanceToSecondaryStyles() != b->DistanceToSecondaryStyles()) return false;
    for (int style = 0; style < a->NamedStyles() + 3; ++style) {
        if (!Text(a->NameOfStyle(style), b->NameOfStyle(style)) || !Text(a->TagsOfStyle(style), b->TagsOfStyle(style)) ||
            !Text(a->DescriptionOfStyle(style), b->DescriptionOfStyle(style)) || a->StyleFromSubStyle(style) != b->StyleFromSubStyle(style) ||
            a->PrimaryStyleFromStyle(style) != b->PrimaryStyleFromStyle(style) || a->SubStylesStart(style) != b->SubStylesStart(style) ||
            a->SubStylesLength(style) != b->SubStylesLength(style) || a->AllocateSubStyles(style, 2) != b->AllocateSubStyles(style, 2)) return false;
    }
    for (const char *key : {"", "fold", "missing", "한글"}) {
        if (a->PropertyType(key) != b->PropertyType(key) || !Text(a->DescribeProperty(key), b->DescribeProperty(key)) ||
            !Text(a->PropertyGet(key), b->PropertyGet(key))) return false;
        for (const char *value : {"", "0", "1", "-1", "alpha beta", "한글"}) {
            if (a->PropertySet(key, value) != b->PropertySet(key, value) ||
                a->PropertySet(key, value) != b->PropertySet(key, value) || !Text(a->PropertyGet(key), b->PropertyGet(key))) return false;
        }
    }
    for (int index = 0; index < KEYWORDSET_MAX + 4; ++index) {
        for (const char *words : {"", "alpha beta", "beta alpha", "한글 키워드", "^GTK_"}) {
            if (a->WordListSet(index, words) != b->WordListSet(index, words) || a->WordListSet(index, words) != b->WordListSet(index, words)) return false;
        }
    }
    if (a->PrivateCall(0, nullptr) != b->PrivateCall(0, nullptr)) return false;
    a->FreeSubStyles(); b->FreeSubStyles(); a->SetIdentifiers(0, "one two"); b->SetIdentifiers(0, "one two");
    // The original has undefined behavior on negative indexes. The new bridge
    // must reject them safely without weakening valid-input compatibility.
    return a->WordListSet(-1, "invalid") == -1 && Text(a->NameOfStyle(-1), "") && Text(a->TagsOfStyle(-1), "");
}
template <typename Base> class DefaultFixture final : public Base {
public:
    using Base::Base;
    void SCI_METHOD Lex(size_t, ptrdiff_t, int, Scintilla::IDocument *) override {}
};
template <typename Interface> struct OptionFixture final : Interface {
    const char *PropertyNames() const noexcept override { return "fixture.flag\nfixture.number"; }
    int PropertyType(const char *name) const override { return std::strcmp(name, "fixture.number") == 0 ? SC_TYPE_INTEGER : SC_TYPE_BOOLEAN; }
    const char *DescribeProperty(const char *) const override { return "fixture description"; }
    const char *PropertyGet(const char *) const override { return "42"; }
    const char *DescribeWordListSets() const noexcept override { return "first\nsecond"; }
};

bool BaseAndModule() {
    const Lexilla::LexicalClass classes[] = {{7, "first", "code", "한글 설명"}, {42, "second", "comment", "second style"}};
    const Original::LexicalClass originalClasses[] = {{7, "first", "code", "한글 설명"}, {42, "second", "comment", "second style"}};
    const char *empty[] = {nullptr};
    const char *descriptions[] = {"", "keywords", "", "한글", nullptr};
    for (const auto words : std::array<const char *const *, 3>{nullptr, empty, descriptions}) {
        Lexilla::LexerModule a(7001, PortLex, "fixture", PortFold, words, classes, 2);
        Original::LexerModule b(7001, OriginalLex, "fixture", OriginalFold, words, originalClasses, 2);
        if (a.GetNumWordLists() != b.GetNumWordLists() || a.GetLanguage() != b.GetLanguage() || a.NamedStyles() != b.NamedStyles()) return false;
        for (int index = 0; index < a.GetNumWordLists(); ++index) if (!Text(a.GetWordListDescription(index), b.GetWordListDescription(index))) return false;
        if (!Text(a.GetWordListDescription(-1), "") || !Text(a.GetWordListDescription(100), "")) return false;
        auto port = a.Create(); auto original = b.Create();
        if (!Defaults(port, original)) { port->Release(); original->Release(); return false; }
        const std::string content = "zero\r\none\ntwo\rthree\n한글\n";
        TestDocument x, y; x.Set(content); y.Set(content);
        port->Lex(0, content.size(), 0, &x); original->Lex(0, content.size(), 0, &y);
        for (size_t position = 0; position < content.size(); ++position) if (x.StyleAt(position) != y.StyleAt(position) || x.StyleAt(position) != 7) return false;
        for (const char *fold : {"0", "1", "-1", "invalid"}) {
            port->PropertySet("fold", fold); original->PropertySet("fold", fold);
            for (size_t start = 0; start <= content.size(); ++start) {
                for (int style : {0, 19, 255}) {
                    portRange = originalRange = {9999, -9999, -7};
                    port->Fold(start, content.size() - start, style, &x);
                    original->Fold(start, content.size() - start, style, &y);
                    if (portRange.start != originalRange.start || portRange.length != originalRange.length || portRange.style != originalRange.style) return false;
                }
            }
        }
        port->Release(); original->Release();
    }
    DefaultFixture<Lexilla::DefaultLexer> port("default", 7002, classes, 2);
    DefaultFixture<Original::DefaultLexer> original("default", 7002, originalClasses, 2);
    if (!Defaults(&port, &original)) return false;
    OptionFixture<Lexilla::OptionSetInterface> portOptions;
    OptionFixture<Original::OptionSetInterface> originalOptions;
    port.SetOptionSet(&portOptions); original.SetOptionSet(&originalOptions);
    if (!Defaults(&port, &original) || port.PropertyType("fixture.number") != SC_TYPE_INTEGER) return false;
    return true;
}

}

namespace {
struct ControllerDocument:TestDocument{mutable std::vector<std::array<ptrdiff_t,2>>trace;mutable int fail=-1;void Hit(int op,ptrdiff_t a)const{trace.push_back({op,a});if(static_cast<int>(trace.size())==fail)throw std::runtime_error("module document failure");}
int SCI_METHOD CodePage()const override{Hit(1,0);return TestDocument::CodePage();}
Sci_Position SCI_METHOD Length()const override{Hit(2,0);return TestDocument::Length();}
int SCI_METHOD Version()const override{Hit(3,0);return TestDocument::Version();}
Sci_Position SCI_METHOD LineFromPosition(Sci_Position p)const override{Hit(4,p);return TestDocument::LineFromPosition(p);}
Sci_Position SCI_METHOD LineStart(Sci_Position p)const override{Hit(5,p);return TestDocument::LineStart(p);}
char SCI_METHOD StyleAt(Sci_Position p)const override{Hit(6,p);return TestDocument::StyleAt(p);}
};
template<class Interface>struct ThrowOptions:Interface{int fail=0;const char*PropertyNames()const noexcept override{return "names";}int PropertyType(const char*)const override{if(fail==1)throw std::runtime_error("property failure");return SC_TYPE_INTEGER;}const char*DescribeProperty(const char*)const override{if(fail==2)throw std::runtime_error("description failure");return "description";}const char*PropertyGet(const char*)const override{if(fail==4)throw std::runtime_error("get failure");return "value";}const char*DescribeWordListSets()const noexcept override{return "first\nsecond";}};
bool ControllerExceptions(){size_t cases=0;const char*descriptions[]={"first","second",nullptr};Lexilla::LexerModule a(7007,PortLex,"controller",PortFold,descriptions);Original::LexerModule b(7007,OriginalLex,"controller",OriginalFold,descriptions);const std::string content="zero\r\none\ntwo\rthree\n";
for(int mode=0;mode<3;++mode)for(size_t start=0;start<=content.size();++start)for(int fail=-1;fail<12;++fail){auto x=a.Create();auto y=b.Create();ControllerDocument dx,dy;dx.Set(content);dy.Set(content);x->PropertySet("fold",mode==2?"0":"1");y->PropertySet("fold",mode==2?"0":"1");dx.fail=dy.fail=fail;bool fx=false,fy=false;portRange=originalRange={9999,-9999,-1};try{if(mode==0)x->Lex(start,content.size()-start,13,&dx);else x->Fold(start,content.size()-start,13,&dx);}catch(...){fx=true;}try{if(mode==0)y->Lex(start,content.size()-start,13,&dy);else y->Fold(start,content.size()-start,13,&dy);}catch(...){fy=true;}if(fx!=fy||dx.trace!=dy.trace||portRange.start!=originalRange.start||portRange.length!=originalRange.length||portRange.style!=originalRange.style){std::fprintf(stderr,"lexer base controller document mismatch mode=%d start=%zu fail=%d trace=%zu/%zu caught=%d/%d\n",mode,start,fail,dx.trace.size(),dy.trace.size(),fx,fy);return false;}x->Release();y->Release();++cases;}
DefaultFixture<Lexilla::DefaultLexer>x("default",7008);DefaultFixture<Original::DefaultLexer>y("default",7008);ThrowOptions<Lexilla::OptionSetInterface>ox;ThrowOptions<Original::OptionSetInterface>oy;x.SetOptionSet(&ox);y.SetOptionSet(&oy);for(int fail:{0,1,2,4})for(int op=0;op<5;++op){ox.fail=oy.fail=fail;bool fx=false,fy=false;auto call=[&](auto&e){switch(op){case 0:e.PropertyNames();break;case 1:e.PropertyType("key");break;case 2:e.DescribeProperty("key");break;case 3:e.DescribeWordListSets();break;case 4:e.PropertyGet("key");break;}};try{call(x);}catch(...){fx=true;}try{call(y);}catch(...){fy=true;}if(fx!=fy)return false;++cases;}
const auto fa=+[]()->Scintilla::ILexer5*{return new DefaultFixture<Lexilla::DefaultLexer>("factory",7010);};const auto fb=+[]()->Scintilla::ILexer5*{return new DefaultFixture<Original::DefaultLexer>("factory",7010);};Lexilla::LexerModule ma(7010,fa,"factory");Original::LexerModule mb(7010,fb,"factory");auto pa=ma.Create();auto pb=mb.Create();if(!Defaults(pa,pb))return false;pa->Release();pb->Release();
const auto throwing=+[]()->Scintilla::ILexer5*{throw std::runtime_error("factory failure");};Lexilla::LexerModule ta(7011,throwing,"throwing");Original::LexerModule tb(7011,throwing,"throwing");bool ea=false,eb=false;try{static_cast<void>(ta.Create());}catch(...){ea=true;}try{static_cast<void>(tb.Create());}catch(...){eb=true;}if(!ea||!eb)return false;
std::printf("PASS shared lexer base controller: %zu real IDocument/conditional-instance/fold/SDK-throw/option/factory cases plus original defaults/keyword/metadata matrix\n",cases+2);return true;}
}
extern "C" bool notex_compare_lexer_base_controller_reference(){try{return BaseAndModule()&&ControllerExceptions();}catch(...){return false;}}
