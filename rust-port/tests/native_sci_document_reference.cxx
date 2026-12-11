// C entry points over the original Scintilla document-layer classes (PerLine, Decoration,
// ContractionState, CharClassify, CaseFolder, DBCS) so that the Rust document layer in
// src/sci can be driven with the same random operations and compared result by result
// (tests/native_sci_document_reference.rs).

#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstring>

#include <algorithm>
#include <array>
#include <forward_list>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#define Scintilla NotexReferenceScintilla
#include "scintilla/include/ScintillaTypes.h"
#include "scintilla/src/Debugging.h"
#include "scintilla/src/Position.h"
#include "scintilla/src/UniqueString.h"
#include "scintilla/src/SplitVector.h"
#include "scintilla/src/Partitioning.h"
#include "scintilla/src/RunStyles.h"
#include "scintilla/src/SparseVector.h"
#include "scintilla/src/CellBuffer.h"
#include "scintilla/src/PerLine.h"
#include "scintilla/src/Decoration.h"
#include "scintilla/src/ContractionState.h"
#include "scintilla/src/CharClassify.h"
#include "scintilla/src/CaseFolder.h"
#include "scintilla/src/DBCS.h"
#undef Scintilla

namespace {

namespace Original = NotexReferenceScintilla::Internal;
using Line = Sci::Line;

template <typename T>
T *As(void *object) noexcept {
	return static_cast<T *>(object);
}

}

extern "C" {

// Line markers: op 0 Init, 1 InsertLine, 2 InsertLines, 3 RemoveLine, 4 MarkValue,
// 5 MarkerNext, 6 AddMark, 7 MergeMarkers, 8 DeleteMark, 9 DeleteMarkFromHandle,
// 10 LineFromHandle, 11 HandleFromLine, 12 NumberFromLine.
void *notex_sci_ref_markers_new() { return new Original::LineMarkers(); }
void notex_sci_ref_markers_free(void *object) { delete As<Original::LineMarkers>(object); }
int64_t notex_sci_ref_markers(void *object, int op, int64_t a, int64_t b, int64_t c) {
	auto &markers = *As<Original::LineMarkers>(object);
	switch (op) {
	case 0: markers.Init(); return 0;
	case 1: markers.InsertLine(a); return 0;
	case 2: markers.InsertLines(a, b); return 0;
	case 3: markers.RemoveLine(a); return 0;
	case 4: return markers.MarkValue(a);
	case 5: return markers.MarkerNext(a, static_cast<int>(b));
	case 6: return markers.AddMark(a, static_cast<int>(b), c);
	case 7: markers.MergeMarkers(a); return 0;
	case 8: return markers.DeleteMark(a, static_cast<int>(b), c != 0);
	case 9: markers.DeleteMarkFromHandle(static_cast<int>(a)); return 0;
	case 10: return markers.LineFromHandle(static_cast<int>(a));
	case 11: return markers.HandleFromLine(a, static_cast<int>(b));
	case 12: return markers.NumberFromLine(a, static_cast<int>(b));
	default: return -999;
	}
}

// Fold levels: op 0 Init, 1 InsertLine, 2 InsertLines, 3 RemoveLine, 4 ExpandLevels,
// 5 ClearLevels, 6 SetLevel, 7 GetLevel, 8 GetFoldLevel, 9 GetFoldParent.
void *notex_sci_ref_levels_new() { return new Original::LineLevels(); }
void notex_sci_ref_levels_free(void *object) { delete As<Original::LineLevels>(object); }
int64_t notex_sci_ref_levels(void *object, int op, int64_t a, int64_t b, int64_t c) {
	auto &levels = *As<Original::LineLevels>(object);
	switch (op) {
	case 0: levels.Init(); return 0;
	case 1: levels.InsertLine(a); return 0;
	case 2: levels.InsertLines(a, b); return 0;
	case 3: levels.RemoveLine(a); return 0;
	case 4: levels.ExpandLevels(a); return 0;
	case 5: levels.ClearLevels(); return 0;
	case 6: return levels.SetLevel(a, static_cast<int>(b), c);
	case 7: return levels.GetLevel(a);
	case 8: return static_cast<int>(levels.GetFoldLevel(a));
	case 9: return levels.GetFoldParent(a);
	default: return -999;
	}
}

// Line states: op 0 Init, 1 InsertLine, 2 InsertLines, 3 RemoveLine, 4 SetLineState,
// 5 GetLineState, 6 GetMaxLineState.
void *notex_sci_ref_states_new() { return new Original::LineState(); }
void notex_sci_ref_states_free(void *object) { delete As<Original::LineState>(object); }
int64_t notex_sci_ref_states(void *object, int op, int64_t a, int64_t b, int64_t c) {
	auto &states = *As<Original::LineState>(object);
	switch (op) {
	case 0: states.Init(); return 0;
	case 1: states.InsertLine(a); return 0;
	case 2: states.InsertLines(a, b); return 0;
	case 3: states.RemoveLine(a); return 0;
	case 4: return states.SetLineState(a, static_cast<int>(b), c);
	case 5: return states.GetLineState(a);
	case 6: return states.GetMaxLineState();
	default: return -999;
	}
}

// Annotations: op 0 Init, 1 InsertLine, 2 InsertLines, 3 RemoveLine, 4 Empty,
// 5 MultipleStyles, 6 Style, 7 SetStyle, 8 ClearAll, 9 Length, 10 Lines.
void *notex_sci_ref_annotations_new() { return new Original::LineAnnotation(); }
void notex_sci_ref_annotations_free(void *object) { delete As<Original::LineAnnotation>(object); }
int64_t notex_sci_ref_annotations(void *object, int op, int64_t a, int64_t b) {
	auto &annotations = *As<Original::LineAnnotation>(object);
	switch (op) {
	case 0: annotations.Init(); return 0;
	case 1: annotations.InsertLine(a); return 0;
	case 2: annotations.InsertLines(a, b); return 0;
	case 3: annotations.RemoveLine(a); return 0;
	case 4: return annotations.Empty();
	case 5: return annotations.MultipleStyles(a);
	case 6: return annotations.Style(a);
	case 7: annotations.SetStyle(a, static_cast<int>(b)); return 0;
	case 8: annotations.ClearAll(); return 0;
	case 9: return annotations.Length(a);
	case 10: return annotations.Lines(a);
	default: return -999;
	}
}
const char *notex_sci_ref_annotation_text(void *object, int64_t line) {
	return As<Original::LineAnnotation>(object)->Text(line);
}
const unsigned char *notex_sci_ref_annotation_styles(void *object, int64_t line) {
	return As<Original::LineAnnotation>(object)->Styles(line);
}
void notex_sci_ref_annotation_set_text(void *object, int64_t line, const char *text) {
	As<Original::LineAnnotation>(object)->SetText(line, text);
}
void notex_sci_ref_annotation_set_styles(void *object, int64_t line, const unsigned char *styles) {
	As<Original::LineAnnotation>(object)->SetStyles(line, styles);
}

// Tab stops: op 0 Init, 1 InsertLine, 2 InsertLines, 3 RemoveLine, 4 ClearTabstops,
// 5 AddTabstop, 6 GetNextTabstop.
void *notex_sci_ref_tabstops_new() { return new Original::LineTabstops(); }
void notex_sci_ref_tabstops_free(void *object) { delete As<Original::LineTabstops>(object); }
int64_t notex_sci_ref_tabstops(void *object, int op, int64_t a, int64_t b) {
	auto &tabstops = *As<Original::LineTabstops>(object);
	switch (op) {
	case 0: tabstops.Init(); return 0;
	case 1: tabstops.InsertLine(a); return 0;
	case 2: tabstops.InsertLines(a, b); return 0;
	case 3: tabstops.RemoveLine(a); return 0;
	case 4: return tabstops.ClearTabstops(a);
	case 5: return tabstops.AddTabstop(a, static_cast<int>(b));
	case 6: return tabstops.GetNextTabstop(a, static_cast<int>(b));
	default: return -999;
	}
}

// Decoration lists: op 0 SetCurrentIndicator, 1 GetCurrentIndicator, 2 SetCurrentValue,
// 3 GetCurrentValue, 4 InsertSpace, 5 DeleteRange, 6 DeleteLexerDecorations, 7 AllOnFor,
// 8 ValueAt, 9 Start, 10 End, 11 ClickNotified, 12 SetClickNotified, 13 view size.
void *notex_sci_ref_decorations_new(int large) {
	return Original::DecorationListCreate(large != 0).release();
}
void notex_sci_ref_decorations_free(void *object) { delete As<Original::IDecorationList>(object); }
int64_t notex_sci_ref_decorations(void *object, int op, int64_t a, int64_t b) {
	auto &list = *As<Original::IDecorationList>(object);
	switch (op) {
	case 0: list.SetCurrentIndicator(static_cast<int>(a)); return 0;
	case 1: return list.GetCurrentIndicator();
	case 2: list.SetCurrentValue(static_cast<int>(a)); return 0;
	case 3: return list.GetCurrentValue();
	case 4: list.InsertSpace(a, b); return 0;
	case 5: list.DeleteRange(a, b); return 0;
	case 6: list.DeleteLexerDecorations(); return 0;
	case 7: return list.AllOnFor(a);
	case 8: return list.ValueAt(static_cast<int>(a), b);
	case 9: return list.Start(static_cast<int>(a), b);
	case 10: return list.End(static_cast<int>(a), b);
	case 11: return list.ClickNotified();
	case 12: list.SetClickNotified(a != 0); return 0;
	case 13: return static_cast<int64_t>(list.View().size());
	default: return -999;
	}
}
int notex_sci_ref_decorations_fill(void *object, int64_t position, int value, int64_t length,
	int64_t *changedPosition, int64_t *changedLength) {
	const auto result = As<Original::IDecorationList>(object)->FillRange(position, value, length);
	*changedPosition = result.position;
	*changedLength = result.fillLength;
	return result.changed;
}
// One decoration of the view: op 0 Indicator, 1 Length, 2 ValueAt, 3 StartRun, 4 EndRun,
// 5 Runs, 6 Empty.
int64_t notex_sci_ref_decorations_view(void *object, int64_t index, int op, int64_t a) {
	const Original::IDecoration &deco = *As<Original::IDecorationList>(object)->View().at(index);
	switch (op) {
	case 0: return deco.Indicator();
	case 1: return deco.Length();
	case 2: return deco.ValueAt(a);
	case 3: return deco.StartRun(a);
	case 4: return deco.EndRun(a);
	case 5: return deco.Runs();
	case 6: return deco.Empty();
	default: return -999;
	}
}

// A single decoration: op 0..6 as for the view, 7 SetValueAt(a, b), 8 InsertSpace(a, b).
void *notex_sci_ref_decoration_new(int large, int indicator) {
	return Original::DecorationCreate(large != 0, indicator).release();
}
void notex_sci_ref_decoration_free(void *object) { delete As<Original::IDecoration>(object); }
int64_t notex_sci_ref_decoration(void *object, int op, int64_t a, int64_t b) {
	auto &deco = *As<Original::IDecoration>(object);
	switch (op) {
	case 0: return deco.Indicator();
	case 1: return deco.Length();
	case 2: return deco.ValueAt(a);
	case 3: return deco.StartRun(a);
	case 4: return deco.EndRun(a);
	case 5: return deco.Runs();
	case 6: return deco.Empty();
	case 7: deco.SetValueAt(a, static_cast<int>(b)); return 0;
	case 8: deco.InsertSpace(a, b); return 0;
	default: return -999;
	}
}

// Contraction state: op 0 Clear, 1 LinesInDoc, 2 LinesDisplayed, 3 DisplayFromDoc,
// 4 DisplayFromDocSub, 5 DisplayLastFromDoc, 6 DocFromDisplay, 7 InsertLines, 8 DeleteLines,
// 9 GetVisible, 10 SetVisible(a, b, c), 11 HiddenLines, 12 GetExpanded, 13 SetExpanded,
// 14 ExpandAll, 15 ContractedNext, 16 GetHeight, 17 SetHeight, 18 ShowAll.
void *notex_sci_ref_contraction_new(int large) {
	return Original::ContractionStateCreate(large != 0).release();
}
void notex_sci_ref_contraction_free(void *object) { delete As<Original::IContractionState>(object); }
int64_t notex_sci_ref_contraction(void *object, int op, int64_t a, int64_t b, int64_t c) {
	auto &state = *As<Original::IContractionState>(object);
	switch (op) {
	case 0: state.Clear(); return 0;
	case 1: return state.LinesInDoc();
	case 2: return state.LinesDisplayed();
	case 3: return state.DisplayFromDoc(a);
	case 4: return state.DisplayFromDocSub(a, b);
	case 5: return state.DisplayLastFromDoc(a);
	case 6: return state.DocFromDisplay(a);
	case 7: state.InsertLines(a, b); return 0;
	case 8: state.DeleteLines(a, b); return 0;
	case 9: return state.GetVisible(a);
	case 10: return state.SetVisible(a, b, c != 0);
	case 11: return state.HiddenLines();
	case 12: return state.GetExpanded(a);
	case 13: return state.SetExpanded(a, b != 0);
	case 14: return state.ExpandAll();
	case 15: return state.ContractedNext(a);
	case 16: return state.GetHeight(a);
	case 17: return state.SetHeight(a, static_cast<int>(b));
	case 18: state.ShowAll(); return 0;
	default: return -999;
	}
}
const char *notex_sci_ref_contraction_fold_text(void *object, int64_t line) {
	return As<Original::IContractionState>(object)->GetFoldDisplayText(line);
}
int notex_sci_ref_contraction_set_fold_text(void *object, int64_t line, const char *text) {
	return As<Original::IContractionState>(object)->SetFoldDisplayText(line, text);
}

// Character classes.
void *notex_sci_ref_char_classify_new() { return new Original::CharClassify(); }
void notex_sci_ref_char_classify_free(void *object) { delete As<Original::CharClassify>(object); }
void notex_sci_ref_char_classify_set_default(void *object, int includeWordClass) {
	As<Original::CharClassify>(object)->SetDefaultCharClasses(includeWordClass != 0);
}
void notex_sci_ref_char_classify_set(void *object, const unsigned char *chars, int characterClass) {
	As<Original::CharClassify>(object)->SetCharClasses(chars, static_cast<Original::CharacterClass>(characterClass));
}
int notex_sci_ref_char_classify_chars(void *object, int characterClass, unsigned char *buffer) {
	return As<Original::CharClassify>(object)->GetCharsOfClass(static_cast<Original::CharacterClass>(characterClass), buffer);
}
int notex_sci_ref_char_classify_class(void *object, int ch) {
	return static_cast<int>(As<Original::CharClassify>(object)->GetClass(static_cast<unsigned char>(ch)));
}
int notex_sci_ref_char_classify_is_word(void *object, int ch) {
	return As<Original::CharClassify>(object)->IsWord(static_cast<unsigned char>(ch));
}

// Case folders: a table folder, or the Unicode folder when `unicode`.
void *notex_sci_ref_case_folder_new(int unicode) {
	if (unicode)
		return static_cast<Original::CaseFolderTable *>(new Original::CaseFolderUnicode());
	return new Original::CaseFolderTable();
}
void notex_sci_ref_case_folder_free(void *object) { delete As<Original::CaseFolderTable>(object); }
void notex_sci_ref_case_folder_set_translation(void *object, int ch, int translation) {
	As<Original::CaseFolderTable>(object)->SetTranslation(static_cast<char>(ch), static_cast<char>(translation));
}
void notex_sci_ref_case_folder_standard_ascii(void *object) {
	As<Original::CaseFolderTable>(object)->StandardASCII();
}
size_t notex_sci_ref_case_folder_fold(void *object, char *folded, size_t sizeFolded, const char *mixed, size_t lenMixed) {
	return As<Original::CaseFolderTable>(object)->Fold(folded, sizeFolded, mixed, lenMixed);
}

// DBCS: op 0 DBCSIsLeadByte, 1 DBCSIsTrailByte, 2 IsDBCSValidSingleByte, 3 IsDBCSCodePage,
// 4 DBCSIndex(ch1 = codePage argument, ch2 = ch).
int notex_sci_ref_dbcs(int op, int codePage, int ch) {
	switch (op) {
	case 0: return Original::DBCSIsLeadByte(codePage, static_cast<char>(ch));
	case 1: return Original::DBCSIsTrailByte(codePage, static_cast<char>(ch));
	case 2: return Original::IsDBCSValidSingleByte(codePage, ch);
	case 3: return Original::IsDBCSCodePage(codePage);
	case 4: return Original::DBCSIndex(static_cast<char>(codePage), static_cast<char>(ch));
	default: return -999;
	}
}
// Creates a fold map whose entry i holds (i & 0xFF, seed) and returns nothing.
void notex_sci_ref_dbcs_create_fold_map(int codePage, int seed) {
	Original::FoldMap *map = Original::DBCSCreateFoldMap(codePage);
	for (size_t i = 0; i < map->size(); ++i) {
		(*map)[i].chars[0] = static_cast<char>(i & 0xFF);
		(*map)[i].chars[1] = static_cast<char>(seed);
	}
}
// Returns -1 without a fold map, else the two bytes of entry `index` as ch0 | ch1 << 8.
int notex_sci_ref_dbcs_fold_map_entry(int codePage, int index) {
	const Original::FoldMap *map = Original::DBCSGetFoldMap(codePage);
	if (!map)
		return -1;
	const auto &pair = (*map)[index];
	return static_cast<unsigned char>(pair.chars[0]) | (static_cast<unsigned char>(pair.chars[1]) << 8);
}

}
