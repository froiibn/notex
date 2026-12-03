// Scintilla source code edit control
/** @file LexCIL.cxx
 ** Lexer for Common Intermediate Language
 ** Written by Jad Altahan (github.com/xv)
 ** CIL manual: https://www.ecma-international.org/publications/standards/Ecma-335.htm
 **/
// Copyright 1998-2001 by Neil Hodgson <neilh@scintilla.org>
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
using Lexilla::LexAccessor;
using Lexilla::LexerModule;
using Lexilla::StyleContext;
using Lexilla::WordList;
using Lexilla::DefaultLexer;
using Lexilla::LexicalClass;
using Lexilla::OptionSet;
using Scintilla::IDocument;
using Scintilla::ILexer5;

struct CilCursor {
	int current;
	int next;
	int state;
	bool lineStart;
	bool lineEnd;
	bool more;
};

namespace {
CilCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineStart, context.atLineEnd, context.More()};
}
}

extern "C" {
void notex_cil_lex(StyleContext *, CilCursor *, const WordList *);
void notex_cil_fold(LexAccessor *, Sci_Position, Sci_Position, Sci_Position, int, bool, bool);

void notex_cil_advance(StyleContext *context, CilCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_cil_state(StyleContext *context, CilCursor *cursor, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
	*cursor = Snapshot(*context);
}

void notex_cil_token(StyleContext *context, unsigned char *buffer, size_t length) {
	context->GetCurrent(reinterpret_cast<char *>(buffer), length);
}

bool notex_cil_word(const WordList *words, int index, const unsigned char *token) {
	return words[index].InList(reinterpret_cast<const char *>(token));
}

unsigned char notex_cil_byte(LexAccessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

Sci_Position notex_cil_line(LexAccessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_cil_style(LexAccessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

int notex_cil_level(LexAccessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_cil_set_level(LexAccessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
struct OptionsCIL {
    bool fold;
    bool foldComment;
    bool foldCommentMultiline;
    bool foldCompact;

    OptionsCIL() {
        fold = true;
        foldComment = false;
        foldCommentMultiline = true;
        foldCompact = true;
    }
};

static const char *const cilWordListDesc[] = {
    "Primary CIL keywords",
    "Metadata",
    "Opcode instructions",
    0
};

struct OptionSetCIL : public OptionSet<OptionsCIL> {
    OptionSetCIL() {
        DefineProperty("fold", &OptionsCIL::fold);
        DefineProperty("fold.comment", &OptionsCIL::foldComment);

        DefineProperty("fold.cil.comment.multiline", &OptionsCIL::foldCommentMultiline,
            "Set this property to 0 to disable folding multi-line comments when fold.comment=1.");

        DefineProperty("fold.compact", &OptionsCIL::foldCompact);

        DefineWordListSets(cilWordListDesc);
    }
};

LexicalClass lexicalClasses[] = {
    // Lexer CIL SCLEX_CIL SCE_CIL_:
    0,  "SCE_CIL_DEFAULT",     "default",              "White space",
    1,  "SCE_CIL_COMMENT",     "comment",              "Multi-line comment",
    2,  "SCE_CIL_COMMENTLINE", "comment line",         "Line comment",
    3,  "SCE_CIL_WORD",        "keyword",              "Keyword 1",
    4,  "SCE_CIL_WORD2",       "keyword",              "Keyword 2",
    5,  "SCE_CIL_WORD3",       "keyword",              "Keyword 3",
    6,  "SCE_CIL_STRING",      "literal string",       "Double quoted string",
    7,  "SCE_CIL_LABEL",       "label",                "Code label",
    8,  "SCE_CIL_OPERATOR",    "operator",             "Operators",
    9, "SCE_CIL_IDENTIFIER",  "identifier",           "Identifiers",
    10,  "SCE_CIL_STRINGEOL",   "error literal string", "String is not closed",
};


bool Valid(Sci_PositionU start, Sci_Position length, const IDocument *document) {
	const auto size = static_cast<Sci_PositionU>(document->Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

class LexerCIL final : public DefaultLexer {
	std::array<WordList, 3> words;
	OptionsCIL options;
	OptionSetCIL properties;

public:
	LexerCIL() : DefaultLexer("cil", SCLEX_CIL, lexicalClasses, std::size(lexicalClasses)) {
		SetOptionSet(&properties);
	}

	static ILexer5 *Factory() {
		return new LexerCIL;
	}

	Sci_Position SCI_METHOD PropertySet(const char *key, const char *value) override {
		return properties.PropertySet(&options, key, value) ? 0 : -1;
	}

	Sci_Position SCI_METHOD WordListSet(int slot, const char *wordList) override {
		if (slot < 0 || static_cast<size_t>(slot) >= words.size())
			return -1;
		WordList updated;
		updated.Set(wordList);
		if (words[slot] == updated)
			return -1;
		words[slot].Set(wordList);
		return 0;
	}

	int SCI_METHOD LineEndTypesSupported() override {
		return SC_LINE_END_TYPE_UNICODE;
	}

	int SCI_METHOD PrimaryStyleFromStyle(int style) override {
		return style;
	}

	void SCI_METHOD Lex(Sci_PositionU start, Sci_Position length, int initial, IDocument *document) override {
		if (!Valid(start, length, document))
			return;
		Accessor accessor(document, nullptr);
		if (initial == SCE_CIL_STRINGEOL)
			initial = SCE_CIL_DEFAULT;
		StyleContext context(start, length, initial, accessor);
		auto cursor = Snapshot(context);
		notex_cil_lex(&context, &cursor, words.data());
		context.Complete();
	}

	void SCI_METHOD Fold(Sci_PositionU start, Sci_Position length, int initial, IDocument *document) override {
		if (!options.fold || !Valid(start, length, document))
			return;
		LexAccessor accessor(document);
		const auto first = static_cast<Sci_Position>(start);
		notex_cil_fold(&accessor, first, first + length, accessor.Length(), initial,
			options.foldComment && options.foldCommentMultiline, options.foldCompact);
	}
};
}

extern const LexerModule lmCIL(SCLEX_CIL, LexerCIL::Factory, "cil", cilWordListDesc);
