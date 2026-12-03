#include <algorithm>

// Lexilla registration and document access for the Rust HTML family lexer.
// Based on lexilla/lexers/LexHTML.cxx. See ../../lexilla/License.txt.

struct HtmlLexConfig {
	unsigned flags;
	int asp;
	int php;
	const WordList *words[6];
	const WordClassifier *classifiers[7];
};

extern "C" {
void notex_html_lex(Accessor *, void **, Sci_Position, Sci_Position, int, const HtmlLexConfig *);
void notex_html_release(void *);

int notex_html_byte(Accessor *styler, Sci_Position position, int fallback) {
	return static_cast<unsigned char>(styler->SafeGetCharAt(position, static_cast<char>(fallback)));
}

int notex_html_char_at(Accessor *styler, Sci_Position position) {
	return notex_html_byte(styler, position, ' ');
}

int notex_html_match(Accessor *styler, Sci_Position position, const char *text) {
	return styler->Match(position, text);
}

void notex_html_colour(Accessor *styler, Sci_Position end, int style) {
	styler->ColourTo(end, style);
}

int notex_html_keyword(const WordList *words, const char *text, size_t length) {
	return words->InList(std::string_view(text, length));
}

int notex_html_has_keywords(const WordList *words) {
	return static_cast<bool>(*words);
}

int notex_html_substyle(const WordClassifier *classifier, const char *text, size_t length) {
	return classifier->ValueFor(std::string_view(text, length));
}

void notex_html_start(Accessor *styler, Sci_Position start) {
	styler->StartAt(start);
	styler->StartSegment(start);
}

void notex_html_flush(Accessor *styler) {
	styler->Flush();
}

Sci_Position notex_html_segment(Accessor *styler) {
	return styler->GetStartSegment();
}

int notex_html_style(Accessor *styler, Sci_Position position) {
	return styler->StyleIndexAt(position);
}

Sci_Position notex_html_get_line(Accessor *styler, Sci_Position position) {
	return styler->GetLine(position);
}

Sci_Position notex_html_line_start(Accessor *styler, Sci_Position line) {
	return styler->LineStart(line);
}

int notex_html_get_line_state(Accessor *styler, Sci_Position line) {
	return styler->GetLineState(line);
}

void notex_html_set_line_state(Accessor *styler, Sci_Position line, int state) {
	styler->SetLineState(line, state);
}

int notex_html_get_level(Accessor *styler, Sci_Position line) {
	return styler->LevelAt(line);
}

void notex_html_set_level(Accessor *styler, Sci_Position line, int level) {
	styler->SetLevel(line, level);
}

size_t notex_html_range(Accessor *styler, Sci_Position start, Sci_Position end, char *output, size_t capacity) {
	const Sci_Position length = std::min(end, styler->Length()) - start;
	if (start < 0 || length <= 0)
		return 0;
	const auto count = std::min(static_cast<size_t>(length), capacity);
	styler->MultiByteAccess()->GetCharRange(output, start, count);
	return count;
}

int notex_html_is_lead(Accessor *styler, int ch) {
	return styler->IsLeadByte(static_cast<char>(ch));
}
}

// HTML lexer entry point.
void SCI_METHOD LexerHTML::Lex(Sci_PositionU start, Sci_Position length, int initial, IDocument *document) {
	Accessor styler(document, nullptr);
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	if (start > size || length < 0 || static_cast<Sci_PositionU>(length) > size - start)
		return;
	const unsigned flags = (isXml ? 1u : 0u) |
		(isPHPScript ? 2u : 0u) |
		(options.caseSensitive ? 4u : 0u) |
		(options.allowScripts ? 8u : 0u) |
		(options.isMako ? 16u : 0u) |
		(options.isDjango ? 32u : 0u) |
		((isXml ? options.allowASPinXML : options.allowASPinHTML) ? 64u : 0u) |
		(options.foldHTML ? 128u : 0u) |
		(options.fold ? 256u : 0u) |
		(options.foldHTMLPreprocessor ? 512u : 0u) |
		(options.foldCompact ? 1024u : 0u) |
		(options.foldComment ? 2048u : 0u) |
		(options.foldHeredoc ? 4096u : 0u) |
		(options.foldXmlAtTagOpen ? 8192u : 0u);
	const HtmlLexConfig config{flags, options.aspDefaultLanguage,
		static_cast<int>(isXml ? options.allowPHPinXML : options.allowPHPinHTML),
		{&keywordsHTML, &keywordsJS, &keywordsVB, &keywordsPy, &keywordsPHP, &keywordsSGML},
		{&subStyles.Classifier(SCE_H_TAG), &subStyles.Classifier(SCE_H_ATTRIBUTE),
			&subStyles.Classifier(SCE_HJ_WORD), &subStyles.Classifier(SCE_HJA_WORD),
			&subStyles.Classifier(SCE_HB_WORD), &subStyles.Classifier(SCE_HP_WORD),
			&subStyles.Classifier(SCE_HPHP_WORD)}};
	notex_html_lex(&styler, &rustState, static_cast<Sci_Position>(start), length, initial, &config);
}
