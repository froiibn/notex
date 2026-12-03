// Native class/storage and IDocument calls only; policies run in lexer_access.rs.
// Original interfaces/copyright: lexilla/lexlib and lexilla/License.txt.
#include <algorithm>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <exception>
#include <string>
#include <string_view>
#include "ILexer.h"
#include "Scintilla.h"
#include "PropSetSimple.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "StyleContext.h"

namespace {
struct Reader {
    Lexilla::LexAccessor *accessor;
    Lexilla::PFNIsCommentLeader comment = nullptr;
    std::exception_ptr error;
    void Check() const { if (error) std::rethrow_exception(error); }
};
extern "C" bool Query(void *opaque, unsigned int operation, ptrdiff_t position, ptrdiff_t extra,
    ptrdiff_t *value, ptrdiff_t *width) noexcept {
    auto &reader = *static_cast<Reader *>(opaque);
    if (reader.error) return false;
    try {
        auto &accessor = *reader.accessor;
        switch (operation) {
        case 0: *value = static_cast<unsigned char>(accessor.SafeGetCharAt(position, static_cast<char>(extra))); break;
        case 2: *value = accessor.LineStart(position); break;
        case 3: *value = accessor.LineEnd(position); break;
        case 4: *value = accessor.MultiByteAccess()->GetCharacterAndWidth(position, width); break;
        case 5: *value = accessor.MultiByteAccess()->GetRelativePosition(position, extra); break;
        case 6: *value = accessor[position]; break;
        case 7: *value = reader.comment && reader.comment(static_cast<Lexilla::Accessor &>(accessor), position, extra); break;
        default: return false;
        }
        return true;
    } catch (...) { reader.error = std::current_exception(); return false; }
}
struct Cursor {
    size_t position; ptrdiff_t line, lineEnd, nextLine;
    bool atStart, atEnd; int state, previous, ch;
    ptrdiff_t width; int next; ptrdiff_t nextWidth;
};
struct Relative { size_t position, last; ptrdiff_t offset; };
// Only the primitive public suffix is shared. No Rust view of C++ references,
// native document objects or std::string internals is ever constructed.
#define CHECK_CURSOR(native, field) \
    static_assert(offsetof(Lexilla::StyleContext, native) - offsetof(Lexilla::StyleContext, currentPos) == offsetof(Cursor, field))
CHECK_CURSOR(currentPos, position); CHECK_CURSOR(currentLine, line);
CHECK_CURSOR(lineEnd, lineEnd); CHECK_CURSOR(lineStartNext, nextLine);
CHECK_CURSOR(atLineStart, atStart); CHECK_CURSOR(atLineEnd, atEnd);
CHECK_CURSOR(state, state); CHECK_CURSOR(chPrev, previous); CHECK_CURSOR(ch, ch);
CHECK_CURSOR(width, width); CHECK_CURSOR(chNext, next); CHECK_CURSOR(widthNext, nextWidth);
static_assert(sizeof(Lexilla::StyleContext) - offsetof(Lexilla::StyleContext, currentPos) == sizeof(Cursor));
static_assert(sizeof(Cursor) == 72 && sizeof(Relative) == 24);
#undef CHECK_CURSOR
}
extern "C" {
using NotexQuery = bool (*)(void *, unsigned int, ptrdiff_t, ptrdiff_t, ptrdiff_t *, ptrdiff_t *) noexcept;
void notex_accessor_window(ptrdiff_t, ptrdiff_t, ptrdiff_t *, ptrdiff_t *) noexcept;
int notex_accessor_encoding(int) noexcept;
bool notex_accessor_match(void *, NotexQuery, ptrdiff_t, const unsigned char *, size_t, bool) noexcept;
size_t notex_accessor_range_length(size_t, size_t, size_t) noexcept;
size_t notex_accessor_range(size_t, size_t, size_t, unsigned char *, size_t, const unsigned char *, ptrdiff_t, ptrdiff_t) noexcept;
void notex_accessor_lower(unsigned char *, size_t) noexcept;
size_t notex_accessor_colour_length(size_t, size_t) noexcept;
bool notex_accessor_colour(unsigned char *, ptrdiff_t *, size_t *, size_t, int) noexcept;
int notex_accessor_fold_flags(int, int, bool, bool) noexcept;
int notex_accessor_indent(void *, NotexQuery, ptrdiff_t, ptrdiff_t, int *, bool) noexcept;
size_t notex_context_end(size_t, size_t, size_t) noexcept;
int notex_context_mask(int, int) noexcept;
size_t notex_context_colour_position(size_t, size_t) noexcept;
void notex_context_next(void *, void *, NotexQuery, bool, ptrdiff_t) noexcept;
void notex_context_forward(void *, void *, NotexQuery, bool, ptrdiff_t, size_t, ptrdiff_t, bool) noexcept;
int notex_context_relative(const void *, Relative *, void *, NotexQuery, bool, ptrdiff_t) noexcept;
bool notex_context_match(const void *, void *, NotexQuery, const char *, unsigned int) noexcept;
}
namespace Lexilla {
LexAccessor::LexAccessor(Scintilla::IDocument *document) :
    pAccess(document), startPos(extremePosition), endPos(0), codePage(document->CodePage()),
    encodingType(static_cast<EncodingType>(notex_accessor_encoding(codePage))), lenDoc(document->Length()),
    validLen(0), startSeg(0), startPosStyling(0), documentVersion(document->Version()) {
    buf[0] = 0; styleBuf[0] = 0;
}
void LexAccessor::Fill(Sci_Position position) {
    notex_accessor_window(position, lenDoc, &startPos, &endPos);
    pAccess->GetCharRange(buf, startPos, endPos - startPos);
    buf[endPos - startPos] = 0;
}
bool LexAccessor::Match(Sci_Position position, const char *text) {
    return Match(position, std::string_view(text));
}
bool LexAccessor::Match(Sci_Position position, std::string_view text) {
    Reader reader{this};
    const bool result = notex_accessor_match(&reader, Query, position,
        reinterpret_cast<const unsigned char *>(text.data()), text.size(), false);
    reader.Check(); return result;
}
bool LexAccessor::MatchIgnoreCase(Sci_Position position, const char *text) {
    Reader reader{this};
    const bool result = notex_accessor_match(&reader, Query, position,
        reinterpret_cast<const unsigned char *>(text), std::strlen(text), true);
    reader.Check(); return result;
}
void LexAccessor::GetRange(size_t start, size_t end, char *text, size_t capacity) const {
    const size_t count = notex_accessor_range(start, end, lenDoc, reinterpret_cast<unsigned char *>(text), capacity,
        reinterpret_cast<const unsigned char *>(buf), startPos, endPos);
    if (count != SIZE_MAX) pAccess->GetCharRange(text, start, count);
}
void LexAccessor::GetRangeLowered(size_t start, size_t end, char *text, size_t capacity) const {
    GetRange(start, end, text, capacity);
    notex_accessor_lower(reinterpret_cast<unsigned char *>(text), capacity);
}
std::string LexAccessor::GetRange(size_t start, size_t end) const {
    std::string text(notex_accessor_range_length(start, end, lenDoc), '\0');
    GetRange(start, end, text.data(), text.size() + 1); return text;
}
std::string LexAccessor::GetRangeLowered(size_t start, size_t end) const {
    std::string text(notex_accessor_range_length(start, end, lenDoc), '\0');
    GetRangeLowered(start, end, text.data(), text.size() + 1); return text;
}
void LexAccessor::ColourTo(size_t position, int style) {
    const size_t count = notex_accessor_colour_length(startSeg, position);
    if (!count) return;
    if (static_cast<size_t>(validLen) + count >= bufferSize) Flush();
    if (notex_accessor_colour(reinterpret_cast<unsigned char *>(styleBuf), &validLen, &startSeg, count, style)) {
        pAccess->SetStyleFor(count, static_cast<unsigned char>(style));
    }
}
void LexAccessor::SetLevelIfDifferent(Sci_Position line, int level) {
    if (level != pAccess->GetLevel(line)) pAccess->SetLevel(line, level);
}
int FoldLevelFlags(int line, int next, bool white, bool permitted) noexcept {
    return notex_accessor_fold_flags(line, next, white, permitted);
}
Accessor::Accessor(Scintilla::IDocument *document, PropSetSimple *properties) : LexAccessor(document), pprops(properties) {}
int Accessor::GetPropertyInt(std::string_view key, int fallback) const { return pprops->GetInt(key, fallback); }
int Accessor::IndentAmount(Sci_Position line, int *flags, PFNIsCommentLeader comment) {
    Reader reader{this, comment};
    const int result = notex_accessor_indent(&reader, Query, line, Length(), flags, comment != nullptr);
    reader.Check(); return result;
}

StyleContext::StyleContext(size_t start, size_t length, int initial, LexAccessor &accessor, char mask) :
    styler(accessor), multiByteAccess(accessor.Encoding() == EncodingType::eightBit ? nullptr : accessor.MultiByteAccess()),
    lengthDocument(accessor.Length()), endPos(notex_context_end(start, length, lengthDocument)),
    lineDocEnd(accessor.GetLine(lengthDocument)), currentPosLastRelative(SIZE_MAX), currentPos(start),
    currentLine(accessor.GetLine(start)), lineEnd(accessor.LineEnd(currentLine)),
    lineStartNext(accessor.LineStart(currentLine + 1)), atLineStart(static_cast<size_t>(accessor.LineStart(currentLine)) == start),
    state(notex_context_mask(initial, mask)) {
    styler.StartAt(start); styler.StartSegment(start);
    chPrev = GetRelativeCharacter(-1);
    GetNextChar(); ch = chNext; width = widthNext; GetNextChar();
}
void StyleContext::GetNextChar() {
    Reader reader{&styler};
    notex_context_next(&currentPos, &reader, Query, multiByteAccess != nullptr, lineDocEnd);
    reader.Check();
}
void StyleContext::Forward() { Forward(1); }
void StyleContext::Forward(Sci_Position count) {
    Reader reader{&styler};
    notex_context_forward(&currentPos, &reader, Query, multiByteAccess != nullptr, lineDocEnd, endPos, count, false);
    reader.Check();
}
void StyleContext::ForwardBytes(Sci_Position count) {
    Reader reader{&styler};
    notex_context_forward(&currentPos, &reader, Query, multiByteAccess != nullptr, lineDocEnd, endPos, count, true);
    reader.Check();
}
int StyleContext::GetRelativeCharacter(Sci_Position offset) {
    Relative cache{posRelative, currentPosLastRelative, offsetRelative};
    Reader reader{&styler};
    const int result = notex_context_relative(&currentPos, &cache, &reader, Query, multiByteAccess != nullptr, offset);
    posRelative = cache.position; currentPosLastRelative = cache.last; offsetRelative = cache.offset;
    reader.Check(); return result;
}
bool StyleContext::Match(const char *text) {
    Reader reader{&styler}; const bool result = notex_context_match(&currentPos, &reader, Query, text, 0);
    reader.Check(); return result;
}
bool StyleContext::MatchIgnoreCase(const char *text) {
    Reader reader{&styler}; const bool result = notex_context_match(&currentPos, &reader, Query, text, 1);
    reader.Check(); return result;
}
bool StyleContext::MatchIgnoreCase2(const char *text) {
    Reader reader{&styler}; const bool result = notex_context_match(&currentPos, &reader, Query, text, 2);
    reader.Check(); return result;
}
void StyleContext::Complete() {
    styler.ColourTo(notex_context_colour_position(currentPos, lengthDocument), state); styler.Flush();
}
void StyleContext::SetState(int value) {
    styler.ColourTo(notex_context_colour_position(currentPos, lengthDocument), state); state = value;
}
void StyleContext::ForwardSetState(int value) { Forward(); SetState(value); }
void StyleContext::GetCurrent(char *text, size_t capacity) const { styler.GetRange(styler.GetStartSegment(), currentPos, text, capacity); }
void StyleContext::GetCurrentLowered(char *text, size_t capacity) const { styler.GetRangeLowered(styler.GetStartSegment(), currentPos, text, capacity); }
void StyleContext::GetCurrentString(std::string &text, Transform transform) const {
    // Preserve the caller-visible size, including an EOF sentinel if present.
    const size_t start = styler.GetStartSegment();
    text.resize(currentPos - start);
    if (transform == Transform::lower) styler.GetRangeLowered(start, currentPos, text.data(), text.size() + 1);
    else styler.GetRange(start, currentPos, text.data(), text.size() + 1);
}
}
