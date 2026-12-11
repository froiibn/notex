#include <cstddef>
#include <cstdio>
#include <initializer_list>
#include <limits>
#include "scintilla/include/Sci_Position.h"
#include "lexilla/include/SciLexer.h"
#include "notex_lexer_initial_style_ffi.h"

static_assert(SCE_AVE_DEFAULT == 0 && SCE_AVE_STRINGEOL == 8);
static_assert(SCE_GAP_DEFAULT == 0 && SCE_GAP_STRINGEOL == 11);
static_assert(SCE_CSOUND_DEFAULT == 0 && SCE_CSOUND_STRINGEOL == 15);
namespace NotexLexerInitialStyleReference {
// The adapters' entry points moved into the Rust lexer runtime; the original
// vendor guards still decide every initial style the Rust entry points use.
#include "notex_lexer_initial_style_profiles.inc"
static bool Run() {
    size_t cases = 0;
    for (int style : {std::numeric_limits<int>::min(),-1,0,1,7,8,9,10,11,12,14,15,16,127,std::numeric_limits<int>::max()}) {
        if (VendorAve(style) != notex_lexer_initial_style(0,style) || VendorGap(style) != notex_lexer_initial_style(1,style) || VendorCsound(style) != notex_lexer_initial_style(2,style)) return false;
        ++cases;
    }
    std::printf("Ave+Gap+Csound original vendor guard: %zu\n", cases);
    return true;
}
}
extern "C" bool notex_compare_lexer_initial_style_reference() { return NotexLexerInitialStyleReference::Run(); }
#ifdef NOTEX_LEXER_INITIAL_STYLE_STANDALONE
int main() { return notex_compare_lexer_initial_style_reference() ? 0 : 1; }
#endif
