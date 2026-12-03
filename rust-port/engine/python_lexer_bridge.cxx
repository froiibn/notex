// Native document and factory ABI for the Rust Python lexer.
// Copyright 1998-2002 by Neil Hodgson. See ../../lexilla/License.txt.

} // namespace containing the original Python lexer declarations

#include <optional>

struct PythonCursor {
	Sci_Position position;
	Sci_Position segment;
	Sci_Position line;
	Sci_Position lineEnd;
	int previous;
	int current;
	int next;
	int style;
	unsigned flags;
};

namespace {

struct PythonLexCall {
	Accessor accessor;
	const WordList &keywords;
	const WordList &highlighted;
	const WordClassifier &identifiers;
	std::optional<StyleContext> context;

	PythonLexCall(IDocument *document, const WordList &keywords, const WordList &highlighted,
			const WordClassifier &identifiers) :
		accessor(document, nullptr), keywords(keywords), highlighted(highlighted), identifiers(identifiers) {}
};

PythonCursor Cursor(PythonLexCall &call) noexcept {
	const StyleContext &context = *call.context;
	return {static_cast<Sci_Position>(context.currentPos), static_cast<Sci_Position>(call.accessor.GetStartSegment()),
		context.currentLine, context.lineEnd, context.chPrev, context.ch, context.chNext, context.state,
		(context.atLineStart ? 1u : 0u) | (context.atLineEnd ? 2u : 0u) | (context.More() ? 4u : 0u)};
}

bool IsComment(Accessor &accessor, Sci_Position position, Sci_Position length) {
	return length > 0 && accessor[position] == '#';
}

}

extern "C" {
void notex_python_lex(PythonLexCall *call, Sci_Position start, Sci_Position end, int initial,
	void **state, unsigned int flags, int indentation, int attributes, int decorators);
void notex_python_fold(Accessor *accessor, Sci_Position start, Sci_Position end, bool quotes, bool compact);

void notex_python_begin(PythonLexCall *call, Sci_Position start, Sci_Position end, int initial, PythonCursor *cursor) {
	call->context.emplace(start, end - start, initial, call->accessor);
	*cursor = Cursor(*call);
}

void notex_python_move(PythonLexCall *call, PythonCursor *cursor, int steps, int style) {
	call->context->Forward(steps);
	if (style >= 0)
		call->context->SetState(style);
	*cursor = Cursor(*call);
}

void notex_python_change(PythonLexCall *call, PythonCursor *cursor, int style) {
	call->context->ChangeState(style);
	*cursor = Cursor(*call);
}

void notex_python_finish(PythonLexCall *call) {
	call->context->Complete();
}

Accessor *notex_python_accessor(PythonLexCall *call) {
	return &call->accessor;
}

bool notex_python_identifier_start(int character) {
	return IsXidStart(character);
}

bool notex_python_identifier_continue(int character) {
	return IsXidContinue(character);
}

void notex_python_token(PythonLexCall *call, char *token, Sci_Position size) {
	call->context->GetCurrent(token, size);
}

bool notex_python_keyword(PythonLexCall *call, const char *token, bool secondary) {
	return (secondary ? call->highlighted : call->keywords).InList(token);
}

int notex_python_substyle(PythonLexCall *call, const char *token) {
	return call->identifiers.ValueFor(token);
}

unsigned char notex_python_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position, '\0'));
}

Sci_Position notex_python_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

Sci_Position notex_python_line_start(Accessor *accessor, Sci_Position line) {
	return accessor->LineStart(line);
}

Sci_Position notex_python_length(Accessor *accessor) {
	return accessor->Length();
}

int notex_python_style_at(Accessor *accessor, Sci_Position position, bool buffered) {
	return buffered ? accessor->BufferStyleAt(position) : accessor->StyleIndexAt(position);
}

int notex_python_indent(Accessor *accessor, Sci_Position line, int *flags, bool comment) {
	return accessor->IndentAmount(line, flags, comment ? IsComment : nullptr);
}

void notex_python_indicator(Accessor *accessor, Sci_Position start, Sci_Position end, int value) {
	accessor->IndicatorFill(start, end, 1, value);
}

void notex_python_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {

bool ValidRange(Sci_PositionU start, Sci_Position length, Sci_Position size) noexcept {
	return start <= static_cast<Sci_PositionU>(size) && length >= 0 &&
		static_cast<Sci_PositionU>(length) <= static_cast<Sci_PositionU>(size) - start;
}

void SCI_METHOD LexerPython::Lex(Sci_PositionU start, Sci_Position length, int initial, IDocument *document) {
	if (!ValidRange(start, length, document->Length()))
		return;
	PythonLexCall call(document, keywords, keywords2, subStyles.Classifier(SCE_P_IDENTIFIER));
	const unsigned flags = (options.stringsU ? 1u : 0u) | (options.stringsB ? 2u : 0u) |
		(options.stringsF ? 4u : 0u) | (options.stringsT ? 8u : 0u) |
		(options.stringsOverNewline ? 16u : 0u) | (options.keywords2NoSubIdentifiers ? 32u : 0u) |
		(options.unicodeIdentifiers ? 64u : 0u) | (options.base2or8Literals ? 128u : 0u) |
		(options.pep701StringsF ? 256u : 0u);
	notex_python_lex(&call, static_cast<Sci_Position>(start), static_cast<Sci_Position>(start) + length,
		initial, &state, flags, options.whingeLevel, options.identifierAttributes, options.decoratorAttributes);
}

void SCI_METHOD LexerPython::Fold(Sci_PositionU start, Sci_Position length, int, IDocument *document) {
	if (!options.fold || !ValidRange(start, length, document->Length()))
		return;
	Accessor accessor(document, nullptr);
	notex_python_fold(&accessor, static_cast<Sci_Position>(start), static_cast<Sci_Position>(start) + length,
		options.foldQuotes, options.foldCompact);
}

}

extern const LexerModule lmPython(SCLEX_PYTHON, LexerPython::LexerFactoryPython, "python", pythonWordListDesc);
