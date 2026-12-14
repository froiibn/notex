// Rust port of the parts of Scintilla's ScintillaTypes.h that the view layer (styles,
// indicators, markers, view style and layout) uses.
// Copyright 1998-2019 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// The original declares these as `enum class`, which can hold any value of the
// underlying integer (applications pass arbitrary numbers through messages, and
// `MarkerSymbol::Character + n` names a character marker). Each is a transparent
// newtype here so every value survives, with the named values as associated constants.
// Comparisons order by the underlying integer as they do in C++.

macro_rules! sci_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$cmeta:meta])* $constant:ident = $value:expr),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(transparent)]
        pub struct $name(pub i32);

        #[allow(non_upper_case_globals, reason = "the constants keep the original enumerator names")]
        impl $name {
            $($(#[$cmeta])* pub const $constant: Self = Self($value);)*
        }
    };
}

pub(crate) use sci_enum;

/// Whether any bit of `test` is set in `value` (`FlagSet`).
pub const fn flag_set(value: i32, test: i32) -> bool {
    (value & test) != 0
}

sci_enum!(WhiteSpace { Invisible = 0, VisibleAlways = 1, VisibleAfterIndent = 2, VisibleOnlyInIndent = 3 });
sci_enum!(TabDrawMode { LongArrow = 0, StrikeOut = 1, ControlChar = 2 });
sci_enum!(Alpha { Transparent = 0, Opaque = 255, NoAlpha = 256 });
sci_enum!(CursorShape { Normal = -1, Arrow = 2, Wait = 4, ReverseArrow = 7 });
sci_enum!(MarkerSymbol {
    Circle = 0,
    RoundRect = 1,
    Arrow = 2,
    SmallRect = 3,
    ShortArrow = 4,
    Empty = 5,
    ArrowDown = 6,
    Minus = 7,
    Plus = 8,
    VLine = 9,
    LCorner = 10,
    TCorner = 11,
    BoxPlus = 12,
    BoxPlusConnected = 13,
    BoxMinus = 14,
    BoxMinusConnected = 15,
    LCornerCurve = 16,
    TCornerCurve = 17,
    CirclePlus = 18,
    CirclePlusConnected = 19,
    CircleMinus = 20,
    CircleMinusConnected = 21,
    Background = 22,
    DotDotDot = 23,
    Arrows = 24,
    Pixmap = 25,
    FullRect = 26,
    LeftRect = 27,
    Available = 28,
    Underline = 29,
    RgbaImage = 30,
    Bookmark = 31,
    VerticalBookmark = 32,
    Bar = 33,
    Character = 10000,
});

/// `MarkerOutline`: marker numbers with predefined uses.
pub mod marker_outline {
    pub const HISTORY_REVERTED_TO_ORIGIN: usize = 21;
    pub const HISTORY_SAVED: usize = 22;
    pub const HISTORY_MODIFIED: usize = 23;
    pub const HISTORY_REVERTED_TO_MODIFIED: usize = 24;
    pub const FOLDER_END: usize = 25;
    pub const FOLDER_OPEN_MID: usize = 26;
    pub const FOLDER_MID_TAIL: usize = 27;
    pub const FOLDER_TAIL: usize = 28;
    pub const FOLDER_SUB: usize = 29;
    pub const FOLDER: usize = 30;
    pub const FOLDER_OPEN: usize = 31;
}

sci_enum!(MarginType { Symbol = 0, Number = 1, Back = 2, Fore = 3, Text = 4, RText = 5, Colour = 6 });

/// `StylesCommon`: the predefined style numbers.
pub mod styles_common {
    pub const DEFAULT: usize = 32;
    pub const LINE_NUMBER: usize = 33;
    pub const BRACE_LIGHT: usize = 34;
    pub const BRACE_BAD: usize = 35;
    pub const CONTROL_CHAR: usize = 36;
    pub const INDENT_GUIDE: usize = 37;
    pub const CALL_TIP: usize = 38;
    pub const FOLD_DISPLAY_TEXT: usize = 39;
    pub const LAST_PREDEFINED: usize = 39;
    pub const MAX: usize = 255;
}

sci_enum!(CharacterSet {
    Ansi = 0,
    Default = 1,
    Baltic = 186,
    ChineseBig5 = 136,
    EastEurope = 238,
    GB2312 = 134,
    Greek = 161,
    Hangul = 129,
    Mac = 77,
    Oem = 255,
    Russian = 204,
    Oem866 = 866,
    Cyrillic = 1251,
    ShiftJis = 128,
    Symbol = 2,
    Turkish = 162,
    Johab = 130,
    Hebrew = 177,
    Arabic = 178,
    Vietnamese = 163,
    Thai = 222,
    Iso8859_15 = 1000,
});
sci_enum!(FontWeight { Normal = 400, SemiBold = 600, Bold = 700 });
sci_enum!(FontStretch {
    UltraCondensed = 1,
    ExtraCondensed = 2,
    Condensed = 3,
    SemiCondensed = 4,
    Normal = 5,
    SemiExpanded = 6,
    Expanded = 7,
    ExtraExpanded = 8,
    UltraExpanded = 9,
});
sci_enum!(Element {
    List = 0,
    ListBack = 1,
    ListSelected = 2,
    ListSelectedBack = 3,
    SelectionText = 10,
    SelectionBack = 11,
    SelectionAdditionalText = 12,
    SelectionAdditionalBack = 13,
    SelectionSecondaryText = 14,
    SelectionSecondaryBack = 15,
    SelectionInactiveText = 16,
    SelectionInactiveBack = 17,
    SelectionInactiveAdditionalText = 18,
    SelectionInactiveAdditionalBack = 19,
    Caret = 40,
    CaretAdditional = 41,
    CaretLineBack = 50,
    WhiteSpace = 60,
    WhiteSpaceBack = 61,
    HotSpotActive = 70,
    HotSpotActiveBack = 71,
    FoldLine = 80,
    HiddenLine = 81,
});
sci_enum!(Layer { Base = 0, UnderText = 1, OverText = 2 });
sci_enum!(IndicatorStyle {
    Plain = 0,
    Squiggle = 1,
    TT = 2,
    Diagonal = 3,
    Strike = 4,
    Hidden = 5,
    Box = 6,
    RoundBox = 7,
    StraightBox = 8,
    Dash = 9,
    Dots = 10,
    SquiggleLow = 11,
    DotBox = 12,
    SquigglePixmap = 13,
    CompositionThick = 14,
    CompositionThin = 15,
    FullBox = 16,
    TextFore = 17,
    Point = 18,
    PointCharacter = 19,
    Gradient = 20,
    GradientCentre = 21,
    PointTop = 22,
    ExplorerLink = 23,
});

/// `IndicatorNumbers`: indicator numbers with predefined uses.
pub mod indicator_numbers {
    pub const CONTAINER: usize = 8;
    pub const IME: usize = 32;
    pub const IME_MAX: usize = 35;
    pub const HISTORY_REVERTED_TO_ORIGIN_INSERTION: usize = 36;
    pub const HISTORY_REVERTED_TO_ORIGIN_DELETION: usize = 37;
    pub const HISTORY_SAVED_INSERTION: usize = 38;
    pub const HISTORY_SAVED_DELETION: usize = 39;
    pub const HISTORY_MODIFIED_INSERTION: usize = 40;
    pub const HISTORY_MODIFIED_DELETION: usize = 41;
    pub const HISTORY_REVERTED_TO_MODIFIED_INSERTION: usize = 42;
    pub const HISTORY_REVERTED_TO_MODIFIED_DELETION: usize = 43;
    pub const MAX: usize = 43;
}

/// `IndicValue`.
pub mod indic_value {
    pub const BIT: i32 = 0x0100_0000;
    pub const MASK: i32 = 0x00FF_FFFF;
}

sci_enum!(IndicFlag { None = 0, ValueFore = 1 });
sci_enum!(IndentView { None = 0, Real = 1, LookForward = 2, LookBoth = 3 });
sci_enum!(Wrap { None = 0, Word = 1, Char = 2, WhiteSpace = 3 });
sci_enum!(WrapVisualFlag { None = 0x0000, End = 0x0001, Start = 0x0002, Margin = 0x0004 });
sci_enum!(WrapVisualLocation { Default = 0x0000, EndByText = 0x0001, StartByText = 0x0002 });
sci_enum!(WrapIndentMode { Fixed = 0, Same = 1, Indent = 2, DeepIndent = 3 });
sci_enum!(LineCache { None = 0, Caret = 1, Page = 2, Document = 3 });
sci_enum!(FontQuality { QualityMask = 0xF, QualityDefault = 0, QualityNonAntialiased = 1, QualityAntialiased = 2, QualityLcdOptimized = 3 });
sci_enum!(EdgeVisualStyle { None = 0, Line = 1, Background = 2, MultiLine = 3 });
sci_enum!(CaretStyle {
    Invisible = 0,
    Line = 1,
    Block = 2,
    OverstrikeBar = 0,
    OverstrikeBlock = 0x10,
    Curses = 0x20,
    InsMask = 0xF,
    BlockAfter = 0x100,
});
sci_enum!(AnnotationVisible { Hidden = 0, Standard = 1, Boxed = 2, Indented = 3 });
sci_enum!(Technology { Default = 0, DirectWrite = 1, DirectWriteRetain = 2, DirectWriteDC = 3, DirectWrite1 = 4 });
sci_enum!(RepresentationAppearance { Plain = 0, Blob = 1, Colour = 0x10 });
sci_enum!(EOLAnnotationVisible {
    Hidden = 0x0,
    Standard = 0x1,
    Boxed = 0x2,
    Stadium = 0x100,
    FlatCircle = 0x101,
    AngleCircle = 0x102,
    CircleFlat = 0x110,
    Flats = 0x111,
    AngleFlat = 0x112,
    CircleAngle = 0x120,
    FlatAngle = 0x121,
    Angles = 0x122,
});
sci_enum!(Supports {
    LineDrawsFinal = 0,
    PixelDivisions = 1,
    FractionalStrokeWidth = 2,
    TranslucentStroke = 3,
    PixelModification = 4,
    ThreadSafeMeasureWidths = 5,
});
sci_enum!(AutoCompleteOption { Normal = 0, FixedSize = 1, SelectFirstItem = 2 });
sci_enum!(CaseInsensitiveBehaviour { RespectCase = 0, IgnoreCase = 1 });
sci_enum!(Ordering { PreSorted = 0, PerformSort = 1, Custom = 2 });
sci_enum!(MultiAutoComplete { Once = 0, Each = 1 });
sci_enum!(PopUp { Never = 0, All = 1, Text = 2 });
sci_enum!(TypeProperty { Boolean = 0, Integer = 1, String = 2 });

/// `MarkerMax`: the highest marker number.
pub const MARKER_MAX: i32 = 31;
/// `MaskHistory`: the markers that show change history.
pub const MASK_HISTORY: i32 = 0x01E0_0000;
/// `MaskFolders`: the markers that show folding (as a signed 32-bit value).
pub const MASK_FOLDERS: i32 = 0xFE00_0000_u32 as i32;
/// `MaxMargin`: the highest margin number.
pub const MAX_MARGIN: usize = 4;
/// `FontSizeMultiplier`: font sizes are held in hundredths of a point.
pub const FONT_SIZE_MULTIPLIER: i32 = 100;
/// `IndicatorMax`.
pub const INDICATOR_MAX: usize = indicator_numbers::MAX;

sci_enum!(PrintOption { Normal = 0, InvertLight = 1, BlackOnWhite = 2, ColourOnWhite = 3, ColourOnWhiteDefaultBG = 4, ScreenColours = 5 });
sci_enum!(PhasesDraw { One = 0, Two = 1, Multiple = 2 });

// Used by the editor.
sci_enum!(FoldAction { Contract = 0, Expand = 1, Toggle = 2, ContractEveryLevel = 4 });
sci_enum!(AutomaticFold { None = 0x0000, Show = 0x0001, Click = 0x0002, Change = 0x0004 });
sci_enum!(IdleStyling { None = 0, ToVisible = 1, AfterVisible = 2, All = 3 });
sci_enum!(MultiPaste { Once = 0, Each = 1 });
sci_enum!(VisiblePolicy { None = 0, Slop = 0x01, Strict = 0x04 });
sci_enum!(CaretPolicy { None = 0, Slop = 0x01, Strict = 0x04, Jumps = 0x10, Even = 0x08 });
sci_enum!(SelectionMode { Stream = 0, Rectangle = 1, Lines = 2, Thin = 3 });
sci_enum!(CaretSticky { Off = 0, On = 1, WhiteSpace = 2 });
sci_enum!(MarginOption { None = 0, SubLineSelect = 1 });
sci_enum!(VirtualSpace { None = 0, RectangularSelection = 1, UserAccessible = 2, NoWrapLineStart = 4 });
sci_enum!(Update { None = 0x0, Content = 0x1, Selection = 0x2, VScroll = 0x4, HScroll = 0x8, Text = 0x10, LineCount = 0x20 });
sci_enum!(CompletionMethods { FillUp = 1, DoubleClick = 2, Tab = 3, Newline = 4, Command = 5, SingleChoice = 6 });
sci_enum!(CharacterSource { DirectInput = 0, TentativeInput = 1, ImeResult = 2 });
sci_enum!(Notification {
    StyleNeeded = 2000,
    CharAdded = 2001,
    SavePointReached = 2002,
    SavePointLeft = 2003,
    ModifyAttemptRO = 2004,
    Key = 2005,
    DoubleClick = 2006,
    UpdateUI = 2007,
    Modified = 2008,
    MacroRecord = 2009,
    MarginClick = 2010,
    NeedShown = 2011,
    Painted = 2013,
    UserListSelection = 2014,
    URIDropped = 2015,
    DwellStart = 2016,
    DwellEnd = 2017,
    Zoom = 2018,
    HotSpotClick = 2019,
    HotSpotDoubleClick = 2020,
    CallTipClick = 2021,
    AutoCSelection = 2022,
    IndicatorClick = 2023,
    IndicatorRelease = 2024,
    AutoCCancelled = 2025,
    AutoCCharDeleted = 2026,
    HotSpotReleaseClick = 2027,
    FocusIn = 2028,
    FocusOut = 2029,
    AutoCCompleted = 2030,
    MarginRightClick = 2031,
    AutoCSelectionChange = 2032,
});

/// `TimeForever`.
pub const TIME_FOREVER: i32 = 10_000_000;

macro_rules! sci_flags {
    ($($name:ident),*) => {
        $(impl $name {
            /// Whether any bit of `test` is set (`FlagSet`).
            pub const fn has(self, test: Self) -> bool {
                flag_set(self.0, test.0)
            }
        }

        impl std::ops::BitOr for $name {
            type Output = Self;
            fn bitor(self, other: Self) -> Self {
                Self(self.0 | other.0)
            }
        })*
    };
}

sci_flags!(AutomaticFold, VisiblePolicy, CaretPolicy, MarginOption, VirtualSpace, Update, FoldAction);
