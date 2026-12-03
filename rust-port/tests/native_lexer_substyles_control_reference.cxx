#include <algorithm>
#include <cassert>
#include <cstddef>
#include <cstdio>
#include <exception>
#include <map>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "Scintilla.h"
#include "SubStyles.h"
#undef SUBSTYLES_H
#define Lexilla NotexSubstyleControlOriginal
#include "../../lexilla/lexlib/CharacterSet.h"
#include "../../lexilla/lexlib/SubStyles.h"
#undef Lexilla
extern "C" int notex_compare_lexer_substyles_control_reference(){
 unsigned seed=0x1982abce;size_t cases=0;
 for(int available:{0,1,2,7,32,64,128})for(int distance:{0,64}){
 Lexilla::SubStyles port("\1\2\5\12",128,available,distance);NotexSubstyleControlOriginal::SubStyles original("\1\2\5\12",128,available,distance);
 for(int n=0;n<500;++n){seed=1664525*seed+1013904223;int base=static_cast<int>((seed>>16)%14)-2;int count=static_cast<int>((seed>>8)%9);if((seed&31)==0){port.Free();original.Free();}else if((seed&3)==0){if(port.Allocate(base,count)!=original.Allocate(base,count))return 1;}else{int style=static_cast<int>((seed>>12)%240)-2;const char*words=seed&1?"Alpha Beta":"Gamma delta";port.SetIdentifiers(style,words,seed&2);original.SetIdentifiers(style,words,seed&2);}
 if(port.FirstAllocated()!=original.FirstAllocated()||port.LastAllocated()!=original.LastAllocated())return 2;
 for(int style=-2;style<300;++style){if(port.Start(style)!=original.Start(style)||port.Length(style)!=original.Length(style)||port.BaseStyle(style)!=original.BaseStyle(style))return 3;++cases;}
 for(int b:{1,2,5,10}){const auto&a=port.Classifier(b);const auto&o=original.Classifier(b);for(const char*word:{"Alpha","alpha","Beta","Gamma","gamma","delta","missing"})if(a.ValueFor(word)!=o.ValueFor(word))return 4;}
 }
 }
 std::printf("SubStyles exact original-header mixed control sessions passed: %zu\n",cases);return 0;
}
#ifdef NOTEX_SUBSTYLE_CONTROL_STANDALONE
extern "C" bool notex_compare_lexer_shared_reference();
int main(){if(!notex_compare_lexer_shared_reference())return 5;return notex_compare_lexer_substyles_control_reference();}
#endif
