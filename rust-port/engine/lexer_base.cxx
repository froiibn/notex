// C++ class/vtable ownership only. Shared metadata, keyword descriptions and
// incremental-fold policy are implemented by Rust. See lexilla/License.txt.
#include <cstddef>
#include <cassert>
#include <cstdlib>
#include <memory>
#include <map>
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

extern "C" {
const char *notex_lexer_style_text(const Lexilla::LexicalClass *, size_t, int, unsigned int) noexcept;
int notex_lexer_word_count(const char *const *) noexcept;
const char *notex_lexer_word_description(const char *const *, int) noexcept;
char *notex_lexer_join_words(const char *const *);
void notex_lexer_drop_words(char *) noexcept;
bool notex_lexer_word_index(int, int) noexcept;
struct NotexFoldRange { size_t start; ptrdiff_t length; int style; };
void notex_lexer_fold_range(size_t, ptrdiff_t, int, ptrdiff_t, size_t, int, NotexFoldRange *) noexcept;
}

namespace Lexilla {
LexerModule::LexerModule(int id, LexerFunction lexer, const char *name, LexerFunction folder,
    const char *const descriptions[], const LexicalClass *classes, size_t count) noexcept :
    language(id), fnLexer(lexer), fnFolder(folder), fnFactory(nullptr),
    wordListDescriptions(descriptions), lexClasses(classes), nClasses(count), languageName(name) {}
LexerModule::LexerModule(int id, LexerFactoryFunction factory, const char *name,
    const char *const descriptions[]) noexcept : language(id), fnLexer(nullptr), fnFolder(nullptr),
    fnFactory(factory), wordListDescriptions(descriptions), lexClasses(nullptr), nClasses(0), languageName(name) {}
int LexerModule::GetLanguage() const noexcept { return language; }
int LexerModule::GetNumWordLists() const noexcept { return notex_lexer_word_count(wordListDescriptions); }
const char *LexerModule::GetWordListDescription(int index) const noexcept {
    return notex_lexer_word_description(wordListDescriptions, index);
}
const LexicalClass *LexerModule::LexClasses() const noexcept { return lexClasses; }
size_t LexerModule::NamedStyles() const noexcept { return nClasses; }
Scintilla::ILexer5 *LexerModule::Create() const { return fnFactory ? fnFactory() : new LexerSimple(this); }
void LexerModule::Lex(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) const {
    if (fnLexer) fnLexer(start, length, style, words, accessor);
}
void LexerModule::Fold(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) const {
    if (!fnFolder) return;
    const Sci_Position line = accessor.GetLine(start);
    const Sci_PositionU previous = line > 0 ? accessor.LineStart(line - 1) : start;
    const int previousStyle = line > 0 && previous > 0 ? accessor.StyleIndexAt(previous - 1) : 0;
    NotexFoldRange range{};
    notex_lexer_fold_range(start, length, style, line, previous, previousStyle, &range);
    fnFolder(range.start, range.length, range.style, words, accessor);
}

LexerBase::LexerBase(const LexicalClass *classes, size_t count) : lexClasses(classes), nClasses(count) {
    for (int index = 0; index < numWordLists; ++index) keyWordLists[index] = new WordList;
}
LexerBase::~LexerBase() { for (int index = 0; index < numWordLists; ++index) delete keyWordLists[index]; }
Sci_Position SCI_METHOD LexerBase::PropertySet(const char *key, const char *value) { return props.Set(key, value) ? 0 : -1; }
const char *SCI_METHOD LexerBase::PropertyGet(const char *key) { return props.Get(key); }
Sci_Position SCI_METHOD LexerBase::WordListSet(int index, const char *value) {
    return notex_lexer_word_index(index, numWordLists) && keyWordLists[index]->Set(value) ? 0 : -1;
}
const char *SCI_METHOD LexerBase::PropertyNames() { return ""; }
int SCI_METHOD LexerBase::PropertyType(const char *) { return SC_TYPE_BOOLEAN; }
const char *SCI_METHOD LexerBase::DescribeProperty(const char *) { return ""; }
const char *SCI_METHOD LexerBase::DescribeWordListSets() { return ""; }
const char *SCI_METHOD LexerBase::GetName() { return ""; }
int SCI_METHOD LexerBase::GetIdentifier() { return SCLEX_AUTOMATIC; }

DefaultLexer::DefaultLexer(const char *name, int id, const LexicalClass *classes, size_t count) :
    languageName(name), language(id), lexClasses(classes), nClasses(count) {}
DefaultLexer::~DefaultLexer() = default;
const char *SCI_METHOD DefaultLexer::PropertyNames() { return osi ? osi->PropertyNames() : ""; }
int SCI_METHOD DefaultLexer::PropertyType(const char *name) { return osi ? osi->PropertyType(name) : SC_TYPE_BOOLEAN; }
const char *SCI_METHOD DefaultLexer::DescribeProperty(const char *name) { return osi ? osi->DescribeProperty(name) : ""; }
const char *SCI_METHOD DefaultLexer::DescribeWordListSets() { return osi ? osi->DescribeWordListSets() : ""; }
const char *SCI_METHOD DefaultLexer::PropertyGet(const char *key) { return osi ? osi->PropertyGet(key) : nullptr; }
Sci_Position SCI_METHOD DefaultLexer::PropertySet(const char *, const char *) { return -1; }
Sci_Position SCI_METHOD DefaultLexer::WordListSet(int, const char *) { return -1; }
void SCI_METHOD DefaultLexer::Fold(Sci_PositionU, Sci_Position, int, Scintilla::IDocument *) {}
const char *SCI_METHOD DefaultLexer::GetName() { return languageName; }
int SCI_METHOD DefaultLexer::GetIdentifier() { return language; }

// Shared ILexer defaults retain the exact native vtable and calling convention.
#define NOTEX_LEXER_DEFAULTS(Class) \
void SCI_METHOD Class::Release() { delete this; } \
int SCI_METHOD Class::Version() const { return Scintilla::lvRelease5; } \
void *SCI_METHOD Class::PrivateCall(int, void *) { return nullptr; } \
int SCI_METHOD Class::LineEndTypesSupported() { return SC_LINE_END_TYPE_DEFAULT; } \
int SCI_METHOD Class::AllocateSubStyles(int, int) { return -1; } \
int SCI_METHOD Class::SubStylesStart(int) { return -1; } \
int SCI_METHOD Class::SubStylesLength(int) { return 0; } \
int SCI_METHOD Class::StyleFromSubStyle(int style) { return style; } \
int SCI_METHOD Class::PrimaryStyleFromStyle(int style) { return style; } \
void SCI_METHOD Class::FreeSubStyles() {} \
void SCI_METHOD Class::SetIdentifiers(int, const char *) {} \
int SCI_METHOD Class::DistanceToSecondaryStyles() { return 0; } \
const char *SCI_METHOD Class::GetSubStyleBases() { return ""; } \
int SCI_METHOD Class::NamedStyles() { return static_cast<int>(nClasses); } \
const char *SCI_METHOD Class::NameOfStyle(int style) { return notex_lexer_style_text(lexClasses, nClasses, style, 0); } \
const char *SCI_METHOD Class::TagsOfStyle(int style) { return notex_lexer_style_text(lexClasses, nClasses, style, 1); } \
const char *SCI_METHOD Class::DescriptionOfStyle(int style) { return notex_lexer_style_text(lexClasses, nClasses, style, 2); }
NOTEX_LEXER_DEFAULTS(LexerBase)
NOTEX_LEXER_DEFAULTS(DefaultLexer)
#undef NOTEX_LEXER_DEFAULTS

LexerSimple::LexerSimple(const LexerModule *module) :
    LexerBase(module->LexClasses(), module->NamedStyles()), lexerModule(module) {
    // The native module provides borrowed descriptions; Rust assembles the list.
    // Access descriptions through the module API; no class-layout assumptions.
    const int count = module->GetNumWordLists();
    std::vector<const char *> descriptions;
    for (int index = 0; index < count; ++index) descriptions.push_back(module->GetWordListDescription(index));
    descriptions.push_back(nullptr);
    std::unique_ptr<char, decltype(&notex_lexer_drop_words)> words(
        notex_lexer_join_words(descriptions.data()), notex_lexer_drop_words);
    wordLists.assign(words.get());
}
const char *SCI_METHOD LexerSimple::DescribeWordListSets() { return wordLists.c_str(); }
void SCI_METHOD LexerSimple::Lex(Sci_PositionU start, Sci_Position length, int style, Scintilla::IDocument *document) {
    Accessor accessor(document, &props);
    lexerModule->Lex(start, length, style, keyWordLists, accessor);
    accessor.Flush();
}
void SCI_METHOD LexerSimple::Fold(Sci_PositionU start, Sci_Position length, int style, Scintilla::IDocument *document) {
    if (props.GetInt("fold")) {
        Accessor accessor(document, &props);
        lexerModule->Fold(start, length, style, keyWordLists, accessor);
        accessor.Flush();
    }
}
const char *SCI_METHOD LexerSimple::GetName() { return lexerModule->languageName; }
int SCI_METHOD LexerSimple::GetIdentifier() { return lexerModule->GetLanguage(); }
}
