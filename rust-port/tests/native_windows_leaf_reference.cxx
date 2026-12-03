#include <cstddef>
#include <array>
#include <cstdint>
#include <cstdio>
#include <climits>
#include <initializer_list>
#include "../../scintilla/src/DBCS.h"
namespace NotexWindowsLeafFixture{
using Scintilla::Internal::IsDBCSCodePage;constexpr int CpUtf8=65001;
namespace Original{struct ScintillaWin{bool ValidCodePage(int)const;};
#include "notex_reference_windows_leaf.inc"
}
namespace Port{struct ScintillaWin{bool ValidCodePage(int)const;};
#include "notex_windows_leaf_adapter.inc"
}
extern "C" bool notex_compare_windows_leaf_reference(){Original::ScintillaWin a;Port::ScintillaWin b;size_t cases=0;for(int page=-5000;page<=100000;++page){if(a.ValidCodePage(page)!=b.ValidCodePage(page))return false;++cases;}for(int page:{INT_MIN,INT_MAX,-1,0}){if(a.ValidCodePage(page)!=b.ValidCodePage(page))return false;++cases;}std::printf("Windows code-page predicate original differential passed: %zu cases\n",cases);return true;}
}


