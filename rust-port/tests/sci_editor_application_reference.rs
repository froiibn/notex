//! The application of the editor oracle (`sci_editor_oracle_reference.rs`): what it sends
//! to an editor, how it answers it, and the tests that compare two of them.
//!
//! `NOTEX_EDITOR_SEED=<n>` runs one scenario of each kind and prints every step before it
//! is taken, to find the one at which the original crashes. `NOTEX_EDITOR_SCENARIOS=<n>`
//! runs another number of scenarios, `NOTEX_EDITOR_FIRST=<n>` starts at another seed, and
//! `NOTEX_EDITOR_PORT=1` runs only the port, for a scenario that the original does not
//! survive.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::{c_char, c_void, CStr};
use std::ptr;
use std::rc::Rc;

use super::super::sci_view_oracle_reference::{Rng, ALLOCATIONS};
use super::{notex_editor_oracle_load, Call, Op, Original, Port, Side, APPLICATION};
use crate::sci::edit_view::{CharacterRangeFull, Rectangle};
use crate::sci::editor::{Message, NotificationData, RangeToFormatFull, TextRangeFull, TextToFindFull};
use crate::sci::scintilla_types::Notification;

/// What a parameter of a message means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Zero,
    Bool,
    /// A number in a range.
    Int(i64, i64),
    Position,
    Line,
    /// The length of the text in the other parameter.
    Length,
    Text,
    /// A buffer for text. Asked for its length first.
    Out,
    /// Bytes and their styles.
    Cells,
    Range,
    FindText,
    Colour,
    ColourAlpha,
    Style,
    Marker,
    Margin,
    Indicator,
    Selection,
    /// The original breaks when the main range does not exist.
    MainSelection,
    Element,
    Symbol,
    Mask,
    Find,
    ChangeHistory,
    Level,
    FoldFlags,
    EventMask,
    CaretPolicy,
    CaretStyle,
    Eol,
    CodePage,
    Pixels,
    Key,
    Command,
    Threads,
    /// One character, as text.
    Character,
    /// A few characters, as text.
    Short,
    /// Text in place of a character. The original reads the width of an empty one from
    /// before its buffer.
    Replacement,
    Font,
    Locale,
    Serialized,
    Pixmap,
    // Those of `ScintillaBase`, see `base`
    Entered,
    Separator,
    TypeSeparator,
    StyleEnd,
    WordList,
    Word,
    /// Characters that stop or fill up a list, or keywords.
    Characters,
    Tip,
    PropertyKey,
    PropertyValue,
}

use Kind::*;

struct Row {
    message: Message,
    name: &'static str,
    w: Kind,
    l: Kind,
}

macro_rules! rows {
    ($(($message:ident, $w:expr, $l:expr)),* $(,)?) => {
        &[$(Row { message: Message::$message, name: stringify!($message), w: $w, l: $l }),*]
    };
}

#[path = "sci_base_application_reference.rs"]
mod base;

use base::BASE_ROWS;

/// The messages that `Editor::WndProc` handles and what their parameters mean. Those that
/// need more than two values that fit together are in `SPECIAL`.
#[rustfmt::skip]
const ROWS: &[Row] = rows![
    (AddText, Length, Text), (AddStyledText, Length, Cells), (InsertText, Position, Text), (ChangeInsertion, Length, Text),
    (ClearAll, Zero, Zero), (DeleteRange, Position, Int(0, 12)), (ClearDocumentStyle, Zero, Zero), (GetLength, Zero, Zero),
    (GetCharAt, Position, Zero), (GetCurrentPos, Zero, Zero), (GetAnchor, Zero, Zero), (GetStyleAt, Position, Zero),
    (GetStyleIndexAt, Position, Zero), (Redo, Zero, Zero), (SelectAll, Zero, Zero), (SetSavePoint, Zero, Zero),
    (GetStyledText, Zero, Range), (GetStyledTextFull, Zero, Range), (CanRedo, Zero, Zero),
    (MarkerLineFromHandle, Int(0, 60), Zero), (MarkerDeleteHandle, Int(0, 60), Zero), (MarkerHandleFromLine, Line, Int(-1, 40)),
    (MarkerNumberFromLine, Line, Int(-1, 40)), (GetUndoCollection, Zero, Zero), (GetViewWS, Zero, Zero),
    (SetViewWS, Int(0, 4), Zero), (GetTabDrawMode, Zero, Zero), (SetTabDrawMode, Int(0, 3), Zero),
    (PositionFromPoint, Pixels, Pixels), (PositionFromPointClose, Pixels, Pixels), (GotoLine, Line, Zero),
    (GotoPos, Position, Zero), (SetAnchor, Position, Zero), (GetEndStyled, Zero, Zero), (ConvertEOLs, Int(0, 3), Zero),
    (GetEOLMode, Zero, Zero), (SetEOLMode, Int(0, 3), Zero), (StartStyling, Position, Zero), (SetStyling, Length, Style),
    (GetBufferedDraw, Zero, Zero), (SetBufferedDraw, Bool, Zero), (SetTabWidth, Int(0, 12), Zero), (GetTabWidth, Zero, Zero),
    (SetTabMinimumWidth, Pixels, Zero), (GetTabMinimumWidth, Zero, Zero), (ClearTabStops, Line, Zero), (AddTabStop, Line, Pixels),
    (GetNextTabStop, Line, Pixels), (SetCodePage, CodePage, Zero), (SetFontLocale, Zero, Locale), (GetFontLocale, Zero, Out),
    (GetIMEInteraction, Zero, Zero), (SetIMEInteraction, Int(0, 1), Zero), (MarkerDefine, Marker, Symbol),
    (MarkerSetFore, Marker, Colour), (MarkerSetBack, Marker, Colour), (MarkerSetBackSelected, Marker, Colour),
    (MarkerSetForeTranslucent, Marker, ColourAlpha), (MarkerSetBackTranslucent, Marker, ColourAlpha),
    (MarkerSetBackSelectedTranslucent, Marker, ColourAlpha), (MarkerSetStrokeWidth, Marker, Pixels), (MarkerEnableHighlight, Bool, Zero),
    (MarkerAdd, Line, Marker), (MarkerDelete, Line, Marker), (MarkerDeleteAll, Marker, Zero), (MarkerGet, Line, Zero),
    (MarkerNext, Line, Mask), (MarkerPrevious, Line, Mask), (MarkerDefinePixmap, Marker, Pixmap), (MarkerAddSet, Line, Mask),
    (MarkerSetAlpha, Marker, Int(-1, 257)), (MarkerGetLayer, Marker, Zero), (MarkerSetLayer, Marker, Int(0, 3)),
    (SetMarginTypeN, Margin, Int(0, 8)), (GetMarginTypeN, Margin, Zero), (SetMarginWidthN, Margin, Pixels),
    (GetMarginWidthN, Margin, Zero), (SetMarginMaskN, Margin, Mask), (GetMarginMaskN, Margin, Zero),
    (SetMarginSensitiveN, Margin, Bool), (GetMarginSensitiveN, Margin, Zero), (SetMarginCursorN, Margin, Int(-1, 8)),
    (GetMarginCursorN, Margin, Zero), (SetMarginBackN, Margin, Colour), (GetMarginBackN, Margin, Zero),
    (SetMargins, Int(1, 8), Zero), (GetMargins, Zero, Zero), (StyleClearAll, Zero, Zero), (StyleSetFore, Style, Colour),
    (StyleSetBack, Style, Colour), (StyleSetBold, Style, Bool), (StyleSetItalic, Style, Bool), (StyleSetSize, Style, Int(4, 20)),
    (StyleSetFont, Style, Font), (StyleSetEOLFilled, Style, Bool), (StyleResetDefault, Zero, Zero),
    (StyleSetUnderline, Style, Bool), (StyleGetFore, Style, Zero), (StyleGetBack, Style, Zero), (StyleGetBold, Style, Zero),
    (StyleGetItalic, Style, Zero), (StyleGetSize, Style, Zero), (StyleGetFont, Style, Out), (StyleGetEOLFilled, Style, Zero),
    (StyleGetUnderline, Style, Zero), (StyleGetCase, Style, Zero), (StyleGetCharacterSet, Style, Zero),
    (StyleGetVisible, Style, Zero), (StyleGetChangeable, Style, Zero), (StyleGetHotSpot, Style, Zero),
    (StyleSetCase, Style, Int(0, 4)), (StyleSetSizeFractional, Style, Int(400, 2000)), (StyleGetSizeFractional, Style, Zero),
    (StyleSetWeight, Style, Int(1, 999)), (StyleGetWeight, Style, Zero), (StyleSetCharacterSet, Style, Int(0, 255)),
    (StyleSetHotSpot, Style, Bool), (StyleSetCheckMonospaced, Style, Bool), (StyleGetCheckMonospaced, Style, Zero),
    (StyleSetStretch, Style, Int(1, 9)), (StyleGetStretch, Style, Zero), (StyleSetInvisibleRepresentation, Style, Short),
    (StyleGetInvisibleRepresentation, Style, Out), (SetElementColour, Element, ColourAlpha), (GetElementColour, Element, Zero),
    (ResetElementColour, Element, Zero), (GetElementIsSet, Element, Zero), (GetElementAllowsTranslucent, Element, Zero),
    (GetElementBaseColour, Element, Zero), (SetSelFore, Bool, Colour), (SetSelBack, Bool, Colour), (GetSelAlpha, Zero, Zero),
    (SetSelAlpha, Int(-1, 257), Zero), (GetSelEOLFilled, Zero, Zero), (SetSelEOLFilled, Bool, Zero),
    (GetSelectionLayer, Zero, Zero), (SetSelectionLayer, Int(0, 3), Zero), (GetCaretLineLayer, Zero, Zero),
    (SetCaretLineLayer, Int(0, 3), Zero), (GetCaretLineHighlightSubLine, Zero, Zero), (SetCaretLineHighlightSubLine, Bool, Zero),
    (SetCaretFore, Colour, Zero), (AssignCmdKey, Key, Command), (ClearCmdKey, Key, Zero), (ClearAllCmdKeys, Zero, Zero),
    (SetStylingEx, Length, Text), (StyleSetVisible, Style, Bool), (GetCaretPeriod, Zero, Zero), (SetCaretPeriod, Int(0, 900), Zero),
    (SetWordChars, Zero, Short), (GetWordChars, Zero, Out), (SetCharacterCategoryOptimization, Int(0, 2000), Zero),
    (GetCharacterCategoryOptimization, Zero, Zero), (BeginUndoAction, Zero, Zero), (EndUndoAction, Zero, Zero),
    (GetUndoSequence, Zero, Zero), (GetUndoActions, Zero, Zero), (GetUndoSavePoint, Zero, Zero), (GetUndoDetach, Zero, Zero),
    (GetUndoTentative, Zero, Zero), (GetUndoCurrent, Zero, Zero), (IndicSetStyle, Indicator, Int(0, 23)),
    (IndicGetStyle, Indicator, Zero), (IndicSetFore, Indicator, Colour), (IndicGetFore, Indicator, Zero),
    (IndicSetUnder, Indicator, Bool), (IndicGetUnder, Indicator, Zero), (IndicSetHoverStyle, Indicator, Int(0, 23)),
    (IndicGetHoverStyle, Indicator, Zero), (IndicSetHoverFore, Indicator, Colour), (IndicGetHoverFore, Indicator, Zero),
    (IndicSetFlags, Indicator, Int(0, 1)), (IndicGetFlags, Indicator, Zero),
    // The original draws dots that are narrower for ever
    (IndicSetStrokeWidth, Indicator, Int(50, 300)),
    (IndicGetStrokeWidth, Indicator, Zero), (SetWhitespaceFore, Bool, Colour), (SetWhitespaceBack, Bool, Colour),
    (SetWhitespaceSize, Pixels, Zero), (GetWhitespaceSize, Zero, Zero), (SetLineState, Line, Int(0, 999)),
    (GetLineState, Line, Zero), (GetMaxLineState, Zero, Zero), (GetCaretLineVisible, Zero, Zero), (SetCaretLineVisible, Bool, Zero),
    (GetCaretLineBack, Zero, Zero), (SetCaretLineBack, Colour, Zero), (GetCaretLineFrame, Zero, Zero),
    (SetCaretLineFrame, Pixels, Zero), (StyleSetChangeable, Style, Bool), (SetIndent, Int(0, 12), Zero), (GetIndent, Zero, Zero),
    (SetUseTabs, Bool, Zero), (GetUseTabs, Zero, Zero), (SetLineIndentation, Line, Int(0, 30)), (GetLineIndentation, Line, Zero),
    (GetLineIndentPosition, Line, Zero), (GetColumn, Position, Zero), (CountCharacters, Position, Position),
    (CountCodeUnits, Position, Position), (SetHScrollBar, Bool, Zero), (GetHScrollBar, Zero, Zero),
    (SetIndentationGuides, Int(0, 4), Zero), (GetIndentationGuides, Zero, Zero), (SetHighlightGuide, Int(0, 90), Zero),
    (GetHighlightGuide, Zero, Zero), (GetLineEndPosition, Line, Zero), (GetCodePage, Zero, Zero), (GetCaretFore, Zero, Zero),
    (GetReadOnly, Zero, Zero), (SetCurrentPos, Position, Zero), (SetSelectionStart, Position, Zero),
    (GetSelectionStart, Zero, Zero), (SetSelectionEnd, Position, Zero), (GetSelectionEnd, Zero, Zero),
    (SetEmptySelection, Position, Zero), (SetPrintMagnification, Int(-8, 8), Zero), (GetPrintMagnification, Zero, Zero),
    (SetPrintColourMode, Int(0, 6), Zero), (GetPrintColourMode, Zero, Zero), (FindText, Find, FindText),
    (FindTextFull, Find, FindText), (SetChangeHistory, ChangeHistory, Zero), (GetChangeHistory, Zero, Zero),
    (SetUndoSelectionHistory, Int(0, 3), Zero), (GetUndoSelectionHistory, Zero, Zero), (SetSelectionSerialized, Zero, Serialized),
    (GetSelectionSerialized, Zero, Out), (GetFirstVisibleLine, Zero, Zero), (GetLine, Line, Out), (GetLineCount, Zero, Zero),
    (AllocateLines, Int(0, 900), Zero), (SetMarginLeft, Zero, Pixels), (GetMarginLeft, Zero, Zero), (SetMarginRight, Zero, Pixels),
    (GetMarginRight, Zero, Zero), (GetModify, Zero, Zero), (SetSel, Position, Position), (GetSelText, Zero, Out),
    (GetTextRange, Zero, Range), (GetTextRangeFull, Zero, Range), (HideSelection, Bool, Zero), (GetSelectionHidden, Zero, Zero),
    (PointXFromPosition, Zero, Position), (PointYFromPosition, Zero, Position), (LineFromPosition, Position, Zero),
    (PositionFromLine, Line, Zero), (LineScroll, Int(0, 90), Line), (ScrollVertical, Line, Int(0, 3)), (ScrollCaret, Zero, Zero),
    (ScrollRange, Position, Position), (ReplaceSel, Zero, Text), (SetReadOnly, Bool, Zero), (CanPaste, Zero, Zero),
    (CanUndo, Zero, Zero), (EmptyUndoBuffer, Zero, Zero), (Undo, Zero, Zero), (Cut, Zero, Zero), (Copy, Zero, Zero),
    (Paste, Zero, Zero), (Clear, Zero, Zero), (SetText, Zero, Text), (GetTextLength, Zero, Zero),
    (SetOvertype, Bool, Zero), (GetOvertype, Zero, Zero), (SetCaretWidth, Pixels, Zero), (GetCaretWidth, Zero, Zero),
    (SetTargetStart, Position, Zero), (GetTargetStart, Zero, Zero), (SetTargetStartVirtualSpace, Int(0, 6), Zero),
    (GetTargetStartVirtualSpace, Zero, Zero), (SetTargetEnd, Position, Zero), (GetTargetEnd, Zero, Zero),
    (SetTargetEndVirtualSpace, Int(0, 6), Zero), (GetTargetEndVirtualSpace, Zero, Zero), (SetTargetRange, Position, Position),
    (GetTargetText, Zero, Out), (TargetFromSelection, Zero, Zero), (TargetWholeDocument, Zero, Zero), (ReplaceTarget, Length, Text),
    (ReplaceTargetRE, Length, Text), (ReplaceTargetMinimal, Length, Text), (SearchInTarget, Length, Text),
    (SetSearchFlags, Find, Zero), (GetSearchFlags, Zero, Zero), (VisibleFromDocLine, Line, Zero), (DocLineFromVisible, Line, Zero),
    (WrapCount, Line, Zero), (SetFoldLevel, Line, Level), (GetFoldLevel, Line, Zero), (GetLastChild, Line, Level),
    (GetFoldParent, Line, Zero), (ShowLines, Line, Line), (HideLines, Line, Line), (GetLineVisible, Line, Zero),
    (GetAllLinesVisible, Zero, Zero), (SetFoldExpanded, Line, Bool), (GetFoldExpanded, Line, Zero), (ToggleFold, Line, Zero),
    (ToggleFoldShowText, Line, Text), (FoldDisplayTextSetStyle, Int(0, 3), Zero), (FoldDisplayTextGetStyle, Zero, Zero),
    (SetDefaultFoldDisplayText, Zero, Text), (GetDefaultFoldDisplayText, Zero, Out), (FoldLine, Line, Int(0, 2)),
    (FoldChildren, Line, Int(0, 2)), (ExpandChildren, Line, Level), (FoldAll, Int(0, 2), Zero), (EnsureVisible, Line, Zero),
    (SetAutomaticFold, Int(0, 15), Zero), (GetAutomaticFold, Zero, Zero), (SetFoldFlags, FoldFlags, Zero),
    (EnsureVisibleEnforcePolicy, Line, Zero), (SetTabIndents, Bool, Zero), (GetTabIndents, Zero, Zero),
    (SetBackSpaceUnIndents, Bool, Zero), (GetBackSpaceUnIndents, Zero, Zero), (SetMouseDwellTime, Int(0, 900), Zero),
    (GetMouseDwellTime, Zero, Zero), (WordStartPosition, Position, Bool), (WordEndPosition, Position, Bool),
    (IsRangeWord, Position, Position), (SetIdleStyling, Int(0, 3), Zero), (GetIdleStyling, Zero, Zero),
    (SetWrapMode, Int(0, 4), Zero), (GetWrapMode, Zero, Zero), (SetWrapVisualFlags, Int(0, 7), Zero),
    (GetWrapVisualFlags, Zero, Zero), (SetWrapVisualFlagsLocation, Int(0, 3), Zero), (GetWrapVisualFlagsLocation, Zero, Zero),
    (SetWrapStartIndent, Pixels, Zero), (GetWrapStartIndent, Zero, Zero), (SetWrapIndentMode, Int(0, 4), Zero),
    (GetWrapIndentMode, Zero, Zero), (SetLayoutCache, Int(0, 4), Zero), (GetLayoutCache, Zero, Zero),
    (SetScrollWidth, Pixels, Zero), (GetScrollWidth, Zero, Zero), (SetScrollWidthTracking, Bool, Zero),
    (GetScrollWidthTracking, Zero, Zero), (TextWidth, Int(0, 127), Text), (SetEndAtLastLine, Bool, Zero), (GetEndAtLastLine, Zero, Zero),
    (TextHeight, Line, Zero), (SetVScrollBar, Bool, Zero), (GetVScrollBar, Zero, Zero), (AppendText, Length, Text),
    (GetPhasesDraw, Zero, Zero), (SetPhasesDraw, Int(0, 2), Zero), (SetFontQuality, Int(0, 17), Zero), (GetFontQuality, Zero, Zero),
    (SetFirstVisibleLine, Line, Zero), (SetMultiPaste, Int(0, 1), Zero), (GetMultiPaste, Zero, Zero), (GetTag, Int(0, 10), Out),
    (LinesJoin, Zero, Zero), (LinesSplit, Pixels, Zero), (SetFoldMarginColour, Bool, Colour), (SetFoldMarginHiColour, Bool, Colour),
    (SetAccessibility, Int(0, 1), Zero), (GetAccessibility, Zero, Zero), (LineDown, Zero, Zero), (LineDownExtend, Zero, Zero),
    (LineUp, Zero, Zero), (LineUpExtend, Zero, Zero), (CharLeft, Zero, Zero), (CharLeftExtend, Zero, Zero),
    (CharRight, Zero, Zero), (CharRightExtend, Zero, Zero), (WordLeft, Zero, Zero), (WordLeftExtend, Zero, Zero),
    (WordRight, Zero, Zero), (WordRightExtend, Zero, Zero), (Home, Zero, Zero), (HomeExtend, Zero, Zero),
    (LineEnd, Zero, Zero), (LineEndExtend, Zero, Zero), (DocumentStart, Zero, Zero), (DocumentStartExtend, Zero, Zero),
    (DocumentEnd, Zero, Zero), (DocumentEndExtend, Zero, Zero), (PageUp, Zero, Zero), (PageUpExtend, Zero, Zero),
    (PageDown, Zero, Zero), (PageDownExtend, Zero, Zero), (EditToggleOvertype, Zero, Zero), (Cancel, Zero, Zero),
    (DeleteBack, Zero, Zero), (Tab, Zero, Zero), (LineIndent, Zero, Zero), (BackTab, Zero, Zero), (LineDedent, Zero, Zero),
    (NewLine, Zero, Zero), (FormFeed, Zero, Zero), (VCHome, Zero, Zero), (VCHomeExtend, Zero, Zero), (ZoomIn, Zero, Zero),
    (ZoomOut, Zero, Zero), (DelWordLeft, Zero, Zero), (DelWordRight, Zero, Zero), (DelWordRightEnd, Zero, Zero),
    (LineCut, Zero, Zero), (LineDelete, Zero, Zero), (LineTranspose, Zero, Zero), (LineReverse, Zero, Zero),
    (LineDuplicate, Zero, Zero), (LowerCase, Zero, Zero), (UpperCase, Zero, Zero), (LineScrollDown, Zero, Zero),
    (LineScrollUp, Zero, Zero), (DeleteBackNotLine, Zero, Zero), (HomeDisplay, Zero, Zero), (HomeDisplayExtend, Zero, Zero),
    (LineEndDisplay, Zero, Zero), (LineEndDisplayExtend, Zero, Zero), (HomeWrap, Zero, Zero), (HomeWrapExtend, Zero, Zero),
    (LineEndWrap, Zero, Zero), (LineEndWrapExtend, Zero, Zero), (VCHomeWrap, Zero, Zero), (VCHomeWrapExtend, Zero, Zero),
    (LineCopy, Zero, Zero), (MoveCaretInsideView, Zero, Zero), (LineLength, Line, Zero), (BraceHighlight, Position, Position),
    (BraceHighlightIndicator, Bool, Indicator), (BraceBadLight, Position, Zero), (BraceBadLightIndicator, Bool, Indicator),
    (BraceMatch, Position, Zero), (BraceMatchNext, Position, Position), (GetViewEOL, Zero, Zero), (SetViewEOL, Bool, Zero),
    (SetModEventMask, EventMask, Zero), (GetEdgeColumn, Zero, Zero), (SetEdgeColumn, Int(0, 90), Zero), (GetEdgeMode, Zero, Zero),
    (SetEdgeMode, Int(0, 4), Zero), (GetEdgeColour, Zero, Zero), (SetEdgeColour, Colour, Zero),
    (MultiEdgeAddLine, Int(0, 90), Colour), (MultiEdgeClearAll, Zero, Zero), (GetMultiEdgeColumn, Int(-1, 40), Zero),
    (SearchAnchor, Zero, Zero), (SearchNext, Find, Text), (SearchPrev, Find, Text), (LinesOnScreen, Zero, Zero),
    (SelectionIsRectangle, Zero, Zero), (SetZoom, Int(-8, 8), Zero), (GetZoom, Zero, Zero), (GetDocumentOptions, Zero, Zero),
    (GetModEventMask, Zero, Zero), (SetCommandEvents, Bool, Zero), (GetCommandEvents, Zero, Zero), (SetFocus, Bool, Zero),
    (GetFocus, Zero, Zero), (SetStatus, Int(0, 1001), Zero), (GetStatus, Zero, Zero), (SetMouseDownCaptures, Bool, Zero),
    (GetMouseDownCaptures, Zero, Zero), (SetMouseWheelCaptures, Bool, Zero), (GetMouseWheelCaptures, Zero, Zero),
    (SetCursor, Int(-1, 8), Zero), (GetCursor, Zero, Zero), (SetControlCharSymbol, Int(0, 60), Zero),
    (GetControlCharSymbol, Zero, Zero), (WordPartLeft, Zero, Zero), (WordPartLeftExtend, Zero, Zero), (WordPartRight, Zero, Zero),
    (WordPartRightExtend, Zero, Zero), (SetVisiblePolicy, Int(0, 5), Int(0, 12)), (DelLineLeft, Zero, Zero),
    (DelLineRight, Zero, Zero), (SetXOffset, Pixels, Zero), (GetXOffset, Zero, Zero), (ChooseCaretX, Zero, Zero),
    (SetXCaretPolicy, CaretPolicy, Pixels), (SetYCaretPolicy, CaretPolicy, Int(0, 60)), (SetPrintWrapMode, Int(0, 4), Zero),
    (GetPrintWrapMode, Zero, Zero), (SetHotspotActiveFore, Bool, Colour), (GetHotspotActiveFore, Zero, Zero),
    (SetHotspotActiveBack, Bool, Colour), (GetHotspotActiveBack, Zero, Zero), (SetHotspotActiveUnderline, Bool, Zero),
    (GetHotspotActiveUnderline, Zero, Zero), (SetHotspotSingleLine, Bool, Zero), (GetHotspotSingleLine, Zero, Zero),
    (ParaDown, Zero, Zero), (ParaDownExtend, Zero, Zero), (ParaUp, Zero, Zero), (ParaUpExtend, Zero, Zero),
    (PositionBefore, Position, Zero), (PositionAfter, Position, Zero), (PositionRelative, Position, Int(0, 12)),
    (PositionRelativeCodeUnits, Position, Int(0, 12)), (CopyRange, Position, Position), (CopyText, Length, Text),
    (SetSelectionMode, Int(0, 4), Zero), (ChangeSelectionMode, Int(0, 4), Zero), (GetSelectionMode, Zero, Zero),
    (SetMoveExtendsSelection, Bool, Zero), (GetMoveExtendsSelection, Zero, Zero), (GetLineSelStartPosition, Line, Zero),
    (GetLineSelEndPosition, Line, Zero), (LineDownRectExtend, Zero, Zero), (LineUpRectExtend, Zero, Zero),
    (CharLeftRectExtend, Zero, Zero), (CharRightRectExtend, Zero, Zero), (HomeRectExtend, Zero, Zero),
    (VCHomeRectExtend, Zero, Zero), (LineEndRectExtend, Zero, Zero), (PageUpRectExtend, Zero, Zero),
    (PageDownRectExtend, Zero, Zero), (StutteredPageUp, Zero, Zero), (StutteredPageUpExtend, Zero, Zero),
    (StutteredPageDown, Zero, Zero), (StutteredPageDownExtend, Zero, Zero), (WordLeftEnd, Zero, Zero),
    (WordLeftEndExtend, Zero, Zero), (WordRightEnd, Zero, Zero), (WordRightEndExtend, Zero, Zero),
    (SetWhitespaceChars, Zero, Short), (GetWhitespaceChars, Zero, Out), (SetPunctuationChars, Zero, Short),
    (GetPunctuationChars, Zero, Out), (SetCharsDefault, Zero, Zero), (Allocate, Int(0, 5000), Zero),
    (SetLengthForEncode, Int(0, 5000), Zero), (FindColumn, Line, Int(0, 90)), (GetCaretSticky, Zero, Zero),
    (SetCaretSticky, Int(0, 3), Zero), (ToggleCaretSticky, Zero, Zero), (SetPasteConvertEndings, Bool, Zero),
    (GetPasteConvertEndings, Zero, Zero), (ReplaceRectangular, Length, Text), (SelectionDuplicate, Zero, Zero),
    (SetCaretLineBackAlpha, Int(-1, 257), Zero), (GetCaretLineBackAlpha, Zero, Zero), (SetCaretStyle, CaretStyle, Zero),
    (GetCaretStyle, Zero, Zero), (SetIndicatorCurrent, Int(0, 43), Zero), (GetIndicatorCurrent, Zero, Zero),
    (SetIndicatorValue, Int(0, 12), Zero), (GetIndicatorValue, Zero, Zero), (IndicatorFillRange, Position, Int(0, 12)),
    (IndicatorClearRange, Position, Int(0, 12)), (IndicatorAllOnFor, Position, Zero), (IndicatorValueAt, Indicator, Position),
    (IndicatorStart, Indicator, Position), (IndicatorEnd, Indicator, Position), (SetPositionCache, Int(0, 2000), Zero),
    (GetPositionCache, Zero, Zero), (SetLayoutThreads, Threads, Zero), (GetLayoutThreads, Zero, Zero), (CopyAllowLine, Zero, Zero),
    (CutAllowLine, Zero, Zero), (SetCopySeparator, Zero, Short), (GetCopySeparator, Zero, Out), (GetGapPosition, Zero, Zero),
    (IndicSetAlpha, Indicator, Int(-1, 257)), (IndicGetAlpha, Indicator, Zero), (IndicSetOutlineAlpha, Indicator, Int(-1, 257)),
    (IndicGetOutlineAlpha, Indicator, Zero), (SetExtraAscent, Pixels, Zero), (GetExtraAscent, Zero, Zero),
    (SetExtraDescent, Pixels, Zero), (GetExtraDescent, Zero, Zero), (MarkerSymbolDefined, Marker, Zero),
    (MarginSetText, Line, Text), (MarginGetText, Line, Out), (MarginSetStyle, Line, Style), (MarginGetStyle, Line, Zero),
    (MarginSetStyles, Line, Text), (MarginGetStyles, Line, Out), (MarginTextClearAll, Zero, Zero),
    (MarginSetStyleOffset, Style, Zero), (MarginGetStyleOffset, Zero, Zero), (SetMarginOptions, Int(0, 1), Zero),
    (GetMarginOptions, Zero, Zero), (AnnotationSetText, Line, Text), (AnnotationGetText, Line, Out),
    (AnnotationSetStyle, Line, Style), (AnnotationGetStyle, Line, Zero), (AnnotationSetStyles, Line, Text),
    (AnnotationGetStyles, Line, Out), (AnnotationGetLines, Line, Zero), (AnnotationClearAll, Zero, Zero),
    (AnnotationSetVisible, Int(0, 4), Zero), (AnnotationGetVisible, Zero, Zero), (AnnotationSetStyleOffset, Style, Zero),
    (AnnotationGetStyleOffset, Zero, Zero), (ReleaseAllExtendedStyles, Zero, Zero), (AllocateExtendedStyles, Int(0, 8), Zero),
    (CharPositionFromPoint, Pixels, Pixels), (CharPositionFromPointClose, Pixels, Pixels), (SetMouseSelectionRectangularSwitch, Bool, Zero),
    (GetMouseSelectionRectangularSwitch, Zero, Zero), (SetMultipleSelection, Bool, Zero), (GetMultipleSelection, Zero, Zero),
    (SetAdditionalSelectionTyping, Bool, Zero), (GetAdditionalSelectionTyping, Zero, Zero), (SetAdditionalCaretsBlink, Bool, Zero),
    (GetAdditionalCaretsBlink, Zero, Zero), (SetAdditionalCaretsVisible, Bool, Zero), (GetAdditionalCaretsVisible, Zero, Zero),
    (GetSelections, Zero, Zero), (GetSelectionEmpty, Zero, Zero), (ClearSelections, Zero, Zero), (SetSelection, Position, Position),
    (AddSelection, Position, Position), (SelectionFromPoint, Pixels, Pixels), (DropSelectionN, Selection, Zero),
    (SetMainSelection, MainSelection, Zero), (GetMainSelection, Zero, Zero), (SetSelectionNCaret, Selection, Position),
    (GetSelectionNCaret, Selection, Zero), (SetSelectionNAnchor, Selection, Position), (GetSelectionNAnchor, Selection, Zero),
    (SetSelectionNCaretVirtualSpace, Selection, Int(0, 6)), (GetSelectionNCaretVirtualSpace, Selection, Zero),
    (SetSelectionNAnchorVirtualSpace, Selection, Int(0, 6)), (GetSelectionNAnchorVirtualSpace, Selection, Zero),
    (SetSelectionNStart, Selection, Position), (GetSelectionNStart, Selection, Zero), (GetSelectionNStartVirtualSpace, Selection, Zero),
    (SetSelectionNEnd, Selection, Position), (GetSelectionNEndVirtualSpace, Selection, Zero), (GetSelectionNEnd, Selection, Zero),
    (SetRectangularSelectionCaret, Position, Zero), (GetRectangularSelectionCaret, Zero, Zero),
    (SetRectangularSelectionAnchor, Position, Zero), (GetRectangularSelectionAnchor, Zero, Zero),
    (SetRectangularSelectionCaretVirtualSpace, Int(0, 6), Zero), (GetRectangularSelectionCaretVirtualSpace, Zero, Zero),
    (SetRectangularSelectionAnchorVirtualSpace, Int(0, 6), Zero), (GetRectangularSelectionAnchorVirtualSpace, Zero, Zero),
    (SetVirtualSpaceOptions, Int(0, 7), Zero), (GetVirtualSpaceOptions, Zero, Zero), (SetAdditionalSelFore, Colour, Zero),
    (SetAdditionalSelBack, Colour, Zero), (SetAdditionalSelAlpha, Int(-1, 257), Zero), (GetAdditionalSelAlpha, Zero, Zero),
    (SetAdditionalCaretFore, Colour, Zero), (GetAdditionalCaretFore, Zero, Zero), (RotateSelection, Zero, Zero),
    (SwapMainAnchorCaret, Zero, Zero), (MultipleSelectAddNext, Zero, Zero), (MultipleSelectAddEach, Zero, Zero),
    (ChangeLexerState, Position, Position), (ContractedFoldNext, Line, Zero), (VerticalCentreCaret, Zero, Zero),
    (MoveSelectedLinesUp, Zero, Zero), (MoveSelectedLinesDown, Zero, Zero), (SetIdentifier, Int(0, 99), Zero),
    (GetIdentifier, Zero, Zero), (RGBAImageSetWidth, Int(1, 9), Zero), (RGBAImageSetHeight, Int(1, 9), Zero),
    (RGBAImageSetScale, Int(50, 200), Zero), (ScrollToStart, Zero, Zero), (ScrollToEnd, Zero, Zero),
    (SetTechnology, Int(0, 2), Zero), (GetTechnology, Zero, Zero), (VCHomeDisplay, Zero, Zero), (VCHomeDisplayExtend, Zero, Zero),
    (GetCaretLineVisibleAlways, Zero, Zero), (SetCaretLineVisibleAlways, Bool, Zero), (SetLineEndTypesAllowed, Int(0, 2), Zero),
    (GetLineEndTypesAllowed, Zero, Zero), (GetLineEndTypesActive, Zero, Zero), (SetRepresentation, Character, Replacement),
    (GetRepresentation, Character, Out), (ClearRepresentation, Character, Zero), (ClearAllRepresentations, Zero, Zero),
    (SetRepresentationAppearance, Character, Int(0, 3)), (GetRepresentationAppearance, Character, Zero),
    (SetRepresentationColour, Character, ColourAlpha), (GetRepresentationColour, Character, Zero), (EOLAnnotationSetText, Line, Text),
    (EOLAnnotationGetText, Line, Out), (EOLAnnotationSetStyle, Line, Style), (EOLAnnotationGetStyle, Line, Zero),
    (EOLAnnotationClearAll, Zero, Zero), (EOLAnnotationSetVisible, Eol, Zero), (EOLAnnotationGetVisible, Zero, Zero),
    (EOLAnnotationSetStyleOffset, Style, Zero), (EOLAnnotationGetStyleOffset, Zero, Zero), (SupportsFeature, Int(0, 8), Zero),
    (GetLineCharacterIndex, Zero, Zero), (AllocateLineCharacterIndex, Int(0, 3), Zero), (ReleaseLineCharacterIndex, Int(0, 3), Zero),
    (LineFromIndexPosition, Position, Int(0, 3)), (IndexPositionFromLine, Line, Int(0, 3)), (GetDragDropEnabled, Zero, Zero),
    (SetDragDropEnabled, Bool, Zero), (StartRecord, Zero, Zero), (StopRecord, Zero, Zero), (GetBidirectional, Zero, Zero),
    (SetBidirectional, Int(0, 2), Zero),
];

/// Messages sent by functions of their own.
const SPECIAL: &[Message] = &[
    Message::GetDocPointer,
    Message::SetDocPointer,
    Message::CreateDocument,
    Message::CreateLoader,
    Message::AddRefDocument,
    Message::ReleaseDocument,
    Message::GetCharacterPointer,
    Message::GetRangePointer,
    Message::MarkerDefineRGBAImage,
    Message::GetText,
    Message::GetCurLine,
    Message::FormatRange,
    Message::FormatRangeFull,
    Message::SetUndoCollection,
    Message::GetUndoActionType,
    Message::GetUndoActionPosition,
    Message::GetUndoActionText,
    Message::SetUndoSavePoint,
    Message::SetUndoDetach,
    Message::SetUndoTentative,
    Message::SetUndoCurrent,
    Message::PushUndoActionType,
    Message::ChangeLastUndoActionText,
    Message::AddUndoAction,
];

/// The messages that are commands, for keys and for macros. The port's `is_key_command`
/// is private and this list is the original's.
#[rustfmt::skip]
const COMMANDS: &[Message] = &[
    Message::LineDown, Message::LineDownExtend, Message::ParaDown, Message::ParaDownExtend, Message::LineUp, Message::LineUpExtend, Message::ParaUp,
    Message::ParaUpExtend, Message::CharLeft, Message::CharLeftExtend, Message::CharRight, Message::CharRightExtend, Message::WordLeft, Message::WordLeftExtend,
    Message::WordRight, Message::WordRightExtend, Message::WordLeftEnd, Message::WordLeftEndExtend, Message::WordRightEnd, Message::WordRightEndExtend, Message::Home,
    Message::HomeExtend, Message::LineEnd, Message::LineEndExtend, Message::HomeWrap, Message::HomeWrapExtend, Message::LineEndWrap, Message::LineEndWrapExtend,
    Message::DocumentStart, Message::DocumentStartExtend, Message::DocumentEnd, Message::DocumentEndExtend, Message::ScrollToStart, Message::ScrollToEnd,
    Message::StutteredPageUp, Message::StutteredPageUpExtend, Message::StutteredPageDown, Message::StutteredPageDownExtend, Message::PageUp, Message::PageUpExtend,
    Message::PageDown, Message::PageDownExtend, Message::EditToggleOvertype, Message::Cancel, Message::DeleteBack, Message::Tab, Message::LineIndent, Message::BackTab,
    Message::LineDedent, Message::NewLine, Message::FormFeed, Message::VCHome, Message::VCHomeExtend, Message::VCHomeWrap, Message::VCHomeWrapExtend,
    Message::VCHomeDisplay, Message::VCHomeDisplayExtend, Message::ZoomIn, Message::ZoomOut, Message::DelWordLeft, Message::DelWordRight, Message::DelWordRightEnd,
    Message::DelLineLeft, Message::DelLineRight, Message::LineCopy, Message::LineCut, Message::LineDelete, Message::LineTranspose, Message::LineReverse,
    Message::LineDuplicate, Message::LowerCase, Message::UpperCase, Message::LineScrollDown, Message::LineScrollUp, Message::WordPartLeft, Message::WordPartLeftExtend,
    Message::WordPartRight, Message::WordPartRightExtend, Message::DeleteBackNotLine, Message::HomeDisplay, Message::HomeDisplayExtend, Message::LineEndDisplay,
    Message::LineEndDisplayExtend, Message::LineDownRectExtend, Message::LineUpRectExtend, Message::CharLeftRectExtend, Message::CharRightRectExtend,
    Message::HomeRectExtend, Message::VCHomeRectExtend, Message::LineEndRectExtend, Message::PageUpRectExtend, Message::PageDownRectExtend, Message::SelectionDuplicate,
];

/// Messages that are no commands and change the selection or how many ranges it has.
const SELECTING: &[Message] = &[
    Message::SelectAll,
    Message::GotoLine,
    Message::GotoPos,
    Message::SetAnchor,
    Message::SetCurrentPos,
    Message::SetSelectionStart,
    Message::SetSelectionEnd,
    Message::SetEmptySelection,
    Message::SetSel,
    Message::SetSelectionSerialized,
    Message::SetSelectionMode,
    Message::ChangeSelectionMode,
    Message::ClearSelections,
    Message::SetSelection,
    Message::AddSelection,
    Message::DropSelectionN,
    Message::SetMainSelection,
    Message::SetRectangularSelectionCaret,
    Message::SetRectangularSelectionAnchor,
    Message::SetRectangularSelectionCaretVirtualSpace,
    Message::SetRectangularSelectionAnchorVirtualSpace,
    Message::RotateSelection,
    Message::SwapMainAnchorCaret,
    Message::MultipleSelectAddNext,
    Message::MultipleSelectAddEach,
    Message::SetSelectionNCaret,
    Message::SetSelectionNAnchor,
    Message::SetSelectionNCaretVirtualSpace,
    Message::SetSelectionNAnchorVirtualSpace,
    Message::SetSelectionNStart,
    Message::SetSelectionNEnd,
    Message::MoveCaretInsideView,
];

/// Messages that are no commands and change the text or its history.
const EDITING: &[Message] = &[
    Message::AddText,
    Message::AddStyledText,
    Message::InsertText,
    Message::ClearAll,
    Message::DeleteRange,
    Message::Redo,
    Message::Undo,
    Message::Cut,
    Message::Paste,
    Message::Clear,
    Message::SetText,
    Message::ReplaceSel,
    Message::ReplaceTarget,
    Message::ReplaceTargetRE,
    Message::ReplaceTargetMinimal,
    Message::AppendText,
    Message::ReplaceRectangular,
    Message::CutAllowLine,
    Message::LinesJoin,
    Message::LinesSplit,
    Message::ConvertEOLs,
    Message::SetLineIndentation,
    Message::EmptyUndoBuffer,
    Message::SetLineEndTypesAllowed,
    Message::SetCodePage,
    Message::MoveSelectedLinesUp,
    Message::MoveSelectedLinesDown,
    Message::BeginUndoAction,
    Message::EndUndoAction,
    Message::SetChangeHistory,
    Message::ClearDocumentStyle,
];

/// Messages that apply a setting and are worth more than the others as a start.
const SETTINGS: &[Message] = &[
    Message::SetWrapMode,
    Message::SetMultipleSelection,
    Message::SetAdditionalSelectionTyping,
    Message::SetVirtualSpaceOptions,
    Message::SetMultiPaste,
    Message::SetIdleStyling,
    Message::SetPhasesDraw,
    Message::SetBufferedDraw,
    Message::SetLayoutCache,
    Message::SetMarginWidthN,
    Message::SetMarginTypeN,
    Message::SetMarginSensitiveN,
    Message::SetMarginMaskN,
    Message::SetMarginOptions,
    Message::SetCaretSticky,
    Message::SetXCaretPolicy,
    Message::SetYCaretPolicy,
    Message::SetVisiblePolicy,
    Message::SetAutomaticFold,
    Message::SetFoldFlags,
    Message::FoldDisplayTextSetStyle,
    Message::SetDefaultFoldDisplayText,
    Message::SetEndAtLastLine,
    Message::SetScrollWidthTracking,
    Message::SetMouseDwellTime,
    Message::AnnotationSetVisible,
    Message::EOLAnnotationSetVisible,
    Message::SetChangeHistory,
    Message::SetUndoSelectionHistory,
    Message::SetMouseSelectionRectangularSwitch,
    Message::SetWrapVisualFlags,
    Message::SetWrapIndentMode,
    Message::SetWrapStartIndent,
    Message::SetIndentationGuides,
    Message::SetViewWS,
    Message::SetViewEOL,
    Message::SetSelectionLayer,
    Message::SetCaretLineVisible,
    Message::SetCaretLineHighlightSubLine,
    Message::SetCaretStyle,
    Message::StyleSetChangeable,
    Message::StyleSetVisible,
    Message::StyleSetHotSpot,
    Message::StyleSetSize,
    Message::StyleSetCase,
    Message::SetEdgeMode,
    Message::SetTabWidth,
    Message::SetIndent,
    Message::SetUseTabs,
    Message::SetLineEndTypesAllowed,
    Message::SetCopySeparator,
    Message::SetZoom,
    Message::StartRecord,
    Message::SetCommandEvents,
    Message::SetModEventMask,
    Message::SetLayoutThreads,
];

/// Messages that make something in the text to look at.
const DECORATING: &[Message] = &[
    Message::SetFoldLevel,
    Message::FoldLine,
    Message::FoldAll,
    Message::FoldChildren,
    Message::ToggleFold,
    Message::ToggleFoldShowText,
    Message::HideLines,
    Message::ShowLines,
    Message::EnsureVisible,
    Message::EnsureVisibleEnforcePolicy,
    Message::AnnotationSetText,
    Message::AnnotationSetStyle,
    Message::EOLAnnotationSetText,
    Message::MarginSetText,
    Message::MarkerAdd,
    Message::MarkerAddSet,
    Message::MarkerDefine,
    Message::IndicatorFillRange,
    Message::SetIndicatorCurrent,
    Message::IndicSetStyle,
    Message::SetLineState,
    Message::BraceHighlight,
    Message::BraceBadLight,
    Message::SetStyling,
    Message::StartStyling,
    Message::AddTabStop,
    Message::SetReadOnly,
    Message::SetFocus,
    Message::SetLineIndentation,
    Message::ScrollRange,
    Message::SetFirstVisibleLine,
    Message::LineScroll,
    Message::ScrollCaret,
    Message::SetTargetRange,
    Message::TargetFromSelection,
    Message::SearchInTarget,
    Message::SearchNext,
    Message::SearchPrev,
    Message::SearchAnchor,
];

/// Messages that accept positions and lines outside the text.
const OUTSIDE: &[Message] = &[
    Message::GetCharAt,
    Message::GetStyleAt,
    Message::SetSel,
    Message::GotoPos,
    Message::GotoLine,
    Message::SetCurrentPos,
    Message::SetAnchor,
    Message::PositionBefore,
    Message::PositionAfter,
    Message::LineFromPosition,
    Message::PositionFromLine,
    Message::PointXFromPosition,
    Message::PointYFromPosition,
    Message::DeleteRange,
    Message::GetLineEndPosition,
    Message::LineLength,
    Message::GetLine,
    Message::MarkerGet,
    Message::MarkerAdd,
    Message::MarkerNext,
    Message::GetFoldLevel,
    Message::GetLineVisible,
    Message::VisibleFromDocLine,
    Message::DocLineFromVisible,
    Message::EnsureVisible,
    Message::GetLineIndentation,
    Message::SetFirstVisibleLine,
    Message::SetSelection,
    Message::AddSelection,
];

// ---------------------------------------------------------------- scenarios

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Plan {
    /// Every message with the same probability.
    Messages,
    /// Typing, clicking, folding and painting with many settings.
    Work,
}

#[derive(Debug, Clone)]
pub(super) struct Config {
    seed: u64,
    plan: Plan,
    code_page: i32,
    pub(super) clock_step: f64,
    pub(super) features: u32,
    /// Lays out with several threads, so measuring is not logged.
    pub(super) threads: bool,
    pub(super) several_fonts: bool,
    pub(super) divisions: i32,
    /// How often, of a hundred calls, the application sends something back.
    reentrancy: usize,
    /// Whether the platform has idle time to give.
    idle: bool,
    second_view: bool,
    /// Whether styling sets fold levels too.
    folding: bool,
    /// The editors are `ScintillaBase`s.
    pub(super) popups: bool,
}

impl Config {
    fn new(seed: u64, plan: Plan, reentrant: bool) -> Self {
        let mut rng = Rng::new(seed ^ 0x5bd1_e995);
        Self {
            seed,
            plan,
            code_page: [65001, 65001, 65001, 932, 949, 0][rng.below(6)],
            clock_step: [1.0e-7, 1.0e-6, 1.0e-4, 0.002][rng.below(4)],
            features: if rng.chance(70) { u32::MAX } else { rng.next() as u32 },
            threads: rng.chance(10),
            several_fonts: rng.chance(30),
            divisions: [1, 1, 2][rng.below(3)],
            reentrancy: if reentrant { [2, 8, 25][rng.below(3)] } else { 0 },
            idle: rng.chance(60),
            second_view: rng.chance(30),
            folding: rng.chance(50),
            popups: false,
        }
    }
}

/// Drives the editors of one side.
pub(super) struct Application {
    side: Box<dyn Side>,
    config: Config,
    rng: RefCell<Rng>,
    /// Messages this scenario sends more often than others.
    favourites: RefCell<Vec<&'static Row>>,
    /// How deep in calls from the editor it is, and how much it may still send back.
    depth: Cell<u32>,
    budget: Cell<u32>,
    /// In an operation that may paste a rectangle, padding lines until they are as wide as
    /// where it starts, or convert line ends. What prevents that keeps the original busy
    /// for ever.
    padding: Cell<bool>,
    /// Whether a fold block may be highlighted.
    highlights: Cell<bool>,
    /// What a script sends when it is called with this next.
    next_answer: Cell<Option<(Call, Message, usize, isize)>>,
    /// Whether a call is being answered that is not between operations.
    disturbs: Cell<bool>,
    /// Whether the call being answered asks what to insert.
    checks_insertion: Cell<bool>,
    /// How many notifications that ask for styles are being answered.
    styling: Cell<u32>,
    /// How long the document was at the last click.
    clicked_length: Cell<i64>,
    capture: [Cell<bool>; 2],
    /// A bit for each reason whose timer runs.
    tickers: [Cell<u32>; 2],
    time: Cell<i64>,
    /// Of the window.
    width: Cell<i64>,
    pressed: Cell<bool>,
    /// The documents it has references to.
    documents: RefCell<Vec<(isize, u32)>>,
    sent: RefCell<BTreeMap<i32, u64>>,
    called: RefCell<BTreeMap<(Call, i32), u64>>,
    sent_back: RefCell<BTreeMap<(Call, i32), u64>>,
    trace: RefCell<Vec<String>>,
    loud: bool,
}

/// Keeps what a message points to at its place until it returned.
#[derive(Default)]
struct Keep(Vec<Box<[u64]>>);

impl Keep {
    /// A buffer with these bytes and then zeros.
    fn bytes(&mut self, bytes: &[u8]) -> isize {
        let mut words = vec![0_u64; bytes.len() / 8 + 2].into_boxed_slice();
        // SAFETY: there is room for the bytes.
        unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), words.as_mut_ptr().cast(), bytes.len()) };
        self.0.push(words);
        self.0.last_mut().map_or(0, |words| words.as_mut_ptr() as isize)
    }
    /// A buffer filled with something that is noticed when it is not written.
    fn buffer(&mut self, size: usize) -> isize {
        self.bytes(&vec![0xA5; size])
    }
    fn structure<T>(&mut self, value: T) -> isize {
        // SAFETY: plain structures without padding that matters, read as bytes.
        let bytes = unsafe { std::slice::from_raw_parts(ptr::from_ref(&value).cast::<u8>(), size_of::<T>()) };
        self.bytes(bytes)
    }
}

impl Application {
    fn new(side: Box<dyn Side>, config: &Config, loud: bool) -> Rc<Self> {
        Rc::new(Self {
            side,
            config: config.clone(),
            rng: RefCell::new(Rng::new(config.seed)),
            favourites: RefCell::default(),
            depth: Cell::new(0),
            budget: Cell::new(0),
            padding: Cell::new(false),
            highlights: Cell::new(false),
            next_answer: Cell::new(None),
            disturbs: Cell::new(false),
            checks_insertion: Cell::new(false),
            styling: Cell::new(0),
            clicked_length: Cell::new(0),
            capture: Default::default(),
            tickers: Default::default(),
            time: Cell::new(1000),
            width: Cell::new(300),
            pressed: Cell::new(false),
            documents: RefCell::default(),
            sent: RefCell::default(),
            called: RefCell::default(),
            sent_back: RefCell::default(),
            trace: RefCell::default(),
            loud,
        })
    }

    fn below(&self, n: usize) -> usize {
        self.rng.borrow_mut().below(n)
    }
    fn chance(&self, percent: usize) -> bool {
        self.rng.borrow_mut().chance(percent)
    }
    fn range(&self, low: i64, high: i64) -> i64 {
        self.rng.borrow_mut().range(low, high)
    }
    fn pick<T: Copy>(&self, values: &[T]) -> T {
        values[self.below(values.len())]
    }

    fn log(&self, value: i64) {
        self.side.log(value as f64);
    }
    fn log_bytes(&self, bytes: &[u8]) {
        self.log(bytes.len() as i64);
        bytes.iter().for_each(|&byte| self.log(byte.into()));
    }

    fn note(&self, what: String) {
        let what = format!("{}{what}", "    ".repeat(self.depth.get() as usize));
        if self.loud {
            eprintln!("{what}");
        }
        let mut trace = self.trace.borrow_mut();
        trace.push(what);
        if trace.len() > 400 {
            trace.drain(..200);
        }
    }

    /// Sends a message and logs its result.
    fn send(&self, editor: usize, message: Message, w: usize, l: isize) -> isize {
        let result = self.send_quietly(editor, message, w, l);
        self.log(result as i64);
        result
    }

    /// For results that are addresses.
    fn send_quietly(&self, editor: usize, message: Message, w: usize, l: isize) -> isize {
        *self.sent.borrow_mut().entry(message.0).or_default() += 1;
        if message == Message::MarkerEnableHighlight {
            self.highlights.set(self.highlights.get() || w != 0);
        }
        self.side.send(editor, message, w, l)
    }

    fn ask(&self, editor: usize, message: Message) -> i64 {
        self.side.send(editor, message, 0, 0) as i64
    }

    fn operate(&self, editor: usize, op: Op, ints: [i64; 4], reals: [f64; 4], text: &[u8]) -> i64 {
        if matches!(op, Op::Key | Op::Character | Op::Compose | Op::PasteShape | Op::Drop | Op::DragPosition) {
            self.settle(editor);
        }
        self.note(format!("[{editor}] {op:?} {ints:?} {reals:?} {:?}", String::from_utf8_lossy(text)));
        let result = self.side.operate(editor, op, ints, reals, text);
        self.log(result);
        result
    }

    // ------------------------------------------------------------ values

    /// Some characters of the scenario's encoding.
    fn text(&self, pieces: usize) -> Vec<u8> {
        const ASCII: &[&[u8]] = &[
            b"a", b"b", b"xyz", b"Word", b"two words", b" ", b"  ", b"\t", b"\t\t", b"\r\n", b"\n", b"\r", b"0", b"12.5", b"(", b")", b"{[", b"]}", b"<", b">", b"_", b"->", b"aWordPart", b"HTMLParser",
            b";", b"=", b"\x01", b"\x7f",
        ];
        const UTF8: &[&str] = &["é", "ß", "한", "글자", "漢字", "😀", "e\u{301}", "\u{2028}", "\u{85}", "İ", "\u{feff}", "ﬁ"];
        const INVALID: &[&[u8]] = &[b"\x80", b"\xc3", b"\xe2\x82", b"\xff"];
        const JAPANESE: &[&[u8]] = &[b"\x83\x41", b"\x83\x42\x83\x43", b"\x82\xa0", b"\xb1", b"\x81\x40", b"\x88\x9f"];
        const KOREAN: &[&[u8]] = &[b"\xb0\xa1", b"\xc7\xd1\xb1\xdb", b"\xa4\xa1", b"\xca\xa1"];
        const LATIN: &[&[u8]] = &[b"\xe9", b"\xdf", b"\xc0", b"\xff"];
        let mut text = Vec::new();
        for _ in 0..self.below(pieces) + 1 {
            let piece: &[u8] = if self.chance(70) {
                self.pick(ASCII)
            } else {
                match self.config.code_page {
                    65001 if self.chance(8) => self.pick(INVALID),
                    65001 => self.pick(UTF8).as_bytes(),
                    932 => self.pick(JAPANESE),
                    949 | 936 | 950 | 1361 => self.pick(KOREAN),
                    _ => self.pick(LATIN),
                }
            };
            text.extend_from_slice(piece);
        }
        text
    }

    /// Lines to start with.
    fn document_text(&self) -> Vec<u8> {
        let mut text = Vec::new();
        for _ in 0..self.below(40) {
            for _ in 0..self.below(4) {
                text.push(self.pick(b"\t  "));
            }
            let pieces = self.pick(&[1, 3, 8, 30]);
            text.extend(self.text(pieces).into_iter().filter(|byte| !matches!(byte, b'\r' | b'\n')));
            text.extend_from_slice(self.pick(&[b"\r\n" as &[u8], b"\r\n", b"\n", b"\r"]));
        }
        text.extend(self.text(3));
        text
    }

    fn position(&self, editor: usize, outside: bool) -> i64 {
        let length = self.ask(editor, Message::GetLength);
        if outside && self.chance(8) {
            return self.pick(&[-1, -3, length + 1, length + 20]);
        }
        match self.below(8) {
            0 => 0,
            1 => length,
            2 => self.ask(editor, Message::GetCurrentPos).clamp(0, length),
            3 => (self.ask(editor, Message::GetCurrentPos) + self.range(-8, 8)).clamp(0, length),
            _ => self.range(0, length),
        }
    }

    fn line(&self, editor: usize, outside: bool) -> i64 {
        let lines = self.ask(editor, Message::GetLineCount);
        if outside && self.chance(8) {
            return self.pick(&[-1, lines, lines + 5]);
        }
        self.range(0, lines - 1)
    }

    /// A value for a kind that is not text.
    fn value(&self, editor: usize, row: &Row, kind: Kind) -> i64 {
        let outside = OUTSIDE.contains(&row.message);
        match kind {
            Zero => 0,
            Bool => self.range(0, 1),
            Int(low, high) => self.range(low, high),
            Position => self.position(editor, outside),
            Line => self.line(editor, outside),
            Colour => self.range(0, 0xff_ffff),
            ColourAlpha => i64::from(self.rng.borrow_mut().next() as u32 as i32),
            Style => self.pick(&[0, 1, 2, 3, 4, 5, 6, 7, 32, 33, 34, 35, 36, 37, 38, 39, 40, 270]),
            Marker => self.range(0, 33),
            Margin => self.range(0, 7),
            Indicator => self.range(0, 45),
            MainSelection => self.range(0, self.ask(editor, Message::GetSelections) - 1),
            Selection => {
                let count = self.ask(editor, Message::GetSelections);
                if row.name.starts_with("Get") { self.range(0, count - 1) } else { self.range(0, count) }
            }
            Element => self.pick(&[0, 10, 11, 12, 13, 14, 15, 16, 17, 18, 40, 41, 50, 60, 61, 70, 71, 80, 81, 82, 90]),
            Symbol => self.pick(&[0, 1, 2, 5, 9, 10, 12, 13, 14, 15, 20, 22, 23, 27, 28, 29, 30, 31, 33, 10065]),
            Mask => self.pick(&[0, 1, 2, 0x10, 0xff, 0x1ff_ffff, 0xfe00_0000, -1]),
            Find => self.pick(&[0, 2, 4, 6, 0x100000, 0x200000, 0x600000, 0x200004]),
            ChangeHistory => self.pick(&[0, 1, 3, 5, 7]),
            Level => 0x400 + self.range(0, 4) + self.pick(&[0, 0, 0x2000, 0x2000, 0x1000, 0x3000]),
            FoldFlags => self.pick(&[0, 2, 4, 8, 16, 0x40, 0x80, 0x1a]),
            EventMask => self.pick(&[0x7f_ffff, 0x7f_ffff, 0x7f_ffff, 0x7f_ffff, 0, 0x3, 0x1c00]),
            CaretPolicy => self.pick(&[0, 1, 4, 5, 8, 9, 13, 16, 17, 21, 29]),
            CaretStyle => self.pick(&[0, 1, 2, 16, 18, 32, 256, 258, 999]),
            Eol => self.pick(&[0, 1, 2, 0x100, 0x111, 0x122]),
            CodePage => i64::from(self.config.code_page),
            Pixels => self.pick(&[0, 1, 5, 20, 33, 60, 100, 150, 250, 299, 400, -10]),
            Key => self.key() | (self.modifiers() << 16),
            Command => loop {
                let command = self.pick(COMMANDS);
                if !matches!(command, Message::ParaUp | Message::ParaUpExtend | Message::ParaDown | Message::ParaDownExtend) {
                    break command.0.into();
                }
            },
            Threads => if self.config.threads { self.range(0, 4) } else { 1 },
            _ => self.base_value(editor, kind),
        }
    }

    fn key(&self) -> i64 {
        self.pick(&[300, 301, 302, 303, 304, 305, 306, 307, 308, 309, 7, 8, 9, 13, 310, 311, 312, 65, 67, 68, 76, 84, 85, 86, 88, 89, 90, 91, 92, 93, 47])
    }

    fn modifiers(&self) -> i64 {
        self.pick(&[0, 0, 0, 1, 1, 2, 3, 4, 5, 6])
    }

    /// Text for a kind that is text.
    fn text_of(&self, editor: usize, kind: Kind) -> Option<Vec<u8>> {
        Some(match kind {
            Text => {
                let pieces = self.pick(&[1, 1, 2, 4, 9]);
                let mut text = self.text(pieces);
                if self.chance(6) {
                    text.clear();
                }
                text
            }
            Cells => self.text(3).into_iter().flat_map(|byte| [byte, byte % 8]).collect(),
            Character => self.pick(&[b"\x01" as &[u8], b"\t", b"\r\n", b"a", b"\xc3\xa9", b"\x7f", b"", b"\r", b"\n"]).to_vec(),
            Short => self.pick(&[b"" as &[u8], b"abc", b"_$", b"\t ", b"AZ09", b"...", b"\xc2\xb7"]).to_vec(),
            Replacement => self.pick(&[b"x" as &[u8], b"abc", b"_$", b"\t ", b"AZ09", b"...", b"\xc2\xb7"]).to_vec(),
            Font => {
                if self.config.several_fonts {
                    self.pick(&[b"Verdana" as &[u8], b"Mono Sans", b"Segoe UI"]).to_vec()
                } else {
                    b"Verdana".to_vec()
                }
            }
            Locale => self.pick(&[b"en-us" as &[u8], b"ko-kr"]).to_vec(),
            Serialized => {
                let mut text = self.pick(&["", "", "R", "T", "L"]).to_owned();
                if text.is_empty() && self.chance(30) {
                    text = format!("{}#", self.below(3));
                }
                for i in 0..self.below(3) + 1 {
                    if i > 0 {
                        text.push(',');
                    }
                    text += &format!("{}", self.below(60));
                    if self.chance(20) {
                        text += &format!("v{}", self.below(4));
                    }
                    if self.chance(70) {
                        text += &format!("-{}", self.below(60));
                    }
                }
                text.into_bytes()
            }
            Pixmap => self.pick(&[
                b"/* XPM */\nstatic char * image[] = {\n\"4 3 2 1\",\n\"  c None\",\n\". c #FF8000\",\n\"....\",\n\". .\",\n\"....\"};\n" as &[u8],
                b"/* XPM */\nstatic char * image[] = {\n\"9 20 1 1\",\n\"x c #102030\"",
            ]).to_vec(),
            _ => return self.base_text(editor, kind),
        })
    }

    // ------------------------------------------------------------ messages

    /// Whether the original survives the message.
    fn allowed(&self, editor: usize, message: Message) -> bool {
        if EDITING.contains(&message) || COMMANDS.contains(&message) {
            self.settle(editor);
        }
        match message {
            // Never find a word before a position behind the end of a DBCS document.
            Message::WordLeft
            | Message::WordLeftExtend
            | Message::WordLeftEnd
            | Message::WordLeftEndExtend
            | Message::WordPartLeft
            | Message::WordPartLeftExtend
            | Message::DelWordLeft
            | Message::MultipleSelectAddNext
                if !self.carets_in_document(editor) =>
            {
                false
            }
            // Never finishes converting the line ends of a document that cannot change.
            Message::ConvertEOLs => self.ask(editor, Message::GetReadOnly) == 0,
            // Never stops when there is no visible line before, and in either direction when
            // the mode of the selection keeps the caret in a hidden line.
            Message::ParaUp | Message::ParaUpExtend | Message::ParaDown | Message::ParaDownExtend => {
                let up = matches!(message, Message::ParaUp | Message::ParaUpExtend);
                self.ask(editor, Message::GetAllLinesVisible) != 0
                    || self.ask(editor, Message::GetSelectionMode) == 0 && (!up || self.ask(editor, Message::GetLineVisible) != 0)
            }
            // Splits line ends that do not fit for ever.
            Message::LinesSplit => self.ask(editor, Message::GetViewEOL) == 0,
            // Adds the same range for ever when it is empty or searches backwards.
            Message::MultipleSelectAddEach => {
                self.carets_in_document(editor)
                    && self.ask(editor, Message::GetTargetStart) <= self.ask(editor, Message::GetTargetEnd)
                    && self.ask(editor, Message::GetSearchFlags) & 0x20_0000 == 0 && {
                        let main = self.ask(editor, Message::GetMainSelection) as usize;
                        let [caret, anchor] = [Message::GetSelectionNCaret, Message::GetSelectionNAnchor].map(|end| self.side.send(editor, end, main, 0));
                        caret != anchor
                    }
            }
            Message::Paste | Message::ReplaceRectangular => self.allows_padding(editor, self.ask(editor, Message::GetSelectionStart)),
            _ => self.base_allowed(editor, message),
        }
    }

    fn carets_in_document(&self, editor: usize) -> bool {
        let length = self.ask(editor, Message::GetLength);
        matches!(self.ask(editor, Message::GetCodePage), 0 | 65001)
            || (0..self.ask(editor, Message::GetSelections)).all(|n| self.side.send(editor, Message::GetSelectionNCaret, n as usize, 0) as i64 <= length)
    }

    /// Whether a rectangle can be pasted at a position: lines that wrap before it can not
    /// be padded.
    fn allows_padding(&self, editor: usize, position: i64) -> bool {
        let margins: i64 = (0..self.ask(editor, Message::GetMargins)).map(|margin| self.side.send(editor, Message::GetMarginWidthN, margin as usize, 0) as i64).sum();
        let x = self.side.send(editor, Message::PointXFromPosition, 0, position as isize) as i64 + self.ask(editor, Message::GetXOffset);
        let first = self.side.send(editor, Message::LineFromPosition, position as usize, 0);
        if self.ask(editor, Message::GetWrapMode) == 0 {
            // Until lines are unwrapped they are laid out as if wrapping were on
            if self.side.send(editor, Message::GetLineVisible, first as usize, 0) == 0 {
                return false;
            }
            self.side.send(editor, Message::EnsureVisible, first as usize, 0);
        }
        // Spaces in an invisible style have no width
        (0..40).all(|style| self.side.send(editor, Message::StyleGetVisible, style, 0) != 0)
            && (self.ask(editor, Message::GetWrapMode) == 0
                || (0..10).all(|line| self.side.send(editor, Message::WrapCount, first as usize + line, 0) == 1) && (x - margins + 60) * 3 < self.width.get() - margins)
    }

    /// Whether the order in which carets are typed at is certain: for more than 16
    /// `std::sort` mixes those at the same place.
    fn sorts_alike(&self, editor: usize) -> bool {
        let count = self.ask(editor, Message::GetSelections) as usize;
        let mut carets: Vec<_> = (0..count).map(|range| self.side.send(editor, Message::GetSelectionNStart, range, 0)).collect();
        carets.sort();
        count <= 16 || carets.windows(2).all(|two| two[0] != two[1])
    }

    /// A double click extends from where the first click was, and the original does not
    /// survive that behind the end of a DBCS document. So there is none after a change.
    fn settle_clicks(&self, editor: usize) {
        if self.config.code_page != 0 && self.config.code_page != 65001 {
            let length = self.ask(editor, Message::GetLength);
            if length != self.clicked_length.replace(length) {
                self.time.set(self.time.get() + 5000);
            }
        }
    }

    /// Brings styles up to date before something edits a rectangular selection. Otherwise
    /// inserting a line end does so with the scroll bars, which selects the rectangle
    /// again, and the original writes to where the selected ranges were.
    fn settle(&self, editor: usize) {
        if self.is_rectangle(editor) {
            self.ask(editor, Message::PointXFromPosition);
        }
    }

    /// Also when it is thin, as after typing.
    fn is_rectangle(&self, editor: usize) -> bool {
        matches!(self.ask(editor, Message::GetSelectionMode), 1 | 3)
    }

    fn send_row(&self, editor: usize, row: &Row) {
        if !self.allowed(editor, row.message) {
            return;
        }
        if self.depth.get() == 0 {
            self.padding.set(matches!(row.message, Message::Paste | Message::ReplaceRectangular | Message::ConvertEOLs));
        }
        let mut keep = Keep::default();
        let mut l_text = self.text_of(editor, row.l);
        let w_text = self.text_of(editor, row.w);
        if row.message == Message::MarginSetText && l_text.as_ref().is_some_and(Vec::is_empty) {
            l_text = Some(b"7".to_vec());
        }
        let mut w = self.value(editor, row, row.w) as usize;
        if let Some(text) = &w_text {
            w = keep.bytes(text) as usize;
        } else if row.message == Message::MarginSetStyles && self.side.send(editor, Message::MarginGetText, w, 0) == 0 {
            return; // The original draws with a style from behind the empty text
        } else if row.w == Length {
            let length = l_text.as_ref().map_or(0, Vec::len);
            w = match row.message {
                Message::ReplaceTarget | Message::ReplaceTargetRE | Message::ReplaceTargetMinimal if self.chance(20) => usize::MAX,
                _ => length,
            };
        }
        self.log(row.message.0.into());
        let shown_w = w_text.as_ref().map_or_else(|| (w as isize).to_string(), |text| format!("{:?}", String::from_utf8_lossy(text)));
        match row.l {
            Out => {
                self.note(format!("[{editor}] {}({shown_w}, buffer)", row.name));
                let length = self.send(editor, row.message, w, 0);
                let size = usize::try_from(length).unwrap_or(0).min(100_000) + 16;
                let buffer = keep.buffer(size);
                self.send(editor, row.message, w, buffer);
                self.log_memory(buffer, size);
            }
            Range => {
                let (a, b) = (self.position(editor, false), self.position(editor, false));
                let (start, end) = (a.min(b), if self.chance(10) { -1 } else { a.max(b) });
                self.note(format!("[{editor}] {}({start}..{end})", row.name));
                let size = (a.max(b).max(self.ask(editor, Message::GetLength)) as usize) * 2 + 16;
                let buffer = keep.buffer(size);
                let l = keep.structure(TextRangeFull { chrg: CharacterRangeFull { cp_min: start as isize, cp_max: end as isize }, text: buffer as *mut c_char });
                self.send(editor, row.message, 0, l);
                self.log_memory(buffer, size);
            }
            FindText => {
                let (start, end) = (self.position(editor, false), self.position(editor, false));
                let text = self.needle(editor, w as i64);
                self.note(format!("[{editor}] {}({shown_w}, {start}..{end}, {:?})", row.name, String::from_utf8_lossy(&text)));
                let text = keep.bytes(&text) as *const c_char;
                let none = CharacterRangeFull { cp_min: -7, cp_max: -7 };
                let l = keep.structure(TextToFindFull { chrg: CharacterRangeFull { cp_min: start as isize, cp_max: end as isize }, text, chrg_text: none });
                self.send(editor, row.message, w, l);
                // SAFETY: the structure just passed.
                let found = unsafe { (*(l as *const TextToFindFull)).chrg_text };
                self.log(found.cp_min as i64);
                self.log(found.cp_max as i64);
            }
            _ => {
                let searching = matches!(row.message, Message::SearchNext | Message::SearchPrev | Message::SearchInTarget);
                let l_text = if searching { Some(self.needle(editor, if row.message == Message::SearchInTarget { 0 } else { w as i64 })) } else { l_text };
                if searching && row.w == Length {
                    w = l_text.as_ref().map_or(0, Vec::len);
                }
                let mut l = match &l_text {
                    // Styles are read for as many bytes as there is text, so give more.
                    Some(text) if row.name.ends_with("SetStyles") => keep.bytes(&text.iter().cycle().take(4000).map(|byte| byte % 8).collect::<Vec<_>>()),
                    Some(text) => keep.bytes(text),
                    None => self.value(editor, row, row.l) as isize,
                };
                if matches!(row.message, Message::IndicSetStyle | Message::IndicSetHoverStyle) && l == 12 {
                    l = 13; // The original never finishes a dotted box that is a pixel wide
                }
                let shown_w = if w_text.is_some() { shown_w } else { (w as isize).to_string() };
                let shown_l = l_text.as_ref().map_or_else(|| l.to_string(), |text| format!("{:?}", String::from_utf8_lossy(text)));
                self.note(format!("[{editor}] {}({shown_w}, {shown_l})", row.name));
                self.send(editor, row.message, w, l);
            }
        }
    }

    /// Something to search for, which is often there.
    fn needle(&self, editor: usize, flags: i64) -> Vec<u8> {
        if flags & 0x200000 != 0 {
            return self.pick(&[b"a" as &[u8], b"[a-z]+", b"^.", b".$", b"\\(W\\)o", b"(x)(y)", b"o\\>", b"\\s+", b"[", b"w.r", b"^$", b"\xc3\xa9*"]).to_vec();
        }
        if self.chance(60) {
            let start = self.position(editor, false);
            let mut text = self.copy_range(editor, start, self.range(1, 6));
            text.retain(|&byte| byte != 0);
            if !text.is_empty() {
                return text;
            }
        }
        self.text(2)
    }

    fn copy_range(&self, editor: usize, start: i64, length: i64) -> Vec<u8> {
        let end = (start + length).min(self.ask(editor, Message::GetLength));
        if end <= start {
            return Vec::new(); // The original would write before the buffer
        }
        let mut buffer = vec![0_u8; (end - start) as usize + 1];
        let range = TextRangeFull { chrg: CharacterRangeFull { cp_min: start as isize, cp_max: end as isize }, text: buffer.as_mut_ptr().cast() };
        self.side.send(editor, Message::GetTextRangeFull, 0, ptr::from_ref(&range) as isize);
        buffer.pop();
        buffer
    }

    fn log_memory(&self, address: isize, size: usize) {
        // SAFETY: a buffer of this size that is kept. An empty document has none.
        self.log_bytes(if size == 0 { &[] } else { unsafe { std::slice::from_raw_parts(address as *const u8, size) } });
    }

    fn row(message: Message) -> &'static Row {
        ROWS.iter().find(|row| row.message == message).unwrap_or_else(|| panic!("no row for message {}", message.0))
    }

    fn send_one_of(&self, editor: usize, messages: &[Message]) {
        self.send_row(editor, Self::row(self.pick(messages)));
    }

    /// The messages in `SPECIAL`.
    fn send_special(&self, editor: usize) {
        let mut keep = Keep::default();
        match self.below(13) {
            0 => {
                let pointer = self.send_quietly(editor, Message::GetCharacterPointer, 0, 0);
                let length = self.ask(editor, Message::GetLength) as usize;
                self.note(format!("[{editor}] GetCharacterPointer"));
                self.log_memory(pointer, length + 1);
            }
            1 => {
                let start = self.position(editor, false);
                let length = self.range(0, 12).min(self.ask(editor, Message::GetLength) - start);
                self.note(format!("[{editor}] GetRangePointer({start}, {length})"));
                let pointer = self.send_quietly(editor, Message::GetRangePointer, start as usize, length as isize);
                self.log_memory(pointer, length as usize);
            }
            2 => {
                let message = self.pick(&[Message::GetText, Message::GetCurLine]);
                let length = self.range(0, self.ask(editor, Message::GetLength) + 4) as usize;
                self.note(format!("[{editor}] GetText or GetCurLine({length})"));
                self.send(editor, message, length, 0);
                let buffer = keep.buffer(length + 2);
                self.send(editor, message, length, buffer);
                self.log_memory(buffer, length + 2);
            }
            3 => {
                let draw = self.below(2);
                let (start, end) = (self.position(editor, false), self.position(editor, false));
                let rc = Rectangle { left: 10, top: 10, right: 10 + self.range(60, 400) as i32, bottom: 10 + self.range(30, 300) as i32 };
                let hdc = 5 as *mut c_void;
                self.note(format!("[{editor}] FormatRange({draw}, {start}..{end}, {rc:?})"));
                let chrg = CharacterRangeFull { cp_min: start as isize, cp_max: end as isize };
                let l = keep.structure(RangeToFormatFull { hdc, hdc_target: hdc, rc, rc_page: rc, chrg });
                self.send(editor, self.pick(&[Message::FormatRange, Message::FormatRangeFull]), draw, l);
                self.send(editor, Message::FormatRange, 0, 0);
            }
            4 => {
                let (width, height) = (self.range(1, 9) as usize, self.range(1, 9) as usize);
                self.note(format!("[{editor}] MarkerDefineRGBAImage {width}x{height}"));
                self.send(editor, Message::RGBAImageSetWidth, width, 0);
                self.send(editor, Message::RGBAImageSetHeight, height, 0);
                let pixels = keep.bytes(&vec![0x5c; width * height * 4]);
                self.send(editor, Message::MarkerDefineRGBAImage, self.below(34), pixels);
            }
            5 => {
                let token = self.below(9);
                let flags = self.below(2) as isize;
                self.note(format!("[{editor}] AddUndoAction({token}, {flags})"));
                self.send(editor, Message::AddUndoAction, token, flags);
            }
            6 => self.read_history(editor),
            7 if self.chance(40) => self.restore_history(editor),
            7 => {
                let on = usize::from(self.chance(80));
                self.note(format!("[{editor}] SetUndoCollection({on})"));
                self.send(editor, Message::SetUndoCollection, on, 0);
            }
            _ => self.change_documents(editor),
        }
    }

    fn read_history(&self, editor: usize) {
        self.note(format!("[{editor}] GetUndoAction..."));
        let actions = self.send(editor, Message::GetUndoActions, 0, 0) as usize;
        if actions > 0 {
            // Otherwise the original takes the texts from where they were before
            self.send(editor, Message::GetUndoActionText, 0, 0);
        }
        for action in actions.saturating_sub(4)..actions {
            self.send(editor, Message::GetUndoActionType, action, 0);
            self.send(editor, Message::GetUndoActionPosition, action, 0);
            let length = self.send(editor, Message::GetUndoActionText, action, 0) as usize;
            let mut keep = Keep::default();
            let buffer = keep.buffer(length + 2);
            self.send(editor, Message::GetUndoActionText, action, buffer);
            self.log_memory(buffer, length + 2);
        }
    }

    /// Gives a document a history of insertions that fits its text, as a session restored.
    fn restore_history(&self, editor: usize) {
        self.note(format!("[{editor}] restore history"));
        self.send(editor, Message::SetUndoCollection, 0, 0);
        self.send(editor, Message::EmptyUndoBuffer, 0, 0);
        self.send(editor, Message::SetUndoCollection, 1, 0);
        let mut keep = Keep::default();
        let mut start = 0;
        let length = self.ask(editor, Message::GetLength);
        let mut actions = 0;
        for _ in 0..self.below(4) {
            start += self.range(0, 5);
            let text = self.copy_range(editor, start, self.range(1, 5));
            if text.is_empty() || start + text.len() as i64 > length {
                break;
            }
            self.send(editor, Message::PushUndoActionType, self.below(2) * 256, start as isize);
            self.send(editor, Message::ChangeLastUndoActionText, text.len(), keep.bytes(&text));
            start += text.len() as i64;
            actions += 1;
        }
        self.send(editor, Message::SetUndoSavePoint, self.range(-1, actions) as usize, 0);
        self.send(editor, Message::SetUndoDetach, usize::MAX, 0);
        self.send(editor, Message::SetUndoTentative, usize::MAX, 0);
        self.send(editor, Message::SetUndoCurrent, actions as usize, 0);
    }

    fn change_documents(&self, editor: usize) {
        let held = self.documents.borrow().len();
        let chosen = self.below(held);
        let holding = |index: usize| self.documents.borrow().get(index).copied();
        match self.below(9) {
            0 | 1 if held < 4 => {
                let options = self.pick(&[0, 0, 1, 0x100]);
                self.note(format!("[{editor}] CreateDocument({options:#x})"));
                let pointer = self.send_quietly(editor, Message::CreateDocument, self.below(300), options);
                self.log(i64::from(pointer != 0));
                self.documents.borrow_mut().push((pointer, 1));
                self.show_document(editor, pointer);
            }
            2 if held < 4 => {
                self.note(format!("[{editor}] CreateLoader"));
                let loader = self.send_quietly(editor, Message::CreateLoader, 100, self.pick(&[0, 0x100]));
                let text = self.text(20);
                // SAFETY: a loader that is used once.
                let pointer = unsafe { notex_editor_oracle_load(loader as *mut c_void, text.as_ptr(), text.len()) };
                self.log(i64::from(!pointer.is_null()));
                if !pointer.is_null() {
                    self.documents.borrow_mut().push((pointer as isize, 1));
                }
                self.show_document(editor, pointer as isize);
            }
            3 => {
                if let Some((pointer, _)) = holding(chosen) {
                    self.note(format!("[{editor}] AddRefDocument(#{chosen})"));
                    self.send(editor, Message::AddRefDocument, 0, pointer);
                    self.documents.borrow_mut()[chosen].1 += 1;
                }
            }
            4 => {
                if let Some((pointer, references)) = holding(chosen) {
                    self.note(format!("[{editor}] ReleaseDocument(#{chosen})"));
                    if references == 1 {
                        self.documents.borrow_mut().remove(chosen);
                    } else {
                        self.documents.borrow_mut()[chosen].1 -= 1;
                    }
                    self.send(editor, Message::ReleaseDocument, 0, pointer);
                }
            }
            5 => {
                if let Some((pointer, _)) = holding(chosen) {
                    self.note(format!("[{editor}] SetDocPointer(#{chosen})"));
                    self.send(editor, Message::SetDocPointer, 0, pointer);
                }
            }
            6 if self.config.second_view => {
                self.note(format!("[{editor}] SetDocPointer(that of the other view)"));
                let pointer = self.send_quietly(1 - editor, Message::GetDocPointer, 0, 0);
                self.send(editor, Message::SetDocPointer, 0, pointer);
            }
            7 if self.chance(20) => {
                self.note(format!("[{editor}] SetDocPointer(0)"));
                self.send(editor, Message::SetDocPointer, 0, 0);
            }
            _ => {
                let pointer = self.send_quietly(editor, Message::GetDocPointer, 0, 0);
                self.note(format!("[{editor}] GetDocPointer"));
                let index = self.documents.borrow().iter().position(|(held, _)| *held == pointer);
                self.log(index.map_or(-1, |index| index as i64));
            }
        }
    }

    /// Shows a new document, or the same one again. Until one is set, the original has lost
    /// which lines of the document it shows are visible and writes outside its arrays.
    fn show_document(&self, editor: usize, new: isize) {
        let current = self.send_quietly(editor, Message::GetDocPointer, 0, 0);
        self.send(editor, Message::AddRefDocument, 0, current);
        self.send(editor, Message::SetDocPointer, 0, if new != 0 && self.chance(60) { new } else { current });
        self.send(editor, Message::ReleaseDocument, 0, current);
    }

    // ------------------------------------------------------------ steps

    fn start(&self) {
        for editor in 0..if self.config.second_view { 2 } else { 1 } {
            // Until then most styles have no font, for which the original takes any
            self.send(editor, Message::StyleClearAll, 0, 0);
            self.send(editor, Message::SetCodePage, self.config.code_page as usize, 0);
            let mut keep = Keep::default();
            let mut text = self.document_text();
            text.retain(|&byte| byte != 0);
            self.note(format!("[{editor}] SetText({:?})", String::from_utf8_lossy(&text)));
            self.send(editor, Message::SetText, 0, keep.bytes(&text));
            self.send(editor, Message::EmptyUndoBuffer, 0, 0);
            if self.config.plan == Plan::Work {
                for _ in 0..self.below(25) {
                    self.send_one_of(editor, SETTINGS);
                }
                for _ in 0..self.below(12) {
                    self.send_one_of(editor, DECORATING);
                }
            }
        }
        if self.config.popups {
            self.base_start();
        }
        let favourites = (0..self.below(40) + 5).map(|_| &ROWS[self.below(ROWS.len())]).collect();
        self.favourites.replace(favourites);
    }

    fn step(&self) {
        self.budget.set(12);
        self.padding.set(false);
        let editor = if self.config.second_view && self.chance(25) { 1 } else { 0 };
        match self.config.plan {
            Plan::Messages => match self.below(100) {
                0..75 => self.send_row(editor, &ROWS[self.below(ROWS.len())]),
                75..85 => self.send_special(editor),
                85..93 => self.paint(editor),
                _ => self.act(editor),
            },
            Plan::Work => match self.below(100) {
                0..12 => {
                    let row = self.favourites.borrow()[self.below(self.favourites.borrow().len())];
                    self.send_row(editor, row);
                }
                12..18 => self.send_one_of(editor, SETTINGS),
                18..28 => self.send_one_of(editor, DECORATING),
                28..45 => {
                    let command = self.pick(COMMANDS);
                    self.send_row(editor, Self::row(command));
                }
                45..52 => self.send_one_of(editor, SELECTING),
                52..60 => self.send_one_of(editor, EDITING),
                60..63 => self.send_special(editor),
                63..78 => self.paint(editor),
                _ => self.act(editor),
            },
        }
    }

    fn paint(&self, editor: usize) {
        let everything = self.chance(60);
        let reals = if everything {
            [0.0, 0.0, 300.0, 200.0]
        } else {
            let (left, top) = (self.range(0, 200), self.range(0, 150));
            [left as f64, top as f64, (left + self.range(1, 200)) as f64, (top + self.range(1, 80)) as f64]
        };
        self.operate(editor, Op::Paint, [everything.into(), 0, 0, 0], reals, &[]);
    }

    /// What a user, a timer or the platform does.
    fn act(&self, editor: usize) {
        let pointer = |application: &Self| {
            if application.chance(6) {
                [application.range(-60, 360) as f64, application.range(-60, 260) as f64, 0.0, 0.0]
            } else {
                [application.range(0, 299) as f64, application.range(0, 199) as f64, 0.0, 0.0]
            }
        };
        let none = [0.0; 4];
        match self.below(100) {
            0..12 => {
                let ints = [self.key(), self.modifiers(), 0, 0];
                if ints[0] == 91 && !self.allowed(editor, Message::ParaUp) || ints[0] == 93 && !self.allowed(editor, Message::ParaDown) || !self.allowed(editor, Message::Paste) || !self.allowed(editor, Message::WordLeft) {
                    return;
                }
                self.padding.set(true);
                self.operate(editor, Op::Key, ints, none, &[]);
            }
            12..28 => {
                let pieces = self.pick(&[1, 1, 1, 2]);
                let mut text = self.text(pieces);
                if self.config.code_page == 65001 {
                    // The original takes one character at a time
                    let first = std::str::from_utf8(&text).ok().and_then(|text| text.chars().next()).unwrap_or('q');
                    text = first.to_string().into_bytes();
                } else if text[0] < 0x80 || self.config.code_page == 0 {
                    text.truncate(1);
                } else {
                    text.truncate(2);
                }
                let source = self.pick(&[0, 0, 0, 2]);
                if self.sorts_alike(editor) {
                    self.operate(editor, Op::Character, [source, 0, 0, 0], none, &text);
                }
            }
            28..62 => {
                self.time.set(self.time.get() + self.pick(&[10, 60, 200, 900]));
                let op = if self.pressed.get() {
                    self.pick(&[Op::ButtonMove, Op::ButtonMove, Op::ButtonMove, Op::ButtonUp, Op::ButtonUp])
                } else {
                    self.pick(&[Op::ButtonDown, Op::ButtonDown, Op::ButtonDown, Op::ButtonMove, Op::RightButtonDown])
                };
                self.settle_clicks(editor);
                let ints = [self.time.get(), self.modifiers(), 0, 0];
                let at = pointer(self);
                self.operate(editor, op, ints, at, &[]);
                self.pressed.set(match op {
                    Op::ButtonDown => true,
                    Op::ButtonUp => false,
                    _ => self.pressed.get(),
                });
                if op == Op::ButtonDown && self.chance(40) {
                    // A click, and perhaps another one at the same place
                    for _ in 0..self.pick(&[0, 2, 4]) {
                        self.time.set(self.time.get() + 40);
                        self.settle_clicks(editor);
                        let op = if self.pressed.get() { Op::ButtonUp } else { Op::ButtonDown };
                        self.operate(editor, op, [self.time.get(), ints[1], 0, 0], at, &[]);
                        self.pressed.set(op == Op::ButtonDown);
                    }
                }
            }
            62..72 => {
                let running: Vec<i64> = (0..5).filter(|reason| self.tickers[editor].get() & (1 << reason) != 0).collect();
                let reason = if running.is_empty() { self.range(0, 4) } else { self.pick(&running) };
                for _ in 0..self.pick(&[1, 1, 3, 12]) {
                    self.operate(editor, Op::Tick, [reason, 0, 0, 0], none, &[]);
                }
            }
            72..79 => {
                self.operate(editor, self.pick(&[Op::Idle, Op::Idle, Op::IdleWork]), [0; 4], none, &[]);
            }
            79..82 => {
                self.operate(editor, Op::Focus, [self.range(0, 1), 0, 0, 0], none, &[]);
            }
            82..85 => {
                let text = self.text(6);
                let at = self.position(editor, false);
                let op = self.pick(&[Op::Drop, Op::DragPosition]);
                if !self.allows_padding(editor, at) {
                    return;
                }
                self.padding.set(true);
                self.operate(editor, op, [at, self.pick(&[0, 0, 3]), self.range(0, 1), self.range(0, 1)], none, &text);
            }
            85..88 => {
                let right = self.pick(&[40.0, 150.0, 300.0, 300.0, 700.0]);
                let bottom = self.pick(&[10.0, 60.0, 200.0, 200.0, 500.0]);
                self.width.set(right as i64);
                self.operate(editor, Op::Resize, [0; 4], [0.0, 0.0, right, bottom], &[]);
            }
            88..91 => {
                let text = self.text(8);
                if !self.allowed(editor, Message::Paste) {
                    return;
                }
                self.padding.set(true);
                self.operate(editor, Op::PasteShape, [self.range(0, 2), 0, 0, 0], none, &text);
            }
            91..94 => {
                let op = self.pick(&[Op::Compose, Op::ComposeUndo, Op::ComposeCommit]);
                if op == Op::ComposeUndo && self.ask(editor, Message::GetUndoCollection) == 0 {
                    // What was typed since is in neither history and the original takes it
                    // from the empty change history all the same.
                    return;
                }
                let text: &[u8] = match self.config.code_page {
                    65001 => "한".as_bytes(),
                    932 => b"\x82\xa0",
                    949 | 936 | 950 | 1361 => b"\xb0\xa1",
                    _ => b"\xe9",
                };
                self.operate(editor, op, [0; 4], none, text);
            }
            94..96 => {
                self.operate(editor, Op::ScrollHorizontally, [self.range(0, 400), 0, 0, 0], none, &[]);
                let line = self.line(editor, false);
                self.operate(editor, Op::ScrollVertically, [line, self.range(0, 1), 0, 0], none, &[]);
            }
            96 => {
                self.operate(editor, self.pick(&[Op::MouseLeave, Op::DwellEnd, Op::CancelModes]), [self.range(0, 1), 0, 0, 0], none, &[]);
            }
            97 => {
                self.operate(editor, Op::CopySelection, [self.range(0, 1), 0, 0, 0], none, &[]);
            }
            _ => {
                self.operate(editor, Op::Hit, [0; 4], pointer(self), &[]);
            }
        }
    }

    // ------------------------------------------------------------ answers

    /// The editor calls its platform or tells its application something.
    pub(super) fn answer(&self, editor: usize, call: Call, ints: &[i64], text: &[u8], notification: Option<&NotificationData>) -> i64 {
        self.log(5000 + call as i64);
        self.log(editor as i64);
        ints.iter().for_each(|&value| self.log(value));
        if matches!(call, Call::CopyToClipboard | Call::Lexer) {
            self.log_bytes(text);
        }
        let code = notification.map_or(0, |scn| scn.nmhdr.code.0);
        if let Some(scn) = notification {
            self.log_notification(scn);
        }
        *self.called.borrow_mut().entry((call, code)).or_default() += 1;
        let bit = ints.first().map_or(0, |&reason| 1_u32 << (reason & 31));
        let result = match call {
            Call::ModifyScrollBars => i64::from(self.chance(50)),
            Call::HaveMouseCapture => i64::from(self.capture[editor].get()),
            Call::SetMouseCapture => {
                self.capture[editor].set(ints[0] != 0);
                0
            }
            Call::DefWndProc => -919,
            Call::StartDrag => self.range(0, 2),
            Call::TickerRunning => i64::from(self.tickers[editor].get() & bit != 0),
            Call::TickerStart => {
                self.tickers[editor].update(|tickers| tickers | bit);
                0
            }
            Call::TickerCancel => {
                self.tickers[editor].update(|tickers| tickers & !bit);
                0
            }
            Call::SetIdle => i64::from(self.config.idle),
            Call::ValidCodePage => i64::from(matches!(ints[0], 0 | 65001 | 932 | 936 | 949 | 950 | 1361)),
            _ => 0,
        };
        if let Some(scn) = notification
            && scn.nmhdr.code == Notification::StyleNeeded
        {
            self.styling.set(self.styling.get() + 1);
            self.style_to(editor, scn.position as i64);
            self.styling.set(self.styling.get() - 1);
        }
        if let Some((_, message, w, l)) = self.next_answer.get().filter(|next| next.0 == call) {
            self.next_answer.set(None);
            self.send(editor, message, w, l);
        }
        if !call.is_query() {
            self.checks_insertion.set(notification.is_some_and(|scn| scn.nmhdr.code == Notification::Modified && scn.modification_type & 0x10_0000 != 0));
            self.send_back(editor, call, code);
        }
        result
    }

    fn log_notification(&self, scn: &NotificationData) {
        self.log(scn.nmhdr.code.0.into());
        self.log(scn.nmhdr.hwnd_from as i64);
        self.log(scn.nmhdr.id_from as i64);
        for value in [scn.ch, scn.modifiers, scn.modification_type, scn.fold_level_now, scn.fold_level_prev, scn.margin, scn.list_type, scn.x, scn.y, scn.token] {
            self.log(value.into());
        }
        for value in [scn.position, scn.length, scn.lines_added, scn.line, scn.annotation_lines_added] {
            self.log(value as i64);
        }
        self.log(scn.updated.0.into());
        self.log(scn.list_completion_method.0.into());
        self.log(scn.character_source.0.into());
        self.log(scn.message.0.into());
        let about_list = base::LIST_NOTIFICATIONS.contains(&scn.nmhdr.code);
        if about_list {
            self.log(scn.w_param as i64);
            self.log(scn.l_param as i64);
        }
        if scn.text.is_null() {
            self.log(-1);
        } else if about_list {
            // SAFETY: an item of a list has a NUL.
            self.log_bytes(unsafe { CStr::from_ptr(scn.text) }.to_bytes());
        } else {
            // SAFETY: the text of a modification has its length.
            self.log_bytes(unsafe { std::slice::from_raw_parts(scn.text.cast(), scn.length as usize) });
        }
        if scn.nmhdr.code == Notification::MacroRecord {
            let takes_text = ROWS.iter().any(|row| row.message == scn.message && row.l == Text);
            if takes_text && scn.l_param != 0 {
                // SAFETY: the text passed to the message, which has a NUL.
                self.log_bytes(unsafe { CStr::from_ptr(scn.l_param as *const c_char) }.to_bytes());
            } else {
                self.log(scn.l_param as i64);
            }
            self.log(scn.w_param as i64);
        }
    }

    /// Styles as a lexer in the container does, from the start of a line.
    fn style_to(&self, editor: usize, end: i64) {
        if self.config.reentrancy > 0 && self.chance(5) {
            return; // An application may ignore it
        }
        let styled = self.ask(editor, Message::GetEndStyled);
        let first = self.side.send(editor, Message::LineFromPosition, styled as usize, 0) as i64;
        let mut position = self.side.send(editor, Message::PositionFromLine, first as usize, 0) as i64;
        self.send(editor, Message::StartStyling, position as usize, 0);
        while position < end {
            let length = (1 + position * 7 % 9).min(end - position);
            let style = position / 5 % 8;
            self.send(editor, Message::SetStyling, length as usize, style as isize);
            position += length;
        }
        if self.config.folding {
            let last = self.side.send(editor, Message::LineFromPosition, end as usize, 0) as i64;
            for line in first..=last {
                let depth = line % 4;
                let level = 0x400 + depth + if depth < 3 { 0x2000 } else { 0 };
                self.send(editor, Message::SetFoldLevel, line as usize, level as isize);
            }
        }
    }

    /// Perhaps answers with messages of its own, to this editor or the other one.
    fn send_back(&self, editor: usize, call: Call, code: i32) {
        if self.config.reentrancy == 0 || self.depth.get() >= 2 || self.budget.get() == 0 || !self.chance(self.config.reentrancy) {
            return;
        }
        // Between operations, so the application may do nearly everything. Elsewhere the
        // original uses positions, ranges and selections it had before, and what changes
        // them would leave it with memory that is not its own any more.
        let between = !self.disturbs.get()
            && call == Call::NotifyParent
            && [
                Notification::CharAdded,
                Notification::UpdateUI,
                Notification::Painted,
                Notification::DwellStart,
                Notification::DwellEnd,
                Notification::Zoom,
                Notification::FocusIn,
                Notification::FocusOut,
                Notification::HotSpotClick,
                Notification::HotSpotDoubleClick,
                Notification::HotSpotReleaseClick,
                Notification::IndicatorClick,
                Notification::IndicatorRelease,
                Notification::MarginClick,
                Notification::MarginRightClick,
                Notification::DoubleClick,
                Notification::Key,
                Notification::AutoCSelection,
                Notification::AutoCSelectionChange,
                Notification::AutoCCancelled,
                Notification::AutoCCharDeleted,
                Notification::AutoCCompleted,
                Notification::UserListSelection,
                Notification::CallTipClick,
            ]
            .iter()
            .any(|shallow| shallow.0 == code)
            || !self.disturbs.get() && call == Call::MenuShow;
        *self.sent_back.borrow_mut().entry((call, code)).or_default() += 1;
        self.depth.set(self.depth.get() + 1);
        let disturbs = self.disturbs.replace(!between);
        let checks_insertion = self.checks_insertion.get();
        if self.loud {
            eprintln!("    answering {call:?} {code}");
        }
        for _ in 0..self.below(2) + 1 {
            self.budget.set(self.budget.get().saturating_sub(1));
            let target = if self.config.second_view && self.chance(20) { 1 - editor } else { editor };
            if self.config.popups && between && self.chance(5) {
                self.set_lexer(target);
                continue;
            }
            let rows = if self.config.popups && self.chance(50) { BASE_ROWS } else { ROWS };
            let row = &rows[self.below(rows.len())];
            let endless = matches!(row.message, Message::ConvertEOLs | Message::ReplaceRectangular | Message::SetViewEOL | Message::HideLines | Message::SetSearchFlags);
            let disturbing = COMMANDS.contains(&row.message) || SELECTING.contains(&row.message) || EDITING.contains(&row.message);
            let disturbing = disturbing || Self::base_disturbs(row.message) || !row.name.starts_with("Get") && self.is_rectangle(target);
            let stops_padding = self.padding.get() && (matches!(row.message, Message::SetWrapMode | Message::SetReadOnly) || row.name.starts_with("Style"));
            // In an announced deletion this leaves indicators shorter than the text, which the
            // original draws for ever
            let keeps_text = !between && row.message == Message::SetReadOnly;
            // Painting the margin styles the text to find the fold block to highlight, and
            // then goes on with the pixmap and the margins it had
            let keeps_margins = self.highlights.get() && (code == Notification::StyleNeeded.0 || self.styling.get() != 0) && !row.name.starts_with("Get");
            // Later the original inserts from the memory this writes to or gives back
            let keeps_insertion = !between && !checks_insertion && row.message == Message::ChangeInsertion;
            if !endless && !keeps_insertion && !keeps_text && !keeps_margins && !stops_padding && (between || !disturbing) {
                self.send_row(target, row);
            }
        }
        self.disturbs.set(disturbs);
        self.depth.set(self.depth.get() - 1);
    }

    /// Gives back what it holds.
    fn finish(&self) {
        self.budget.set(0);
        self.operate(0, Op::Finalise, [0; 4], [0.0; 4], &[]);
        let documents = self.documents.take();
        for (pointer, references) in documents {
            for _ in 0..references {
                self.send(0, Message::ReleaseDocument, 0, pointer);
            }
        }
    }
}

// ---------------------------------------------------------------- comparing

#[derive(Default)]
struct Totals {
    scenarios: usize,
    steps: usize,
    values: usize,
    sent: BTreeMap<i32, u64>,
    called: BTreeMap<(Call, i32), u64>,
    sent_back: BTreeMap<(Call, i32), u64>,
}

impl Totals {
    fn add(&mut self, application: &Application) {
        for (&message, count) in &*application.sent.borrow() {
            *self.sent.entry(message).or_default() += count;
        }
        for (&call, count) in &*application.called.borrow() {
            *self.called.entry(call).or_default() += count;
        }
        for (&call, count) in &*application.sent_back.borrow() {
            *self.sent_back.entry(call).or_default() += count;
        }
    }

    fn report(&self, what: &str) {
        println!("{what}: {} scenarios, {} steps, {} values, {} messages sent", self.scenarios, self.steps, self.values, self.sent.values().sum::<u64>());
        println!("calls: {:?}", self.called);
        println!("answered with messages: {:?}", self.sent_back);
    }
}

/// Lets a side run with its application in place.
fn within<T>(application: &Rc<Application>, run: impl FnOnce(&Application) -> T) -> T {
    APPLICATION.with(|current| current.replace(Some(application.clone())));
    let result = run(application);
    APPLICATION.with(|current| current.replace(None));
    result
}

/// Starts both sides and lets both take the steps, and compares after each. Step 0 is
/// the start and the one after the last the end.
fn compare_steps(config: &Config, steps: usize, loud: bool, totals: &mut Totals, take_step: &dyn Fn(&Application, usize)) {
    ALLOCATIONS.with(|allocations| allocations.borrow_mut().clear());
    let sides = [
        Application::new(Box::new(Original::start(config)), config, loud),
        Application::new(Box::new(Port::start(config)), config, loud && std::env::var("NOTEX_EDITOR_PORT").is_ok()),
    ];
    let mut run = |step: usize, run: &dyn Fn(&Application)| {
        let logs = [0, 1].map(|index| {
            if index == 0 && std::env::var("NOTEX_EDITOR_PORT").is_ok() {
                return Vec::new();
            }
            if loud && index == 1 {
                eprintln!("  (port)");
            }
            within(&sides[index], |application| {
                run(application);
                for editor in 0..2 {
                    if loud {
                        let [selections, main, mode, virtual_space, length] = [Message::GetSelections, Message::GetMainSelection, Message::GetSelectionMode, Message::GetSelectionNCaretVirtualSpace, Message::GetLength].map(|message| application.ask(editor, message));
                        let ranges: Vec<_> = (0..selections).map(|n| [Message::GetSelectionNCaret, Message::GetSelectionNCaretVirtualSpace, Message::GetSelectionNAnchor, Message::GetSelectionNAnchorVirtualSpace].map(|message| application.side.send(editor, message, n as usize, 0))).collect();
                        eprintln!("    <{editor}> length {length} selections {selections} main {main} mode {mode} {virtual_space} {ranges:?}");
                    }
                    application.side.log_state(editor);
                }
                application.side.take_log()
            })
        });
        totals.values += logs[0].len();
        let [original, port] = &logs;
        let differs = (0..original.len().max(port.len())).find(|&i| original.get(i).map(|v| v.to_bits()) != port.get(i).map(|v| v.to_bits()));
        if let Some(index) = differs.filter(|_| std::env::var("NOTEX_EDITOR_PORT").is_err()) {
            if loud {
                eprintln!("original: {original:?}\nport: {port:?}");
            }
            let near = |log: &[f64]| log[index.saturating_sub(40).min(log.len())..(index + 20).min(log.len())].to_vec();
            let [first, second] = [0, 1].map(|index| sides[index].trace.borrow().clone());
            let from = first.len().saturating_sub(30);
            let parted = (0..first.len()).find(|&i| first.get(i) != second.get(i));
            panic!(
                "{config:?}\nstep {step}: logs differ at {index} of {} and {}\n original: {:?}\n port:     {:?}\nlast steps:\n{}\nport did something else at: {:?}",
                original.len(),
                port.len(),
                near(original),
                near(port),
                first[from..].join("\n"),
                parted.map(|i| second.get(i))
            );
        }
    };
    run(0, &|application| application.start());
    for step in 1..=steps {
        if loud {
            eprintln!("step {step}");
        }
        run(step, &|application| take_step(application, step));
    }
    run(steps + 1, &|application| application.finish());
    totals.scenarios += 1;
    totals.steps += steps;
    totals.add(&sides[0]);
}

fn compare(config: &Config, steps: usize, loud: bool, totals: &mut Totals) {
    compare_steps(config, steps, loud, totals, &|application, _| if application.config.popups { application.base_step() } else { application.step() });
}

fn environment(name: &str) -> Option<u64> {
    std::env::var(name).ok().and_then(|value| value.parse().ok())
}

fn compare_many(plan: Plan, reentrant: bool, scenarios: u64, steps: usize) -> Totals {
    compare_configs(&|seed| Config::new(seed, plan, reentrant), scenarios, steps)
}

fn compare_configs(config: &dyn Fn(u64) -> Config, scenarios: u64, steps: usize) -> Totals {
    let mut totals = Totals::default();
    if let Some(seed) = environment("NOTEX_EDITOR_SEED") {
        compare(&config(seed), steps, true, &mut totals);
        return totals;
    }
    let first = environment("NOTEX_EDITOR_FIRST").unwrap_or(1);
    for seed in first..first + environment("NOTEX_EDITOR_SCENARIOS").unwrap_or(scenarios) {
        compare(&config(seed), steps, false, &mut totals);
    }
    totals
}

/// Scenarios whose steps are messages of any kind. Every message of `WndProc` is sent.
#[test]
fn editor_messages_match_original() {
    let totals = compare_many(Plan::Messages, false, 500, 250);
    totals.report("messages");
    if environment("NOTEX_EDITOR_SEED").is_none() && environment("NOTEX_EDITOR_SCENARIOS").is_none() {
        let missing: Vec<i32> = ROWS.iter().map(|row| row.message).chain(SPECIAL.iter().copied()).map(|message| message.0).filter(|message| !totals.sent.contains_key(message)).collect();
        assert!(missing.is_empty(), "never sent: {missing:?}");
        let least = totals.sent.iter().min_by_key(|(_, count)| **count);
        println!("{} messages, the rarest {least:?} times", totals.sent.len());
    }
}

/// Scenarios that edit, click, scroll, fold and paint with many settings.
#[test]
fn editor_work_matches_original() {
    compare_many(Plan::Work, false, 800, 200).report("work");
}

/// The same with an application that sends messages from inside the editor's calls.
#[test]
fn editor_answered_with_messages_matches_original() {
    compare_many(Plan::Work, true, 800, 150).report("answered");
}

/// Steps written by hand for what the random ones do not get to.
#[test]
fn editor_scripts_match_original() {
    let none = [0.0; 4];
    let everything = [0.0, 0.0, 300.0, 200.0];
    let mut totals = Totals::default();
    for seed in 1..=60 {
        let config = Config { second_view: false, ..Config::new(seed, Plan::Messages, false) };
        compare_steps(&config, 12, false, &mut totals, &|application, step| {
            let send = |message, w, l| {
                application.send(0, message, w, l);
            };
            match step {
                // An application that takes away the focus that is being given
                1 => {
                    application.next_answer.set(Some((Call::Redraw, Message::SetFocus, 0, 0)));
                    send(Message::SetFocus, 1, 0);
                    application.next_answer.set(None);
                }
                2 => send(Message::SetFocus, 1, 0),
                // The widest line is a pixel wider than what can be scrolled to, or not
                3 => {
                    send(Message::SetScrollWidthTracking, 1, 0);
                    send(Message::SetScrollWidth, 1, 0);
                    application.operate(0, Op::Paint, [1, 0, 0, 0], everything, &[]);
                }
                4 | 5 => {
                    let width = application.ask(0, Message::GetScrollWidth);
                    send(Message::SetScrollWidth, width as usize - (5 - step), 0);
                    application.operate(0, Op::Paint, [1, 0, 0, 0], everything, &[]);
                }
                // A click in the text and another where there is a margin by then
                6 => {
                    (0..5).for_each(|margin| send(Message::SetMarginWidthN, margin, 0));
                    send(Message::SetMarginOptions, seed as usize % 2, 0);
                    send(Message::SetWrapMode, 1, 0);
                    application.operate(0, Op::Paint, [1, 0, 0, 0], everything, &[]);
                }
                7 | 9 => {
                    let (time, width) = if step == 7 { (9000, 0) } else { (9080, 60) };
                    send(Message::SetMarginWidthN, 1, width);
                    application.operate(0, Op::ButtonDown, [time, 0, 0, 0], [30.0, 20.0, 0.0, 0.0], &[]);
                }
                8 | 10 => {
                    application.operate(0, Op::ButtonUp, [9000 + 20 * step as i64, 0, 0, 0], [30.0, 20.0, 0.0, 0.0], &[]);
                }
                _ => {
                    application.operate(0, Op::Idle, [0; 4], none, &[]);
                }
            }
        });
    }
    totals.report("scripts");
}

/// Every number a message can have, without parameters, so also those that are none.
#[test]
fn every_message_number_without_parameters_matches_original() {
    compare_numbers(&|seed| Config::new(seed, Plan::Work, false), &[]);
}

fn compare_numbers(config: &dyn Fn(u64) -> Config, need_parameters: &[Message]) {
    const ADDRESSES: &[Message] = &[Message::GetCharacterPointer, Message::GetRangePointer, Message::GetDocPointer, Message::CreateDocument, Message::CreateLoader];
    /// The original reads what they point to without a check, and `GetUndoActionText`
    /// an action that is not there.
    const NEED_PARAMETERS: &[Message] = &[
        Message::MarkerDefinePixmap,
        Message::FindText,
        Message::FindTextFull,
        Message::StyleSetInvisibleRepresentation,
        Message::TextWidth,
        Message::SearchNext,
        Message::SearchPrev,
        Message::AddRefDocument,
        Message::ReleaseDocument,
        Message::SetRepresentation,
        Message::GetRepresentation,
        Message::ClearRepresentation,
        Message::SetRepresentationAppearance,
        Message::GetRepresentationAppearance,
        Message::SetRepresentationColour,
        Message::GetRepresentationColour,
        Message::GetUndoActionText,
        Message::SetCopySeparator,
    ];
    let mut totals = Totals::default();
    for seed in [1, 2, 3, 4] {
        let config = config(seed);
        let loud = environment("NOTEX_EDITOR_SEED").is_some();
        compare_steps(&config, 3100, loud, &mut totals, &|application, step| {
            let message = Message(1950 + step as i32);
            if !application.allowed(0, message) || NEED_PARAMETERS.contains(&message) || need_parameters.contains(&message) {
                return;
            }
            application.note(format!("message {}", message.0));
            if ADDRESSES.contains(&message) {
                let result = application.send_quietly(0, message, 0, 0);
                application.log(i64::from(result != 0));
            } else {
                application.send(0, message, 0, 0);
            }
        });
    }
    totals.report("numbers");
}
