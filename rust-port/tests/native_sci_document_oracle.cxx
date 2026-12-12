// Oracle for the Rust port of Scintilla's Document (rust-port/src/sci/document): the
// original Document.cxx with PerLine, Decoration, CharClassify, CaseFolder,
// CaseConvert, CharacterCategoryMap, CharacterType and RESearch, compiled unchanged
// from the pinned upstream sources beside the CellBuffer oracle. The build defines
// Scintilla as NotexDocumentOracle so none of these symbols meet the product's adapted
// copies. tests/sci_document_oracle_reference.rs drives the same operations on this
// document and on the Rust one and compares every result, every notification and a
// snapshot of the whole document after each step.

#include <cstddef>
#include <cstdint>
#include <cstring>
#include <cassert>
#include <climits>

#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include <array>
#include <map>
#include <forward_list>
#include <optional>
#include <algorithm>
#include <memory>

#include "ScintillaTypes.h"
#include "ILoader.h"
#include "ILexer.h"

#include "scintilla/src/Debugging.h"
#include "scintilla/src/CharacterType.h"
#include "scintilla/src/CharacterCategoryMap.h"
#include "scintilla/src/Position.h"
#include "scintilla/src/SplitVector.h"
#include "scintilla/src/Partitioning.h"
#include "scintilla/src/RunStyles.h"
#include "scintilla/src/CellBuffer.h"
#include "scintilla/src/PerLine.h"
#include "scintilla/src/CharClassify.h"
#include "scintilla/src/Decoration.h"
#include "scintilla/src/CaseFolder.h"
#include "scintilla/src/Document.h"
#include "scintilla/src/RESearch.h"
#include "scintilla/src/UniConversion.h"

using namespace Scintilla;
using namespace Scintilla::Internal;

// The build defines SCI_OWNREGEX like the product, so Document.cxx leaves the factory
// to its host. This declaration is token for token the one in Document.cxx (the build
// renames BuiltinRegex there and here alike), whose member functions it uses.
class BuiltinRegex : public RegexSearchBase {
public:
	explicit BuiltinRegex(CharClassify *charClassTable) : search(charClassTable) {}

	Sci::Position FindText(Document *doc, Sci::Position minPos, Sci::Position maxPos, const char *s,
                        bool caseSensitive, bool word, bool wordStart, FindOption flags,
                        Sci::Position *length) override;

	const char *SubstituteByPosition(Document *doc, const char *text, Sci::Position *length) override;

private:
	RESearch search;
	std::string substituted;
};

namespace Scintilla::Internal {
// Set by native_sci_regex_oracle.cxx while it searches with another engine.
RegexSearchBase *(*regexSearchFactory)(CharClassify *) = nullptr;
}

RegexSearchBase *Scintilla::Internal::CreateRegexSearch(CharClassify *charClassTable) {
	if (regexSearchFactory)
		return regexSearchFactory(charClassTable);
	return new BuiltinRegex(charClassTable);
}

namespace {

// Watcher behaviours, the same in tests/sci_document_oracle_reference.rs.
constexpr int clearReadOnlyOnAttempt = 1;
constexpr int changeInsertion = 2;
constexpr int containerStyling = 4;

struct Log {
	std::vector<int64_t> entries;
	void Push(int64_t value) { entries.push_back(value); }
	void Bytes(const char *text, Sci::Position length) {
		for (Sci::Position i = 0; i < length; i++)
			entries.push_back(static_cast<unsigned char>(text[i]));
	}
};

struct RecordingWatcher final : DocWatcher {
	Log *log;
	int behaviour;
	RecordingWatcher(Log *log_, int behaviour_) noexcept : log(log_), behaviour(behaviour_) {}

	void NotifyModifyAttempt(Document *doc, void *) override {
		log->Push(0);
		if (behaviour & clearReadOnlyOnAttempt)
			doc->SetReadOnly(false);
	}
	void NotifySavePoint(Document *, void *, bool atSavePoint) override {
		log->Push(1);
		log->Push(atSavePoint);
	}
	void NotifyModified(Document *doc, DocModification mh, void *) override {
		log->Push(2);
		log->Push(static_cast<int64_t>(mh.modificationType));
		log->Push(mh.position);
		log->Push(mh.length);
		log->Push(mh.linesAdded);
		log->Push(mh.line);
		log->Push(static_cast<int64_t>(mh.foldLevelNow));
		log->Push(static_cast<int64_t>(mh.foldLevelPrev));
		log->Push(mh.annotationLinesAdded);
		log->Push(mh.token);
		log->Push(mh.newPos);
		const bool hasText = mh.text && mh.length > 0;
		log->Push(hasText);
		if (hasText)
			log->Bytes(mh.text, mh.length);
		if ((behaviour & changeInsertion) && FlagSet(mh.modificationType, ModificationFlags::InsertCheck) &&
			mh.text && mh.length > 0 && mh.text[0] == '#') {
			// Drop the marker; a lone marker inserts nothing.
			doc->ChangeInsertion(mh.text + 1, mh.length - 1);
		}
	}
	void NotifyDeleted(Document *, void *) noexcept override {
		log->Push(3);
	}
	void NotifyStyleNeeded(Document *doc, void *, Sci::Position endPos) override {
		log->Push(4);
		log->Push(endPos);
		if (behaviour & containerStyling) {
			const Sci::Position start = doc->LineStart(doc->SciLineFromPosition(doc->GetEndStyled()));
			std::string styles;
			for (Sci::Position pos = start; pos < endPos; pos++)
				styles.push_back(static_cast<char>((static_cast<unsigned char>(doc->CharAt(pos)) + pos) % 31));
			doc->StartStyling(start);
			doc->SetStyles(endPos - start, styles.data());
		}
	}
	void NotifyErrorOccurred(Document *, void *, Status status) override {
		log->Push(5);
		log->Push(static_cast<int64_t>(status));
	}
	void NotifyGroupCompleted(Document *, void *) noexcept override {
		log->Push(6);
	}
};

struct RecordingViewState final : ViewState {
	Log *log;
	explicit RecordingViewState(Log *log_) noexcept : log(log_) {}
	void TruncateUndo(int index) override {
		log->Push(7);
		log->Push(index);
	}
};

struct Oracle {
	Log log;
	Document *doc;
	std::unique_ptr<RecordingWatcher> watcher;
	std::vector<int64_t> values;
	std::vector<int64_t> taken;
	explicit Oracle(int options) : doc(new Document(static_cast<DocumentOption>(options))) {
		doc->AddRef();
	}
	~Oracle() {
		doc->Release();
	}
	void Bytes(const char *text, size_t length) {
		for (size_t i = 0; i < length; i++)
			values.push_back(static_cast<unsigned char>(text[i]));
	}
	void Styled(const StyledText &st) {
		values.push_back(static_cast<int64_t>(st.length));
		values.push_back(st.text != nullptr);
		if (st.text)
			Bytes(st.text, st.length);
		values.push_back(st.multipleStyles);
		values.push_back(static_cast<int64_t>(st.style));
		values.push_back(st.styles != nullptr);
		if (st.styles)
			Bytes(reinterpret_cast<const char *>(st.styles), st.length);
	}
	void Snapshot() {
		Document &d = *doc;
		const Sci::Position length = d.Length();
		const Sci::Line lines = d.LinesTotal();
		values.push_back(length);
		values.push_back(lines);
		values.push_back(d.GetEndStyled());
		values.push_back(d.GetStyleClock());
		values.push_back(d.CanUndo());
		values.push_back(d.CanRedo());
		values.push_back(d.IsSavePoint());
		values.push_back(d.UndoCurrent());
		values.push_back(d.UndoActions());
		values.push_back(d.UndoSequenceDepth());
		values.push_back(d.TentativeActive());
		values.push_back(d.IsReadOnly());
		values.push_back(d.IsCollectingUndo());
		values.push_back(d.GetMaxLineState());
		values.push_back(d.HasCaseFolder());
		for (Sci::Position pos = 0; pos < length; pos++)
			values.push_back(static_cast<unsigned char>(d.CharAt(pos)));
		for (Sci::Position pos = 0; pos < length; pos++)
			values.push_back(d.StyleIndexAt(pos));
		for (Sci::Line line = 0; line <= lines; line++) {
			values.push_back(d.LineStart(line));
			values.push_back(d.LineEnd(line));
			values.push_back(d.GetLevel(line));
			values.push_back(d.GetLineState(line));
			values.push_back(d.GetMark(line, true));
			values.push_back(d.AnnotationLines(line));
			Styled(d.AnnotationStyledText(line));
			Styled(d.MarginStyledText(line));
			Styled(d.EOLAnnotationStyledText(line));
		}
		for (int indicator = 0; indicator < 4; indicator++) {
			Sci::Position pos = 0;
			while (pos < length) {
				values.push_back(pos);
				values.push_back(d.decorations->ValueAt(indicator, pos));
				const Sci::Position end = d.decorations->End(indicator, pos);
				values.push_back(end);
				if (end <= pos)
					break;
				pos = end;
			}
		}
		for (Sci::Position pos = 0; pos <= length; pos++)
			values.push_back(d.decorations->AllOnFor(pos));
		for (int undo = 0; undo < d.UndoActions(); undo++) {
			values.push_back(d.UndoActionType(undo));
			values.push_back(d.UndoActionPosition(undo));
			const std::string_view text = d.UndoActionText(undo);
			values.push_back(static_cast<int64_t>(text.length()));
			Bytes(text.data(), text.length());
		}
	}
	int64_t Op(int op, const int64_t *a, const char *text, size_t textLength);
};

// Case folders: Unicode for UTF-8, a table elsewhere with Latin-1 style high letters so
// folding is not only ASCII. tests/sci_document_oracle_reference.rs installs the same.
std::unique_ptr<CaseFolder> FolderFor(int codePage) {
	if (codePage == CpUtf8)
		return std::make_unique<CaseFolderUnicode>();
	auto folder = std::make_unique<CaseFolderTable>();
	if (codePage == 0) {
		for (int ch = 0xC0; ch <= 0xDE; ch++) {
			if (ch != 0xD7)
				folder->SetTranslation(static_cast<char>(ch), static_cast<char>(ch + 0x20));
		}
	}
	return folder;
}

int64_t Oracle::Op(int op, const int64_t *a, const char *textArg, size_t textLength) {
	Document &d = *doc;
	// A NUL terminated copy as the C string APIs read one past the given length.
	const std::string owned = textArg ? std::string(textArg, textLength) : std::string();
	const char *text = textArg ? owned.c_str() : nullptr;
	switch (op) {
	case 0: Snapshot(); return 0;
	case 1: return d.InsertString(a[0], text, static_cast<Sci::Position>(textLength));
	case 2: return d.DeleteChars(a[0], a[1]);
	case 3: return d.Undo();
	case 4: return d.Redo();
	case 5: d.BeginUndoAction(a[0] != 0); return 0;
	case 6: d.EndUndoAction(); return 0;
	case 7: d.AddUndoAction(a[0], a[1] != 0); return 0;
	case 8: d.SetSavePoint(); return 0;
	case 9: d.SetReadOnly(a[0] != 0); return 0;
	case 10: return d.SetUndoCollection(a[0] != 0);
	case 11: d.DeleteUndoHistory(); return 0;
	case 12: d.TentativeStart(); return 0;
	case 13: d.TentativeCommit(); return 0;
	case 14: d.TentativeUndo(); return 0;
	case 15: d.ChangeHistorySet(a[0] != 0); return 0;
	case 16: d.StartStyling(a[0]); return 0;
	case 17: return d.SetStyleFor(a[0], static_cast<char>(a[1]));
	case 18: return d.SetStyles(a[0], text);
	case 19: d.EnsureStyledTo(a[0]); return 0;
	case 20: return d.SetLevel(a[0], static_cast<int>(a[1]));
	case 21: return d.GetLastChild(a[0], a[1] < 0 ? std::optional<FoldLevel>() : std::optional<FoldLevel>(static_cast<FoldLevel>(a[1])), a[2]);
	case 22: return d.GetFoldParent(a[0]);
	case 23: d.ClearLevels(); return 0;
	case 24: {
		HighlightDelimiter hd;
		hd.SetEnabled(true);
		d.GetHighlightDelimiters(hd, a[0], a[1]);
		for (Sci::Line line = a[0] - 3; line <= a[0] + 3; line++) {
			values.push_back(hd.NeedsDrawing(line));
			values.push_back(hd.IsFoldBlockHighlighted(line));
			values.push_back(hd.IsHeadOfFoldBlock(line));
			values.push_back(hd.IsBodyOfFoldBlock(line));
			values.push_back(hd.IsTailOfFoldBlock(line));
		}
		return 0;
	}
	case 25: return d.AddMark(a[0], static_cast<int>(a[1]));
	case 26: d.AddMarkSet(a[0], static_cast<int>(a[1])); return 0;
	case 27: d.DeleteMark(a[0], static_cast<int>(a[1])); return 0;
	case 28: d.DeleteMarkFromHandle(static_cast<int>(a[0])); return 0;
	case 29: d.DeleteAllMarks(static_cast<int>(a[0])); return 0;
	case 30: return d.LineFromHandle(static_cast<int>(a[0]));
	case 31: return d.MarkerNext(a[0], static_cast<int>(a[1]));
	case 32: return d.MarkerNumberFromLine(a[0], static_cast<int>(a[1]));
	case 33: return d.MarkerHandleFromLine(a[0], static_cast<int>(a[1]));
	case 34: return d.SetLineState(a[0], static_cast<int>(a[1]));
	case 35: d.AnnotationSetText(a[0], text); return 0;
	case 36: d.AnnotationSetStyle(a[0], static_cast<int>(a[1])); return 0;
	case 37: d.AnnotationSetStyles(a[0], reinterpret_cast<const unsigned char *>(text)); return 0;
	case 38: d.AnnotationClearAll(); return 0;
	case 39: d.MarginSetText(a[0], text); return 0;
	case 40: d.MarginSetStyle(a[0], static_cast<int>(a[1])); return 0;
	case 41: d.MarginSetStyles(a[0], reinterpret_cast<const unsigned char *>(text)); return 0;
	case 42: d.MarginClearAll(); return 0;
	case 43: d.EOLAnnotationSetText(a[0], text); return 0;
	case 44: d.EOLAnnotationSetStyle(a[0], static_cast<int>(a[1])); return 0;
	case 45: d.EOLAnnotationClearAll(); return 0;
	case 46: d.DecorationSetCurrentIndicator(static_cast<int>(a[0])); return 0;
	case 47: d.DecorationFillRange(a[0], static_cast<int>(a[1]), a[2]); return 0;
	case 48: return d.LenChar(a[0]);
	case 49: return d.MovePositionOutsideChar(a[0], a[1], a[2] != 0);
	case 50: return d.NextPosition(a[0], static_cast<int>(a[1]));
	case 51: {
		const CharacterExtracted ce = d.CharacterAfter(a[0]);
		values.push_back(ce.widthBytes);
		return ce.character;
	}
	case 52: {
		const CharacterExtracted ce = d.CharacterBefore(a[0]);
		values.push_back(ce.widthBytes);
		return ce.character;
	}
	case 53: return d.GetRelativePosition(a[0], a[1]);
	case 54: return d.GetRelativePositionUTF16(a[0], a[1]);
	case 55: {
		Sci_Position width = -1;
		const int character = d.GetCharacterAndWidth(a[0], &width);
		values.push_back(width);
		return character;
	}
	case 56: return d.IsCrLf(a[0]);
	case 57: return d.ExtendWordSelect(a[0], static_cast<int>(a[1]), a[2] != 0);
	case 58: return d.NextWordStart(a[0], static_cast<int>(a[1]));
	case 59: return d.NextWordEnd(a[0], static_cast<int>(a[1]));
	case 60: return d.IsWordStartAt(a[0]) + 2 * d.IsWordEndAt(a[0]) + 4 * d.IsWordAt(a[0], a[1]);
	case 61: return d.WordPartLeft(a[0]);
	case 62: return d.WordPartRight(a[0]);
	case 63: return d.ExtendStyleRange(a[0], static_cast<int>(a[1]), a[2] != 0);
	case 64: return d.ParaUp(a[0]);
	case 65: return d.ParaDown(a[0]);
	case 66: return d.BraceMatch(a[0], 0, a[1], a[2] != 0);
	case 67: return d.VCHomePosition(a[0]);
	case 68: return d.GetColumn(a[0]);
	case 69: return d.FindColumn(a[0], a[1]);
	case 70: return d.CountCharacters(a[0], a[1]);
	case 71: return d.CountUTF16(a[0], a[1]);
	case 72: return d.GetLineIndentation(a[0]);
	case 73: return d.GetLineIndentPosition(a[0]);
	case 74: return d.LineFromPositionAfter(a[0], a[1]);
	case 75: return d.IsWhiteLine(a[0]);
	case 76: return static_cast<int64_t>(d.SafeSegment(std::string_view(text, textLength)));
	case 77: return d.DBCSDrawBytes(std::string_view(text, textLength));
	case 78: return static_cast<int64_t>(d.WordCharacterClass(static_cast<unsigned int>(a[0])));
	case 79: {
		Sci::Position length = static_cast<Sci::Position>(textLength);
		const Sci::Position pos = d.FindText(a[0], a[1], text, static_cast<FindOption>(a[2]), &length);
		values.push_back(length);
		return pos;
	}
	case 80: {
		Sci::Position length = static_cast<Sci::Position>(textLength);
		const char *substituted = d.SubstituteByPosition(text, &length);
		values.push_back(substituted != nullptr);
		if (substituted) {
			values.push_back(length);
			Bytes(substituted, length);
		}
		return 0;
	}
	case 81: d.ConvertLineEnds(static_cast<EndOfLine>(a[0])); return 0;
	case 82: {
		const std::string transformed = Document::TransformLineEnds(std::string_view(text, textLength), static_cast<EndOfLine>(a[0]));
		Bytes(transformed.data(), transformed.length());
		return static_cast<int64_t>(transformed.length());
	}
	case 83: return d.SetLineIndentation(a[0], a[1]);
	case 84: d.Indent(a[0] != 0, a[1], a[2]); return 0;
	case 85: return d.BackSpace(a[0], a[1] != 0);
	case 86: d.DelChar(a[0]); return 0;
	case 87: d.DelCharBack(a[0]); return 0;
	case 88:
		d.tabInChars = static_cast<int>(a[0]);
		d.indentInChars = static_cast<int>(a[1]);
		d.actualIndentInChars = static_cast<int>(a[2]);
		d.useTabs = a[3] != 0;
		d.backspaceUnindents = a[4] != 0;
		return 0;
	case 89: d.SetCharClasses(reinterpret_cast<const unsigned char *>(text), static_cast<CharacterClass>(a[0])); return 0;
	case 90: d.SetDefaultCharClasses(a[0] != 0); return 0;
	case 91: {
		unsigned char buffer[256]{};
		const int count = d.GetCharsOfClass(static_cast<CharacterClass>(a[0]), buffer);
		Bytes(reinterpret_cast<const char *>(buffer), count);
		return count;
	}
	case 92: return d.AddData(text, static_cast<Sci_Position>(textLength));
	case 93: d.ChangeLexerState(a[0], a[1]); return 0;
	case 94: d.SetErrorStatus(static_cast<int>(a[0])); return 0;
	case 95: d.AllocateLineCharacterIndex(static_cast<LineCharacterIndexType>(a[0])); return 0;
	case 96: d.ReleaseLineCharacterIndex(static_cast<LineCharacterIndexType>(a[0])); return 0;
	case 97:
		values.push_back(static_cast<int64_t>(d.LineCharacterIndex()));
		values.push_back(d.LineFromPositionIndex(a[0], static_cast<LineCharacterIndexType>(a[1])));
		return d.IndexLineStart(a[2], static_cast<LineCharacterIndexType>(a[1]));
	case 98: d.SetViewState(reinterpret_cast<void *>(static_cast<intptr_t>(a[0])),
		a[1] ? std::make_shared<RecordingViewState>(&log) : nullptr); return 0;
	case 99: return d.SetDBCSCodePage(static_cast<int>(a[0]));
	case 100: d.SetCaseFolder(a[0] ? FolderFor(d.dbcsCodePage) : nullptr); return 0;
	case 101: {
		watcher = std::make_unique<RecordingWatcher>(&log, static_cast<int>(a[0]));
		return d.AddWatcher(watcher.get(), nullptr);
	}
	case 102: return d.GetMark(a[0], a[1] != 0);
	case 103: {
		// Attach an ILexer5 handed over by the test (a Rust or an original C++ lexer).
		auto pli = std::make_unique<LexInterface>(doc);
		pli->SetInstance(reinterpret_cast<ILexer5 *>(static_cast<intptr_t>(a[0])));
		d.SetLexInterface(std::move(pli));
		return 0;
	}
	case 104: return static_cast<int64_t>(d.LineEndTypesSupported());
	case 105: return d.SetLineEndTypesAllowed(static_cast<LineEndType>(a[0]));
	case 106: return d.GetCharacterAndWidth(a[0], nullptr);
	case 107: return d.MatchesWordOptions(a[0] != 0, a[1] != 0, a[2], a[3]);
	case 108: {
		std::string_view view(text, textLength);
		const bool discarded = DiscardLastCombinedCharacter(view);
		values.push_back(static_cast<int64_t>(view.length()));
		return discarded;
	}
	case 109: {
		Range range(a[0], a[1]);
		std::string_view view(text, textLength);
		d.TrimReplacement(view, range);
		values.push_back(range.start);
		values.push_back(range.end);
		values.push_back(static_cast<int64_t>(view.data() - text));
		return static_cast<int64_t>(view.length());
	}
	case 110: d.SetCharacterCategoryOptimization(static_cast<int>(a[0])); return d.CharacterCategoryOptimization();
	case 111: d.AnnotationSetText(a[0], text); return d.AnnotationLines(a[0]);
	case 112: return static_cast<int64_t>(d.CodePageFamily());
	case 113: return d.IsDBCSDualByteAt(a[0]);
	case 114: return d.DBCSMinTrailByte();
	case 115: return d.ClampPositionIntoDocument(a[0]);
	case 116: return static_cast<int64_t>(d.Options());
	case 117: return d.UndoSequenceDepth();
	case 118: return d.ExtractCharacter(a[0]).character;
	default: break;
	}
	throw std::invalid_argument("unknown operation");
}

}

extern "C" {

void *notex_doc_oracle_new(int options) noexcept {
	return new Oracle(options);
}

void notex_doc_oracle_free(void *oracle) noexcept {
	delete static_cast<Oracle *>(oracle);
}

// Status: 0 returned normally, 1 Failure (result is its status), 2 runtime_error,
// 3 RegexError, 4 any other exception.
int64_t notex_doc_oracle_op(void *oracle, int op, const int64_t *args, const char *text, size_t length, int *status) noexcept {
	Oracle &o = *static_cast<Oracle *>(oracle);
	o.values.clear();
	*status = 0;
	try {
		return o.Op(op, args, text, length);
	} catch (const Failure &failure) {
		*status = 1;
		return static_cast<int64_t>(failure.status);
	} catch (const RegexError &) {
		*status = 3;
	} catch (const std::runtime_error &) {
		*status = 2;
	} catch (...) {
		*status = 4;
	}
	return 0;
}

const int64_t *notex_doc_oracle_values(void *oracle, size_t *length) noexcept {
	Oracle &o = *static_cast<Oracle *>(oracle);
	*length = o.values.size();
	return o.values.data();
}

// The notifications since the last call.
const int64_t *notex_doc_oracle_log(void *oracle, size_t *length) noexcept {
	Oracle &o = *static_cast<Oracle *>(oracle);
	o.taken.swap(o.log.entries);
	o.log.entries.clear();
	*length = o.taken.size();
	return o.taken.data();
}

void *notex_doc_oracle_idocument(void *oracle) noexcept {
	return static_cast<IDocument *>(static_cast<Oracle *>(oracle)->doc);
}

}
