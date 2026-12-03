// Rust lexer callbacks. This file follows the original LexRust ABI declarations
// in a generated translation unit. See ../../lexilla/License.txt.

} // namespace containing the original LexerRust declarations

struct RustFoldOptions {
	unsigned flags;
	const char *explicitStart;
	const char *explicitEnd;
};

extern "C" {
void notex_rust_lex(Accessor *accessor, Sci_Position start, Sci_Position end, int initial, const WordList *words);
void notex_rust_fold(LexAccessor *accessor, Sci_Position start, Sci_Position end, int initial, const RustFoldOptions *options);

unsigned char notex_rust_byte(LexAccessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position, '\0'));
}

void notex_rust_colour(LexAccessor *accessor, Sci_Position end, int style) {
	const auto capped = end < accessor->Length() ? end : accessor->Length();
	if (capped > static_cast<Sci_Position>(accessor->GetStartSegment()))
		accessor->ColourTo(static_cast<Sci_PositionU>(capped - 1), style);
}

int notex_rust_keyword(const WordList *words, const char *text) {
	for (int i = 0; i < NUM_RUST_KEYWORD_LISTS; ++i) {
		if (words[i].InList(text))
			return SCE_RUST_WORD + i;
	}
	return SCE_RUST_IDENTIFIER;
}

Sci_Position notex_rust_line(LexAccessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

Sci_Position notex_rust_line_start(LexAccessor *accessor, Sci_Position line) {
	return accessor->LineStart(line);
}

Sci_Position notex_rust_line_end(LexAccessor *accessor, Sci_Position line) {
	return accessor->LineEnd(line);
}

Sci_Position notex_rust_length(LexAccessor *accessor) {
	return accessor->Length();
}

int notex_rust_line_state(LexAccessor *accessor, Sci_Position line) {
	return accessor->GetLineState(line);
}

void notex_rust_set_line_state(LexAccessor *accessor, Sci_Position line, int state) {
	accessor->SetLineState(line, state);
}

int notex_rust_style_at(LexAccessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

int notex_rust_level(LexAccessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_rust_set_level(LexAccessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}

bool notex_rust_fold_marker(LexAccessor *accessor, Sci_Position position, const char *marker) {
	return accessor->Match(position, marker);
}
}

namespace {
bool ValidRustRange(const LexAccessor &accessor, Sci_PositionU start, Sci_Position length) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void SCI_METHOD LexerRust::Lex(Sci_PositionU start, Sci_Position length, int initial, IDocument *document) {
	PropSetSimple properties;
	Accessor accessor(document, &properties);
	if (!ValidRustRange(accessor, start, length))
		return;
	accessor.StartAt(start);
	accessor.StartSegment(start);
	notex_rust_lex(&accessor, static_cast<Sci_Position>(start), static_cast<Sci_Position>(start) + length, initial, keywords);
	accessor.Flush();
}

void SCI_METHOD LexerRust::Fold(Sci_PositionU start, Sci_Position length, int initial, IDocument *document) {
	if (!options.fold)
		return;
	LexAccessor accessor(document);
	if (!ValidRustRange(accessor, start, length))
		return;
	const unsigned flags = (options.foldSyntaxBased ? 1u : 0u) |
		(options.foldComment && options.foldCommentMultiline ? 2u : 0u) |
		(options.foldComment && options.foldCommentExplicit ? 4u : 0u) |
		(options.foldExplicitAnywhere ? 8u : 0u) |
		(options.foldCompact ? 16u : 0u) |
		(options.foldAtElse ? 32u : 0u);
	const bool explicitMarkers = !options.foldExplicitStart.empty() && !options.foldExplicitEnd.empty();
	const RustFoldOptions foldOptions {flags,
		explicitMarkers ? options.foldExplicitStart.c_str() : nullptr,
		explicitMarkers ? options.foldExplicitEnd.c_str() : nullptr};
	notex_rust_fold(&accessor, static_cast<Sci_Position>(start), static_cast<Sci_Position>(start) + length, initial, &foldOptions);
}
}

extern const LexerModule lmRust(SCLEX_RUST, LexerRust::LexerFactoryRust, "rust", rustWordLists);
