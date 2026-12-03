// LaTeX ABI only; modes, folding saves and tokenization are implemented in Rust.
#include <cassert>
#include <string>
#include <string_view>
#include "ILexer.h"
#include "Scintilla.h"
#include "SciLexer.h"
#include "PropSetSimple.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "LexerModule.h"
#include "DefaultLexer.h"
#include "LexerBase.h"
using namespace Scintilla;
using namespace Lexilla;
extern "C" {
void *notex_latex_create();
void notex_latex_destroy(void *);
void notex_latex_run(void *, void *, size_t, size_t, int, bool);
}
namespace {
class LexerLaTeX : public LexerBase {
    void *rustState = notex_latex_create();
public:
    ~LexerLaTeX() override { notex_latex_destroy(rustState); }
    static ILexer5 *Factory() { return new LexerLaTeX(); }
    const char *SCI_METHOD GetName() override { return "latex"; }
    int SCI_METHOD GetIdentifier() override { return SCLEX_LATEX; }
    void Run(Sci_PositionU start, Sci_Position length, int init, IDocument *document, bool fold) {
        Accessor source(document, &props);
        const auto size = static_cast<Sci_PositionU>(source.Length());
        if (length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start)
            notex_latex_run(rustState, &source, start, static_cast<size_t>(length), init, fold);
    }
    void SCI_METHOD Lex(Sci_PositionU start, Sci_Position length, int init, IDocument *document) override { Run(start, length, init, document, false); }
    void SCI_METHOD Fold(Sci_PositionU start, Sci_Position length, int init, IDocument *document) override { Run(start, length, init, document, true); }
};
const char *const words[] = {nullptr};
}
extern const LexerModule lmLatex(SCLEX_LATEX, LexerLaTeX::Factory, "latex", words);
