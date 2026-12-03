// Generic native document and StyleContext access for Rust lexer algorithms.
// The original Lexilla interfaces are retained. See ../../lexilla/License.txt.

#include <cassert>
#include <string>
#include <string_view>
#include <vector>
#include <map>

#include "ILexer.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "StyleContext.h"
#include "CharacterCategory.h"
#include "CharacterSet.h"
#include "SubStyles.h"

using namespace Lexilla;

struct NotexLexerCursor {
    Sci_PositionU current_pos;
    Sci_Position current_line;
    Sci_Position line_end;
    Sci_Position line_start_next;
    Sci_Position width;
    Sci_Position width_next;
    int ch_prev;
    int ch;
    int ch_next;
    int state;
    bool at_line_start;
    bool at_line_end;
    bool more;
};

static void CopyCursor(StyleContext *context, NotexLexerCursor *cursor) {
    *cursor = {context->currentPos, context->currentLine, context->lineEnd,
        context->lineStartNext, context->width, context->widthNext,
        context->chPrev, context->ch, context->chNext, context->state,
        context->atLineStart, context->atLineEnd, context->More()};
}

extern "C" {
bool notex_lexer_keyword_abridged(WordList *const *words, size_t slot, const char *text, size_t length, char marker) { return words[slot]->InListAbridged(std::string(text, length).c_str(), marker); }
Sci_Position notex_lexer_character_width(Accessor *source, Sci_Position pos) { Sci_Position width = 1; source->MultiByteAccess()->GetCharacterAndWidth(pos, &width); return width; }
bool notex_lexer_keyword_abbreviated(WordList *const *words, size_t slot, const char *text, size_t length, char marker) { return words[slot]->InListAbbreviated(std::string(text, length).c_str(), marker); }
int notex_lexer_classify(const WordClassifier *classifier, const char *text, size_t length) { return classifier->ValueFor(std::string_view(text, length)); }
void notex_lexer_invalidate(Accessor *source, Sci_Position start, Sci_Position end) { source->ChangeLexerState(start, end); }
int notex_lexer_category(int ch) { return static_cast<int>(CategoriseCharacter(ch)); }
bool notex_lexer_keyword_empty(WordList *const *words, size_t slot) { return !(*words[slot]); }
bool notex_lexer_xid_start(int ch) { return IsXidStart(ch); }
bool notex_lexer_xid_continue(int ch) { return IsXidContinue(ch); }
int notex_lexer_indent_callback(Accessor *source, Sci_Position line, int *flags, PFNIsCommentLeader callback) {
    return source->IndentAmount(line, flags, callback);
}
void notex_lexer_indicator(Accessor *source, Sci_Position start, Sci_Position end, int indicator, int value) {
    source->IndicatorFill(start, end, indicator, value);
}
unsigned char notex_lexer_byte(Accessor *source, Sci_Position pos, unsigned char fallback) {
    return static_cast<unsigned char>(source->SafeGetCharAt(pos, static_cast<char>(fallback)));
}
Sci_PositionU notex_lexer_length(Accessor *source) { return source->Length(); }
int notex_lexer_style(Accessor *source, Sci_Position pos) { return source->StyleAt(pos); }
int notex_lexer_buffer_style(Accessor *source, Sci_Position pos) { return source->BufferStyleAt(pos); }
Sci_Position notex_lexer_line(Accessor *source, Sci_Position pos) { return source->GetLine(pos); }
Sci_Position notex_lexer_line_start(Accessor *source, Sci_Position line) { return source->LineStart(line); }
Sci_Position notex_lexer_line_end(Accessor *source, Sci_Position line) { return source->LineEnd(line); }
int notex_lexer_level(Accessor *source, Sci_Position line) { return source->LevelAt(line); }
void notex_lexer_set_level(Accessor *source, Sci_Position line, int level) { source->SetLevel(line, level); }
int notex_lexer_line_state(Accessor *source, Sci_Position line) { return source->GetLineState(line); }
void notex_lexer_set_line_state(Accessor *source, Sci_Position line, int state) { source->SetLineState(line, state); }
int notex_lexer_property(Accessor *source, const char *key, size_t length, int fallback) {
    return source->GetPropertyInt(std::string_view(key, length), fallback);
}
int notex_lexer_indent(Accessor *source, Sci_Position line, int *flags) { return source->IndentAmount(line, flags, nullptr); }
void notex_lexer_start_at(Accessor *source, Sci_PositionU position) { source->StartAt(position); }
void notex_lexer_start_segment(Accessor *source, Sci_PositionU position) { source->StartSegment(position); }
Sci_PositionU notex_lexer_segment(Accessor *source) { return source->GetStartSegment(); }
void notex_lexer_colour_to(Accessor *source, Sci_Position position, int style) { source->ColourTo(static_cast<Sci_PositionU>(position), style); }
void notex_lexer_flush(Accessor *source) { source->Flush(); }
bool notex_lexer_lead(Accessor *source, unsigned char ch) { return source->IsLeadByte(static_cast<char>(ch)); }
void notex_lexer_range(Accessor *source, Sci_PositionU start, Sci_PositionU end, char *buffer, Sci_PositionU max, bool lower) {
    if (lower) source->GetRangeLowered(start, end, buffer, max);
    else source->GetRange(start, end, buffer, max);
}
bool notex_lexer_keyword(WordList *const *words, size_t slot, const char *text, size_t length) {
    return words[slot]->InList(std::string_view(text, length));
}
StyleContext *notex_lexer_context_new(Accessor *source, Sci_PositionU start, Sci_PositionU length, int init, NotexLexerCursor *cursor) {
    auto *context = new StyleContext(start, length, init, *source);
    CopyCursor(context, cursor);
    return context;
}
void notex_lexer_context_delete(StyleContext *context) { delete context; }
void notex_lexer_context_override(StyleContext *context, int ch, NotexLexerCursor *cursor) {
    context->ch = ch;
    CopyCursor(context, cursor);
}
void notex_lexer_context_forward(StyleContext *context, Sci_Position count, bool bytes, NotexLexerCursor *cursor) {
    if (bytes) context->ForwardBytes(count);
    else context->Forward(count);
    CopyCursor(context, cursor);
}
void notex_lexer_context_state(StyleContext *context, int style, int action, NotexLexerCursor *cursor) {
    if (action == 0) context->ChangeState(style);
    else if (action == 1) context->SetState(style);
    else context->ForwardSetState(style);
    CopyCursor(context, cursor);
}
void notex_lexer_context_complete(StyleContext *context, NotexLexerCursor *cursor) {
    context->Complete();
    CopyCursor(context, cursor);
}
int notex_lexer_context_relative(StyleContext *context, Sci_Position offset, bool characters) {
    return characters ? context->GetRelativeCharacter(offset) : context->GetRelative(offset);
}
bool notex_lexer_context_match(StyleContext *context, const char *text, size_t length, bool ignoreCase) {
    const std::string match(text, length);
    return ignoreCase ? context->MatchIgnoreCase(match.c_str()) : context->Match(match.c_str());
}
void notex_lexer_context_current(StyleContext *context, char *buffer, Sci_PositionU length, bool lower) {
    if (lower) context->GetCurrentLowered(buffer, length);
    else context->GetCurrent(buffer, length);
}
Sci_PositionU notex_lexer_context_length(StyleContext *context) { return context->LengthCurrent(); }
}
