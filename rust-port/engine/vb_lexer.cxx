// Scintilla source code edit control
/** @file LexVB.cxx
 ** Lexer adapter for Visual Basic and VBScript.
 **/
// Copyright 1998-2005 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file describes the conditions under which this software may be distributed.

#include <array>
#include <cassert>
#include <map>
#include <string>
#include <string_view>

#include "ILexer.h"
#include "Scintilla.h"
#include "SciLexer.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "StyleContext.h"
#include "LexerModule.h"
#include "OptionSet.h"
#include "DefaultLexer.h"

using Lexilla::Accessor;
using Lexilla::LexerModule;
using Lexilla::StyleContext;
using Lexilla::WordList;
using Lexilla::DefaultLexer;
using Lexilla::LexicalClass;
using Lexilla::OptionSet;
using Scintilla::IDocument;
using Scintilla::ILexer5;

struct VBCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
};

namespace {
VBCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More()};
}
}

extern "C" {
void notex_vb_lex(StyleContext *, VBCursor *, const WordList *, bool, bool);
void notex_vb_fold(Accessor *, Sci_Position, Sci_Position);

void notex_vb_advance(StyleContext *context, VBCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_vb_state(StyleContext *context, VBCursor *cursor, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
	*cursor = Snapshot(*context);
}

void notex_vb_token(StyleContext *context, unsigned char *buffer, size_t length) {
	context->GetCurrentLowered(reinterpret_cast<char *>(buffer), length);
}

bool notex_vb_word(const WordList *words, int index, const unsigned char *token) {
	return words[index].InList(reinterpret_cast<const char *>(token));
}

unsigned char notex_vb_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

Sci_Position notex_vb_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

Sci_Position notex_vb_line_start(Accessor *accessor, Sci_Position line) {
	return accessor->LineStart(line);
}

int notex_vb_indent(Accessor *accessor, Sci_Position line) {
	int flags = 0;
	return accessor->IndentAmount(line, &flags, [](Accessor &styler, Sci_Position pos, Sci_Position length) {
		return length > 0 && styler[pos] == '\'';
	});
}

void notex_vb_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
// Options used for LexerVB
struct OptionsVB {
	bool fold = false;
	bool allowMultilineStr = false;
};

const char * const vbWordListDesc[] = {
	"Keywords",
	"user1",
	"user2",
	"user3",
	nullptr
};

struct OptionSetVB : public OptionSet<OptionsVB> {
	OptionSetVB() {
		DefineProperty("fold", &OptionsVB::fold);

		DefineProperty("lexer.vb.strings.multiline", &OptionsVB::allowMultilineStr,
			"Set to 1 to allow strings to continue over line ends.");

		DefineWordListSets(vbWordListDesc);
	}
};

LexicalClass lexicalClasses[] = {
	// Lexer vb SCLEX_VB SCE_B_:
	0, "SCE_B_DEFAULT", "default", "White space",
	1, "SCE_B_COMMENT", "comment", "Comment: '",
	2, "SCE_B_NUMBER", "literal numeric", "Number",
	3, "SCE_B_KEYWORD", "keyword", "Keyword",
	4, "SCE_B_STRING", "literal string", "Double quoted string",
	5, "SCE_B_PREPROCESSOR", "preprocessor", "Preprocessor",
	6, "SCE_B_OPERATOR", "operator", "Operators",
	7, "SCE_B_IDENTIFIER", "identifier", "Identifiers",
	8, "SCE_B_DATE", "literal date", "Date",
	9, "SCE_B_STRINGEOL", "error literal string", "End of line where string is not closed",
	10, "SCE_B_KEYWORD2", "identifier", "Keywords2",
	11, "SCE_B_KEYWORD3", "identifier", "Keywords3",
	12, "SCE_B_KEYWORD4", "identifier", "Keywords4",
};

bool Valid(Sci_PositionU start, Sci_Position length, const IDocument *document) {
	const auto size = static_cast<Sci_PositionU>(document->Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

class LexerVB final : public DefaultLexer {
	bool script;
	std::array<WordList, 4> words;
	OptionsVB options;
	OptionSetVB properties;

public:
	LexerVB(const char *name, int identifier, bool script_) :
		DefaultLexer(name, identifier, lexicalClasses, std::size(lexicalClasses)), script(script_) {
		SetOptionSet(&properties);
	}

	static ILexer5 *FactoryVB() {
		return new LexerVB("vb", SCLEX_VB, false);
	}

	static ILexer5 *FactoryVBScript() {
		return new LexerVB("vbscript", SCLEX_VBSCRIPT, true);
	}

	Sci_Position SCI_METHOD PropertySet(const char *key, const char *value) override {
		return properties.PropertySet(&options, key, value) ? 0 : -1;
	}

	Sci_Position SCI_METHOD WordListSet(int slot, const char *wordList) override {
		return slot >= 0 && static_cast<size_t>(slot) < words.size() && words[slot].Set(wordList, true) ? 0 : -1;
	}

	void SCI_METHOD Lex(Sci_PositionU start, Sci_Position length, int initial, IDocument *document) override {
		if (!Valid(start, length, document))
			return;
		Accessor accessor(document, nullptr);
		accessor.StartAt(start);
		if (initial == SCE_B_STRINGEOL || initial == SCE_B_COMMENT || initial == SCE_B_PREPROCESSOR)
			initial = SCE_B_DEFAULT;
		StyleContext context(start, length, initial, accessor);
		auto cursor = Snapshot(context);
		notex_vb_lex(&context, &cursor, words.data(), script, options.allowMultilineStr);
		context.Complete();
	}

	void SCI_METHOD Fold(Sci_PositionU start, Sci_Position length, int, IDocument *document) override {
		if (!options.fold || !Valid(start, length, document))
			return;
		Accessor accessor(document, nullptr);
		const auto first = static_cast<Sci_Position>(start);
		notex_vb_fold(&accessor, first, first + length);
	}
};
}

extern const LexerModule lmVB(SCLEX_VB, LexerVB::FactoryVB, "vb", vbWordListDesc);
extern const LexerModule lmVBScript(SCLEX_VBSCRIPT, LexerVB::FactoryVBScript, "vbscript", vbWordListDesc);
