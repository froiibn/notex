#include <algorithm>
#include <cstddef>
#include <cstdio>
#include <string>
#include <string_view>
#include "ScintillaTypes.h"
#include "notex_selection_text_ffi.h"
namespace NotexSelectionTextReference{
namespace Original{
#include "notex_reference_selection_text.inc"
}
namespace Owned{
#include "notex_selection_text_class.inc"
}
bool Same(const Original::SelectionText&a,const Owned::SelectionText&b){return a.AsView()==b.AsView()&&a.rectangular==b.rectangular&&a.lineCopy==b.lineCopy&&a.codePage==b.codePage&&a.characterSet==b.characterSet&&a.Length()==b.Length()&&a.LengthWithTerminator()==b.LengthWithTerminator()&&a.AsViewWithTerminator()==b.AsViewWithTerminator()&&a.Empty()==b.Empty()&&a.Data()[a.Length()]==b.Data()[b.Length()];}
bool Compare(){size_t cases=0;Original::SelectionText a,c;Owned::SelectionText b,d;if(!Same(a,b))return false;for(size_t length=0;length<=9;++length){size_t variants=1;for(size_t i=0;i<length;++i)variants*=3;for(size_t bits=0;bits<variants;++bits){std::string text;size_t remaining=bits;for(size_t i=0;i<length;++i){constexpr char alphabet[]={0,'a',static_cast<char>(0xef)};text+=alphabet[remaining%3];remaining/=3;}for(int mode=0;mode<8;++mode){const auto charset=static_cast<Scintilla::CharacterSet>(mode*43);a.Copy(text,mode%2?65001:-mode,charset,mode&1,mode&2);b.Copy(text,mode%2?65001:-mode,charset,mode&1,mode&2);if(!Same(a,b))return false;c.Copy(a);d.Copy(b);if(!Same(c,d))return false;c.Copy(c);d.Copy(d);if(!Same(c,d))return false;if(mode&4){a.Clear();b.Clear();if(!Same(a,b))return false;}++cases;}}}std::printf("PASS selection text: %zu constructor/copy/self-copy/clear/NUL/metadata/terminator cases\n",cases);return true;}
}
extern "C" bool notex_compare_selection_text_reference(){return NotexSelectionTextReference::Compare();}
