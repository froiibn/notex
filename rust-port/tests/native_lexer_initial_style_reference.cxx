#include <array>
#include <cstddef>
#include <cstdio>
#include <limits>
#include <tuple>
#include <vector>
#include "../../scintilla/include/Sci_Position.h"
#include "../../lexilla/include/SciLexer.h"
#include "notex_lexer_initial_style_ffi.h"

static_assert(SCE_AVE_DEFAULT == 0 && SCE_AVE_STRINGEOL == 8);
static_assert(SCE_GAP_DEFAULT == 0 && SCE_GAP_STRINGEOL == 11);
static_assert(SCE_CSOUND_DEFAULT == 0 && SCE_CSOUND_STRINGEOL == 15);
namespace NotexLexerInitialStyleReference {
using Event = std::tuple<int, size_t, ptrdiff_t, int>;
static std::vector<Event> events;
static int failure = -1;
struct Fault {};
static void Hit(int op, size_t start = 0, ptrdiff_t length = 0, int style = 0) {
    events.emplace_back(op, start, length, style);
    if (static_cast<int>(events.size()) == failure) throw Fault{};
}
struct Accessor { ptrdiff_t size; ptrdiff_t Length() { Hit(0); return size; } };
struct WordList {};
struct StyleContext {
    int style;
    StyleContext(size_t start, ptrdiff_t length, int state, Accessor &) : style(state) { Hit(1,start,length,state); }
    ~StyleContext() { events.emplace_back(5,0,0,style); }
    void Complete() { Hit(4,0,0,style); }
};
struct AveCursor { int style; };
using GapCursor = AveCursor;
using CsoundCursor = AveCursor;
static AveCursor Snapshot(const StyleContext &context) { Hit(2,0,0,context.style); return {context.style}; }
static bool Valid(size_t start,ptrdiff_t length,Accessor &accessor) {
    const auto size = static_cast<size_t>(accessor.Length());
    return start <= size && length >= 0 && static_cast<size_t>(length) <= size-start;
}
static void notex_ave_lex(StyleContext *context,Accessor *,AveCursor *cursor,WordList *const *) { Hit(3,0,cursor->style,context->style); }
static void notex_gap_lex(StyleContext *context,GapCursor *cursor,WordList *const *) { Hit(3,0,cursor->style,context->style); }
static void notex_csound_lex(StyleContext *context,CsoundCursor *cursor,WordList *const *) { Hit(3,0,cursor->style,context->style); }
#include "notex_lexer_initial_style_profiles.inc"
static bool Run() {
    size_t cases = 0;
    for (int style : {std::numeric_limits<int>::min(),-1,0,1,7,8,9,10,11,12,14,15,16,127,std::numeric_limits<int>::max()}) {
        if (VendorAve(style) != notex_lexer_initial_style(0,style) || VendorGap(style) != notex_lexer_initial_style(1,style) || VendorCsound(style) != notex_lexer_initial_style(2,style)) return false;
        for (size_t start : {size_t(0),size_t(1),size_t(4),size_t(5),std::numeric_limits<size_t>::max()})
        for (ptrdiff_t length : {ptrdiff_t(-1),ptrdiff_t(0),ptrdiff_t(1),ptrdiff_t(4),std::numeric_limits<ptrdiff_t>::max()})
        for (failure = -1; failure <= 6; ++failure)
        for (unsigned language : {0u,1u,2u}) {
            Accessor accessor{4}; WordList *words[] = {nullptr};
            events.clear(); bool a = false,b = false;
            try { if (language == 2) OriginalCsound(start,length,style,words,accessor); else if (language == 1) OriginalGap(start,length,style,words,accessor); else OriginalAve(start,length,style,words,accessor); } catch (Fault) { a = true; }
            const auto expected = events; events.clear();
            try { if (language == 2) PortCsound(start,length,style,words,accessor); else if (language == 1) PortGap(start,length,style,words,accessor); else PortAve(start,length,style,words,accessor); } catch (Fault) { b = true; }
            if (a != b || expected != events) return false;
            ++cases;
        }
    }
    std::printf("Ave+Gap+Csound original full entry/vendor guard/SDK order/failure traces: %zu\n", cases);
    return true;
}
}
extern "C" bool notex_compare_lexer_initial_style_reference() { return NotexLexerInitialStyleReference::Run(); }
#ifdef NOTEX_LEXER_INITIAL_STYLE_STANDALONE
int main() { return notex_compare_lexer_initial_style_reference() ? 0 : 1; }
#endif
