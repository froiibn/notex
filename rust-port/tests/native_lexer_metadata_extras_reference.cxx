#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <string>
#include <vector>
#include "lexer_metadata_extras_ffi.h"
namespace {
constexpr int SCLEX_CPP=3,SCLEX_CPPNOCASE=35;
struct LexicalClass{int value;const char*name;const char*tags;const char*description;};
const LexicalClass lexicalClasses[]={
#define C(n) {n,"name"#n,"tag"#n,"description"#n}
C(0),C(1),C(2),C(3),C(4),C(5),C(6),C(7),C(8),C(9),C(10),C(11),C(12),C(13),C(14),C(15),C(16),C(17),C(18),C(19),C(20),C(21),C(22),C(23),C(24),C(25),C(26),C(27),C(28),C(29),C(30),C(31)
#undef C
};
constexpr int sizeLexicalClasses=32,inactiveFlag=64;
struct Trace{inline static std::vector<int>events;inline static int fail=-1;static void hit(int op){events.push_back(op);if(static_cast<int>(events.size())==fail)throw std::runtime_error("fault");}};
struct SubStyles{int first=-1,last=-1;int FirstAllocated(){Trace::hit(1);return first;}int LastAllocated(){Trace::hit(0);return last;}int BaseStyle(int n){Trace::hit(2);return n>=first&&n<=last&&first>=0?5:n;}};
struct Fields{SubStyles subStyles;std::string returnBuffer="before";bool caseSensitive=false;};
struct HTMLFields{std::vector<std::string>events;template<class M,class...A>void DefineProperty(const char*name,M,A...args){events.push_back(name);(events.push_back(std::string(args)),...);}void DefineWordListSets(const char*const*words){while(*words)events.push_back(*words++);}};
#include "notex_lexer_metadata_profiles.inc"
}
extern "C" int notex_compare_lexer_metadata_extras_reference(){size_t cases=0;
 for(int active:{0,1})for(int allocation:{0,1,2})for(int style=0;style<320;++style)for(int method=0;method<8;++method)for(int failure=-1;failure<5;++failure){
 OriginalMetadata a;PortMetadata b;a.caseSensitive=b.caseSensitive=active;
 if(allocation){a.subStyles.first=b.subStyles.first=128;a.subStyles.last=b.subStyles.last=allocation==1?128:138;}
 auto execute=[&](auto&owner){switch(method){case 0:return std::to_string(owner.StyleFromSubStyle(style));case 1:return std::to_string(owner.NamedStyles());case 2:return std::string(owner.NameOfStyle(style));case 3:return std::string(owner.TagsOfStyle(style));case 4:return std::string(owner.DescriptionOfStyle(style));case 5:return std::string(owner.GetName());case 6:return std::to_string(owner.GetIdentifier());default:return std::to_string(owner.MaskActive(style));}};
 Trace::events.clear();Trace::fail=failure;bool threwA=false;std::string resultA;try{resultA=execute(a);}catch(...){threwA=true;}const auto events=Trace::events;
 Trace::events.clear();bool threwB=false;std::string resultB;try{resultB=execute(b);}catch(...){threwB=true;}
 if(threwA!=threwB||resultA!=resultB||a.returnBuffer!=b.returnBuffer||events!=Trace::events){std::printf("metadata mismatch active%d allocation%d style%d method%d failure%d values %s/%s\n",active,allocation,style,method,failure,resultA.c_str(),resultB.c_str());return 1;}++cases;
 }
 for(int value=-1024;value<1024;++value)if(PortMetadata::MaskActive(value)!=OriginalMetadata::MaskActive(value))return 2;
 for(int value=-1;value<256;++value){OriginalAsm a;a.delimiter=value<0?std::string():std::string(1,static_cast<char>(value));if(a.Delimiter()!=notex_lexer_metadata_delimiter(a.delimiter.data(),a.delimiter.size()))return 3;}
 for(bool php:{false,true}){OriginalHTMLOptions a(php);PortHTMLOptions b(php);if(a.events!=b.events)return 4;}
 std::printf("lexer metadata exact original-method/state/failure traces passed: %zu +2048 masks +257 delimiter +2 fullHTML constructors\n",cases);return 0;
}
#ifdef NOTEX_LEXER_METADATA_STANDALONE
int main(){return notex_compare_lexer_metadata_extras_reference();}
#endif
