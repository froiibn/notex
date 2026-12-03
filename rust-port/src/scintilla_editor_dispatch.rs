//! Message selection, handlers, macro and post-dispatch control. Native
//! callbacks retain typed fields, method calls and scoped object ownership.
#![allow(non_upper_case_globals)]
use std::ffi::c_void;
#[allow(non_upper_case_globals,dead_code)]
mod message{include!(concat!(env!("OUT_DIR"),"/notex_editor_messages.rs"));}
#[repr(C)]#[derive(Clone,Copy,Default)]struct Response{value:isize,returned:u32}
type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,*mut Response)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_dispatch(context:*mut c_void,callback:Callback,message:i32,wparam:usize,lparam:isize)->isize{
 let call=|op,argument|{let mut response=Response::default();unsafe{callback(context,op,argument,&mut response)}.then_some(response)};
 let run=||->Option<isize>{
  if call(0,0)?.value!=0{call(1,0)?;}
  use message::*;
  match message {
   GetText=>{let response=call(9,0)?;if response.returned!=0{return Some(response.value);}}
   SetText=>{let response=call(10,0)?;if response.returned!=0{return Some(response.value);}}
   GetTextLength=>{return Some(call(11,0)?.value);}
   Cut=>{call(12,0)?;call(13,0)?;}
   Copy=>{call(14,0)?;}
   CopyAllowLine=>{call(15,0)?;}
   CutAllowLine=>{call(16,0)?;call(17,0)?;}
   GetCopySeparator=>{return Some(call(18,0)?.value);}
   SetCopySeparator=>{call(19,0)?;}
   VerticalCentreCaret=>{call(20,0)?;}
   MoveSelectedLinesUp=>{call(21,0)?;}
   MoveSelectedLinesDown=>{call(22,0)?;}
   CopyRange=>{call(23,0)?;}
   CopyText=>{call(24,0)?;}
   Paste=>{call(25,0)?;if ({let value=call(26,0)?.value;isize::from(value==call(27,0)?.value||value==call(28,0)?.value)})!=0{call(29,0)?;}call(30,0)?;}
   ReplaceRectangular=>{let response=call(31,0)?;if response.returned!=0{return Some(response.value);}}
   Clear=>{call(32,0)?;call(33,0)?;call(34,0)?;}
   Undo=>{call(35,0)?;call(36,0)?;}
   CanUndo=>{return Some(if (isize::from((call(37,0)?.value)!=0 && (isize::from(!((call(38,0)?.value)!=0)))!=0))!=0{1isize}else{0isize});}
   EmptyUndoBuffer=>{call(39,0)?;return Some(call(40,0)?.value);}
   GetFirstVisibleLine=>{return Some(call(41,0)?.value);}
   SetFirstVisibleLine=>{call(42,0)?;}
   GetLine=>{let response=call(43,0)?;if response.returned!=0{return Some(response.value);}}
   GetLineCount=>{if (isize::from(call(44,0)?.value == 0isize))!=0{return Some(1isize);}else{return Some(call(45,0)?.value);}}
   AllocateLines=>{call(46,0)?;}
   GetModify=>{return Some(call(47,0)?.value);}
   SetSel=>{let response=call(48,0)?;if response.returned!=0{return Some(response.value);}}
   GetSelText=>{let response=call(49,0)?;if response.returned!=0{return Some(response.value);}}
   LineFromPosition=>{if (isize::from(call(50,0)?.value < 0isize))!=0{return Some(0isize);}return Some(call(51,0)?.value);}
   PositionFromLine=>{if (isize::from(call(52,0)?.value < 0isize))!=0{call(53,0)?;}
if (isize::from(((wparam as isize) as usize) == (0isize as usize)))!=0{return Some(0isize);}
if (isize::from(call(54,0)?.value > call(55,0)?.value))!=0{return Some(-1isize);}return Some(call(56,0)?.value);}
   LineLength=>{if (isize::from((isize::from(call(57,0)?.value < 0isize))!=0 || (isize::from(call(58,0)?.value >= call(59,0)?.value))!=0))!=0{return Some(0isize);}return Some(call(60,0)?.value);}
   ReplaceSel=>{let response=call(61,0)?;if response.returned!=0{return Some(response.value);}}
   SetTargetStart=>{call(62,0)?;}
   GetTargetStart=>{return Some(call(63,0)?.value);}
   SetTargetStartVirtualSpace=>{call(64,0)?;}
   GetTargetStartVirtualSpace=>{return Some(call(65,0)?.value);}
   SetTargetEnd=>{call(66,0)?;}
   GetTargetEnd=>{return Some(call(67,0)?.value);}
   SetTargetEndVirtualSpace=>{call(68,0)?;}
   GetTargetEndVirtualSpace=>{return Some(call(69,0)?.value);}
   SetTargetRange=>{call(70,0)?;call(71,0)?;}
   TargetWholeDocument=>{call(72,0)?;call(73,0)?;}
   TargetFromSelection=>{call(74,0)?;call(75,0)?;}
   GetTargetText=>{let response=call(76,0)?;if response.returned!=0{return Some(response.value);}}
   ReplaceTarget=>{call(77,0)?;return Some(call(78,0)?.value);}
   ReplaceTargetRE=>{call(79,0)?;return Some(call(80,0)?.value);}
   ReplaceTargetMinimal=>{call(81,0)?;return Some(call(82,0)?.value);}
   SearchInTarget=>{call(83,0)?;return Some(call(84,0)?.value);}
   SetSearchFlags=>{call(85,0)?;}
   GetSearchFlags=>{return Some(call(86,0)?.value);}
   GetTag=>{return Some(call(87,0)?.value);}
   PositionBefore=>{return Some(call(88,0)?.value);}
   PositionAfter=>{return Some(call(89,0)?.value);}
   PositionRelative=>{let response=call(90,0)?;if response.returned!=0{return Some(response.value);}}
   PositionRelativeCodeUnits=>{let response=call(91,0)?;if response.returned!=0{return Some(response.value);}}
   LineScroll=>{call(92,0)?;call(93,0)?;return Some(call(94,0)?.value);}
   ScrollVertical=>{if (call(95,0)?.value)!=0{call(96,0)?;}else{call(97,0)?;}call(98,0)?;}
   SetXOffset=>{call(99,0)?;call(100,0)?;call(101,0)?;call(102,0)?;}
   GetXOffset=>{return Some(call(103,0)?.value);}
   ChooseCaretX=>{call(104,0)?;}
   ScrollCaret=>{call(105,0)?;}
   SetReadOnly=>{call(106,isize::from(wparam!=0))?;return Some(call(107,0)?.value);}
   GetReadOnly=>{return Some(call(108,0)?.value);}
   CanPaste=>{return Some(call(109,0)?.value);}
   PointXFromPosition=>{let response=call(110,0)?;if response.returned!=0{return Some(response.value);}}
   PointYFromPosition=>{let response=call(111,0)?;if response.returned!=0{return Some(response.value);}}
   FindText=>{return Some(call(112,0)?.value);}
   FindTextFull=>{return Some(call(113,0)?.value);}
   GetTextRange=>{let response=call(114,0)?;if response.returned!=0{return Some(response.value);}}
   GetTextRangeFull=>{let response=call(115,0)?;if response.returned!=0{return Some(response.value);}}
   HideSelection=>{call(116,0)?;call(117,0)?;}
   GetSelectionHidden=>{return Some(call(118,0)?.value);}
   FormatRange|FormatRangeFull=>{return Some(call(119,0)?.value);}
   GetMarginLeft=>{return Some(call(120,0)?.value);}
   GetMarginRight=>{return Some(call(121,0)?.value);}
   SetMarginLeft=>{call(122,0)?;call(123,0)?;call(124,0)?;}
   SetMarginRight=>{call(125,0)?;call(126,0)?;}
   AddText=>{let response=call(127,0)?;if response.returned!=0{return Some(response.value);}}
   AddStyledText=>{if (lparam)!=0{call(128,0)?;}return Some(0isize);}
   InsertText=>{let response=call(129,0)?;if response.returned!=0{return Some(response.value);}}
   ChangeInsertion=>{call(130,0)?;call(131,0)?;return Some(call(132,0)?.value);}
   AppendText=>{call(133,0)?;return Some(call(134,0)?.value);}
   ClearAll=>{call(135,0)?;return Some(call(136,0)?.value);}
   DeleteRange=>{call(137,0)?;return Some(call(138,0)?.value);}
   ClearDocumentStyle=>{call(139,0)?;return Some(call(140,0)?.value);}
   SetUndoCollection=>{call(141,isize::from(wparam!=0))?;return Some(call(142,0)?.value);}
   GetUndoCollection=>{return Some(call(143,0)?.value);}
   BeginUndoAction=>{call(144,0)?;return Some(call(145,0)?.value);}
   EndUndoAction=>{call(146,0)?;return Some(call(147,0)?.value);}
   GetUndoSequence=>{return Some(call(148,0)?.value);}
   GetUndoActions=>{return Some(call(149,0)?.value);}
   SetUndoSavePoint=>{call(150,0)?;}
   GetUndoSavePoint=>{return Some(call(151,0)?.value);}
   SetUndoDetach=>{call(152,0)?;}
   GetUndoDetach=>{return Some(call(153,0)?.value);}
   SetUndoTentative=>{call(154,0)?;}
   GetUndoTentative=>{return Some(call(155,0)?.value);}
   SetUndoCurrent=>{call(156,0)?;}
   GetUndoCurrent=>{return Some(call(157,0)?.value);}
   GetUndoActionType=>{return Some(call(158,0)?.value);}
   GetUndoActionPosition=>{return Some(call(159,0)?.value);}
   GetUndoActionText=>{let response=call(160,0)?;if response.returned!=0{return Some(response.value);}}
   PushUndoActionType=>{call(161,0)?;}
   ChangeLastUndoActionText=>{call(162,0)?;}
   GetCaretPeriod=>{return Some(call(163,0)?.value);}
   SetCaretPeriod=>{call(164,0)?;}
   GetWordChars=>{return Some(call(165,0)?.value);}
   SetWordChars=>{call(166,0)?;if (isize::from(lparam == 0isize))!=0{return Some(0isize);}call(167,0)?;}
   GetWhitespaceChars=>{return Some(call(168,0)?.value);}
   SetWhitespaceChars=>{if (isize::from(lparam == 0isize))!=0{return Some(0isize);}call(169,0)?;}
   GetPunctuationChars=>{return Some(call(170,0)?.value);}
   SetPunctuationChars=>{if (isize::from(lparam == 0isize))!=0{return Some(0isize);}call(171,0)?;}
   SetCharsDefault=>{call(172,0)?;}
   SetCharacterCategoryOptimization=>{call(173,0)?;}
   GetCharacterCategoryOptimization=>{return Some(call(174,0)?.value);}
   GetLength=>{return Some(call(175,0)?.value);}
   Allocate=>{call(176,0)?;}
   GetCharAt=>{return Some(call(177,0)?.value);}
   SetCurrentPos=>{if (call(178,0)?.value)!=0{call(179,0)?;call(180,0)?;call(181,0)?;}else{call(182,0)?;}}
   GetCurrentPos=>{return Some(if (call(183,0)?.value)!=0{call(184,0)?.value}else{call(185,0)?.value});}
   SetAnchor=>{if (call(186,0)?.value)!=0{call(187,0)?;call(188,0)?;call(189,0)?;}else{call(190,0)?;}}
   GetAnchor=>{return Some(if (call(191,0)?.value)!=0{call(192,0)?.value}else{call(193,0)?.value});}
   SetSelectionStart=>{let response=call(194,0)?;if response.returned!=0{return Some(response.value);}}
   GetSelectionStart=>{return Some(call(195,0)?.value);}
   SetSelectionEnd=>{let response=call(196,0)?;if response.returned!=0{return Some(response.value);}}
   GetSelectionEnd=>{return Some(call(197,0)?.value);}
   SetEmptySelection=>{call(198,0)?;}
   SetPrintMagnification=>{call(199,0)?;}
   GetPrintMagnification=>{return Some(call(200,0)?.value);}
   SetPrintColourMode=>{call(201,0)?;}
   GetPrintColourMode=>{return Some(call(202,0)?.value);}
   SetPrintWrapMode=>{{let value=if (isize::from(call(203,0)?.value == call(204,0)?.value))!=0{call(205,0)?.value}else{call(206,0)?.value};call(207,value)?;}}
   GetPrintWrapMode=>{return Some(call(208,0)?.value);}
   GetStyleAt=>{if (isize::from(call(209,0)?.value >= call(210,0)?.value))!=0{return Some(0isize);}else{return Some(call(211,0)?.value);}}
   GetStyleIndexAt=>{if (isize::from(call(212,0)?.value >= call(213,0)?.value))!=0{return Some(0isize);}else{return Some(call(214,0)?.value);}}
   Redo=>{call(215,0)?;}
   SelectAll=>{call(216,0)?;}
   SetSavePoint=>{call(217,0)?;}
   GetStyledText=>{let response=call(218,0)?;if response.returned!=0{return Some(response.value);}}
   GetStyledTextFull=>{let response=call(219,0)?;if response.returned!=0{return Some(response.value);}}
   CanRedo=>{return Some(if (isize::from((call(220,0)?.value)!=0 && (isize::from(!((call(221,0)?.value)!=0)))!=0))!=0{1isize}else{0isize});}
   MarkerLineFromHandle=>{return Some(call(222,0)?.value);}
   MarkerDeleteHandle=>{call(223,0)?;}
   MarkerHandleFromLine=>{return Some(call(224,0)?.value);}
   MarkerNumberFromLine=>{return Some(call(225,0)?.value);}
   GetViewWS=>{return Some(call(226,0)?.value);}
   SetViewWS=>{call(227,0)?;call(228,0)?;}
   GetTabDrawMode=>{return Some(call(229,0)?.value);}
   SetTabDrawMode=>{call(230,0)?;call(231,0)?;}
   GetWhitespaceSize=>{return Some(call(232,0)?.value);}
   SetWhitespaceSize=>{call(233,0)?;call(234,0)?;}
   PositionFromPoint=>{return Some(call(235,0)?.value);}
   PositionFromPointClose=>{return Some(call(236,0)?.value);}
   CharPositionFromPoint=>{return Some(call(237,0)?.value);}
   CharPositionFromPointClose=>{return Some(call(238,0)?.value);}
   GotoLine=>{call(239,0)?;}
   GotoPos=>{call(240,0)?;call(241,0)?;}
   GetCurLine=>{let response=call(242,0)?;if response.returned!=0{return Some(response.value);}}
   GetEndStyled=>{return Some(call(243,0)?.value);}
   GetEOLMode=>{return Some(call(244,0)?.value);}
   SetEOLMode=>{call(245,0)?;}
   SetLineEndTypesAllowed=>{if (call(246,0)?.value)!=0{call(247,0)?;call(248,0)?;call(249,0)?;call(250,0)?;}}
   GetLineEndTypesAllowed=>{return Some(call(251,0)?.value);}
   GetLineEndTypesActive=>{return Some(call(252,0)?.value);}
   StartStyling=>{call(253,0)?;}
   SetStyling=>{if (isize::from(call(254,0)?.value < 0isize))!=0{call(255,0)?;}else{call(256,0)?;}}
   SetStylingEx=>{if (isize::from(lparam == 0isize))!=0{return Some(0isize);}call(257,0)?;}
   SetBufferedDraw=>{call(258,isize::from(wparam!=0))?;}
   GetBufferedDraw=>{return Some(call(259,0)?.value);}
   GetDragDropEnabled=>{return Some(call(260,0)?.value);}
   SetDragDropEnabled=>{call(261,isize::from(wparam!=0))?;}
   GetPhasesDraw=>{return Some(call(262,0)?.value);}
   SetPhasesDraw=>{if (call(263,0)?.value)!=0{call(264,0)?;}}
   SetFontQuality=>{call(265,0)?;}
   GetFontQuality=>{return Some(call(266,0)?.value);}
   SetTabWidth=>{if (isize::from(((wparam as isize) as usize) > (0isize as usize)))!=0{call(267,0)?;if (isize::from(call(268,0)?.value == 0isize))!=0{call(269,0)?;}}call(270,0)?;}
   GetTabWidth=>{return Some(call(271,0)?.value);}
   SetTabMinimumWidth=>{call(272,0)?;}
   GetTabMinimumWidth=>{return Some(call(273,0)?.value);}
   ClearTabStops=>{let response=call(274,0)?;if response.returned!=0{return Some(response.value);}}
   AddTabStop=>{let response=call(275,0)?;if response.returned!=0{return Some(response.value);}}
   GetNextTabStop=>{return Some(call(276,0)?.value);}
   SetIndent=>{call(277,0)?;if (isize::from(call(278,0)?.value != 0isize))!=0{call(279,0)?;}else{call(280,0)?;}call(281,0)?;}
   GetIndent=>{return Some(call(282,0)?.value);}
   SetUseTabs=>{call(283,isize::from(wparam!=0))?;}
   GetUseTabs=>{return Some(call(284,0)?.value);}
   SetLineIndentation=>{call(285,0)?;}
   GetLineIndentation=>{return Some(call(286,0)?.value);}
   GetLineIndentPosition=>{return Some(call(287,0)?.value);}
   SetTabIndents=>{call(288,isize::from(wparam!=0))?;}
   GetTabIndents=>{return Some(call(289,0)?.value);}
   SetBackSpaceUnIndents=>{call(290,isize::from(wparam!=0))?;}
   GetBackSpaceUnIndents=>{return Some(call(291,0)?.value);}
   SetMouseDwellTime=>{call(292,0)?;call(293,0)?;}
   GetMouseDwellTime=>{return Some(call(294,0)?.value);}
   WordStartPosition=>{return Some(call(295,0)?.value);}
   WordEndPosition=>{return Some(call(296,0)?.value);}
   IsRangeWord=>{return Some(call(297,0)?.value);}
   SetIdleStyling=>{call(298,0)?;}
   GetIdleStyling=>{return Some(call(299,0)?.value);}
   SetWrapMode=>{if (call(300,0)?.value)!=0{call(301,0)?;call(302,0)?;call(303,0)?;call(304,0)?;}}
   GetWrapMode=>{return Some(call(305,0)?.value);}
   SetWrapVisualFlags=>{if (call(306,0)?.value)!=0{call(307,0)?;call(308,0)?;}}
   GetWrapVisualFlags=>{return Some(call(309,0)?.value);}
   SetWrapVisualFlagsLocation=>{if (call(310,0)?.value)!=0{call(311,0)?;}}
   GetWrapVisualFlagsLocation=>{return Some(call(312,0)?.value);}
   SetWrapStartIndent=>{if (call(313,0)?.value)!=0{call(314,0)?;call(315,0)?;}}
   GetWrapStartIndent=>{return Some(call(316,0)?.value);}
   SetWrapIndentMode=>{if (call(317,0)?.value)!=0{call(318,0)?;call(319,0)?;}}
   GetWrapIndentMode=>{return Some(call(320,0)?.value);}
   SetLayoutCache=>{if (isize::from(call(321,0)?.value <= call(322,0)?.value))!=0{call(323,0)?;}}
   GetLayoutCache=>{return Some(call(324,0)?.value);}
   SetPositionCache=>{call(325,0)?;}
   GetPositionCache=>{return Some(call(326,0)?.value);}
   SetLayoutThreads=>{call(327,0)?;}
   GetLayoutThreads=>{return Some(call(328,0)?.value);}
   SetScrollWidth=>{call(329,0)?;if (isize::from((isize::from(((wparam as isize) as usize) > (0isize as usize)))!=0 && (isize::from(((wparam as isize) as usize) != (call(330,0)?.value as usize)))!=0))!=0{call(331,0)?;call(332,0)?;call(333,0)?;}}
   GetScrollWidth=>{return Some(call(334,0)?.value);}
   SetScrollWidthTracking=>{call(335,isize::from(wparam!=0))?;}
   GetScrollWidthTracking=>{return Some(call(336,0)?.value);}
   LinesJoin=>{call(337,0)?;}
   LinesSplit=>{call(338,0)?;}
   TextWidth=>{call(339,0)?;call(340,0)?;return Some(call(341,0)?.value);}
   TextHeight=>{call(342,0)?;return Some(call(343,0)?.value);}
   SetEndAtLastLine=>{call(344,0)?;if (isize::from(call(345,0)?.value != isize::from(((wparam as isize) as usize) != (0isize as usize))))!=0{{let value=isize::from(((wparam as isize) as usize) != (0isize as usize));call(346,value)?;}call(347,0)?;}}
   GetEndAtLastLine=>{return Some(call(348,0)?.value);}
   SetCaretSticky=>{call(349,0)?;if (isize::from(call(350,0)?.value <= call(351,0)?.value))!=0{call(352,0)?;}}
   GetCaretSticky=>{return Some(call(353,0)?.value);}
   ToggleCaretSticky=>{{let value=if (isize::from(call(354,0)?.value == call(355,0)?.value))!=0{call(356,0)?.value}else{call(357,0)?.value};call(358,value)?;}}
   GetColumn=>{return Some(call(359,0)?.value);}
   FindColumn=>{return Some(call(360,0)?.value);}
   SetHScrollBar=>{if (isize::from(call(361,0)?.value != isize::from(((wparam as isize) as usize) != (0isize as usize))))!=0{{let value=isize::from(((wparam as isize) as usize) != (0isize as usize));call(362,value)?;}call(363,0)?;call(364,0)?;}}
   GetHScrollBar=>{return Some(call(365,0)?.value);}
   SetVScrollBar=>{if (isize::from(call(366,0)?.value != isize::from(((wparam as isize) as usize) != (0isize as usize))))!=0{{let value=isize::from(((wparam as isize) as usize) != (0isize as usize));call(367,value)?;}call(368,0)?;call(369,0)?;if (call(370,0)?.value)!=0{call(371,0)?;}}}
   GetVScrollBar=>{return Some(call(372,0)?.value);}
   SetIndentationGuides=>{call(373,0)?;call(374,0)?;}
   GetIndentationGuides=>{return Some(call(375,0)?.value);}
   SetHighlightGuide=>{if (isize::from((isize::from(call(376,0)?.value != call(377,0)?.value))!=0 || (isize::from(((wparam as isize) as usize) > (0isize as usize)))!=0))!=0{call(378,0)?;call(379,0)?;}}
   GetHighlightGuide=>{return Some(call(380,0)?.value);}
   GetLineEndPosition=>{return Some(call(381,0)?.value);}
   SetCodePage=>{if (call(382,0)?.value)!=0&& (call(383,0)?.value)!=0{call(384,0)?;call(385,0)?;call(386,0)?;call(387,0)?;call(388,0)?;}}
   GetCodePage=>{return Some(call(389,0)?.value);}
   SetIMEInteraction=>{call(390,0)?;}
   GetIMEInteraction=>{return Some(call(391,0)?.value);}
   SetBidirectional=>{}
   GetBidirectional=>{return Some(call(392,0)?.value);}
   GetLineCharacterIndex=>{return Some(call(393,0)?.value);}
   AllocateLineCharacterIndex=>{call(394,0)?;}
   ReleaseLineCharacterIndex=>{call(395,0)?;}
   LineFromIndexPosition=>{return Some(call(396,0)?.value);}
   IndexPositionFromLine=>{return Some(call(397,0)?.value);}
   MarkerDefine=>{if (isize::from(((wparam as isize) as usize) <= (call(398,0)?.value as usize)))!=0{call(399,0)?;call(400,0)?;}call(401,0)?;call(402,0)?;}
   MarkerSymbolDefined=>{if (isize::from(((wparam as isize) as usize) <= (call(403,0)?.value as usize)))!=0{return Some(call(404,0)?.value);}else{return Some(0isize);}}
   MarkerSetFore=>{if (isize::from(((wparam as isize) as usize) <= (call(405,0)?.value as usize)))!=0{call(406,0)?;}call(407,0)?;call(408,0)?;}
   MarkerSetBack=>{if (isize::from(((wparam as isize) as usize) <= (call(409,0)?.value as usize)))!=0{call(410,0)?;}call(411,0)?;call(412,0)?;}
   MarkerSetBackSelected=>{if (isize::from(((wparam as isize) as usize) <= (call(413,0)?.value as usize)))!=0{call(414,0)?;}call(415,0)?;call(416,0)?;}
   MarkerSetForeTranslucent=>{if (isize::from(((wparam as isize) as usize) <= (call(417,0)?.value as usize)))!=0{call(418,0)?;}call(419,0)?;call(420,0)?;}
   MarkerSetBackTranslucent=>{if (isize::from(((wparam as isize) as usize) <= (call(421,0)?.value as usize)))!=0{call(422,0)?;}call(423,0)?;call(424,0)?;}
   MarkerSetBackSelectedTranslucent=>{if (isize::from(((wparam as isize) as usize) <= (call(425,0)?.value as usize)))!=0{call(426,0)?;}call(427,0)?;call(428,0)?;}
   MarkerSetStrokeWidth=>{if (isize::from(((wparam as isize) as usize) <= (call(429,0)?.value as usize)))!=0{call(430,0)?;}call(431,0)?;call(432,0)?;}
   MarkerEnableHighlight=>{call(433,0)?;call(434,0)?;}
   MarkerSetAlpha=>{if (isize::from(((wparam as isize) as usize) <= (call(435,0)?.value as usize)))!=0{if (isize::from(call(436,0)?.value == call(437,0)?.value))!=0{call(438,0)?;call(439,0)?;}else{call(440,0)?;call(441,0)?;}}}
   MarkerSetLayer=>{if (isize::from(((wparam as isize) as usize) <= (call(442,0)?.value as usize)))!=0{call(443,0)?;}}
   MarkerGetLayer=>{if (isize::from(((wparam as isize) as usize) <= (call(444,0)?.value as usize)))!=0{return Some(call(445,0)?.value);}return Some(0isize);}
   MarkerAdd=>{let response=call(446,0)?;if response.returned!=0{return Some(response.value);}}
   MarkerAddSet=>{if (isize::from(lparam != 0isize))!=0{call(447,0)?;}}
   MarkerDelete=>{call(448,0)?;}
   MarkerDeleteAll=>{call(449,0)?;}
   MarkerGet=>{return Some(call(450,0)?.value);}
   MarkerNext=>{return Some(call(451,0)?.value);}
   MarkerPrevious=>{let response=call(452,0)?;if response.returned!=0{return Some(response.value);}}
   MarkerDefinePixmap=>{if (isize::from(((wparam as isize) as usize) <= (call(453,0)?.value as usize)))!=0{call(454,0)?;call(455,0)?;}call(456,0)?;call(457,0)?;}
   RGBAImageSetWidth=>{call(458,0)?;}
   RGBAImageSetHeight=>{call(459,0)?;}
   RGBAImageSetScale=>{call(460,0)?;}
   MarkerDefineRGBAImage=>{if (isize::from(((wparam as isize) as usize) <= (call(461,0)?.value as usize)))!=0{call(462,0)?;call(463,0)?;}call(464,0)?;call(465,0)?;}
   SetMarginTypeN=>{if (call(466,0)?.value)!=0{call(467,0)?;call(468,0)?;}}
   GetMarginTypeN=>{if (call(469,0)?.value)!=0{return Some(call(470,0)?.value);}else{return Some(0isize);}}
   SetMarginWidthN=>{if (call(471,0)?.value)!=0&& (isize::from(call(472,0)?.value != lparam))!=0{call(473,0)?;call(474,0)?;call(475,0)?;}}
   GetMarginWidthN=>{if (call(476,0)?.value)!=0{return Some(call(477,0)?.value);}else{return Some(0isize);}}
   SetMarginMaskN=>{if (call(478,0)?.value)!=0{call(479,0)?;call(480,0)?;}}
   GetMarginMaskN=>{if (call(481,0)?.value)!=0{return Some(call(482,0)?.value);}else{return Some(0isize);}}
   SetMarginSensitiveN=>{if (call(483,0)?.value)!=0{{let value=isize::from(lparam != 0isize);call(484,value)?;}call(485,0)?;}}
   GetMarginSensitiveN=>{if (call(486,0)?.value)!=0{return Some(if (call(487,0)?.value)!=0{1isize}else{0isize});}else{return Some(0isize);}}
   SetMarginCursorN=>{if (call(488,0)?.value)!=0{call(489,0)?;}}
   GetMarginCursorN=>{if (call(490,0)?.value)!=0{return Some(call(491,0)?.value);}else{return Some(0isize);}}
   SetMarginBackN=>{if (call(492,0)?.value)!=0{call(493,0)?;call(494,0)?;}}
   GetMarginBackN=>{if (call(495,0)?.value)!=0{return Some(call(496,0)?.value);}else{return Some(0isize);}}
   SetMargins=>{if (isize::from(((wparam as isize) as usize) < (1000isize as usize)))!=0{call(497,0)?;}}
   GetMargins=>{return Some(call(498,0)?.value);}
   StyleClearAll=>{call(499,0)?;call(500,0)?;}
   StyleSetFore|StyleSetBack|StyleSetBold|StyleSetWeight|StyleSetStretch|StyleSetItalic|StyleSetEOLFilled|StyleSetSize|StyleSetSizeFractional|StyleSetFont|StyleSetUnderline|StyleSetCase|StyleSetCharacterSet|StyleSetVisible|StyleSetChangeable|StyleSetHotSpot|StyleSetCheckMonospaced|StyleSetInvisibleRepresentation=>{call(501,0)?;}
   StyleGetFore|StyleGetBack|StyleGetBold|StyleGetWeight|StyleGetStretch|StyleGetItalic|StyleGetEOLFilled|StyleGetSize|StyleGetSizeFractional|StyleGetFont|StyleGetUnderline|StyleGetCase|StyleGetCharacterSet|StyleGetVisible|StyleGetChangeable|StyleGetHotSpot|StyleGetCheckMonospaced|StyleGetInvisibleRepresentation=>{return Some(call(502,0)?.value);}
   StyleResetDefault=>{call(503,0)?;call(504,0)?;}
   SetElementColour=>{if (call(505,0)?.value)!=0{call(506,0)?;}}
   GetElementColour=>{return Some(call(507,0)?.value);}
   ResetElementColour=>{if (call(508,0)?.value)!=0{call(509,0)?;}}
   GetElementIsSet=>{return Some(call(510,0)?.value);}
   GetElementAllowsTranslucent=>{return Some(call(511,0)?.value);}
   GetElementBaseColour=>{return Some(call(512,0)?.value);}
   SetFontLocale=>{if (lparam)!=0{call(513,0)?;call(514,0)?;}}
   GetFontLocale=>{return Some(call(515,0)?.value);}
   SetLineState=>{return Some(call(516,0)?.value);}
   GetLineState=>{return Some(call(517,0)?.value);}
   GetMaxLineState=>{return Some(call(518,0)?.value);}
   GetCaretLineVisible=>{return Some(if (call(519,0)?.value)!=0{1isize}else{0isize});}
   SetCaretLineVisible=>{if (wparam as isize)!=0{if (isize::from(!((call(520,0)?.value)!=0)))!=0{call(521,0)?;call(522,0)?;}}else{if (call(523,0)?.value)!=0{call(524,0)?;}}}
   GetCaretLineVisibleAlways=>{return Some(call(525,0)?.value);}
   SetCaretLineVisibleAlways=>{call(526,isize::from(wparam!=0))?;call(527,0)?;}
   GetCaretLineHighlightSubLine=>{return Some(call(528,0)?.value);}
   SetCaretLineHighlightSubLine=>{call(529,isize::from(wparam!=0))?;call(530,0)?;}
   GetCaretLineFrame=>{return Some(call(531,0)?.value);}
   SetCaretLineFrame=>{call(532,0)?;}
   GetCaretLineBack=>{return Some(call(533,0)?.value);}
   SetCaretLineBack=>{call(534,0)?;call(535,0)?;}
   GetCaretLineLayer=>{return Some(call(536,0)?.value);}
   SetCaretLineLayer=>{if (isize::from(call(537,0)?.value != call(538,0)?.value))!=0{call(539,0)?;call(540,0)?;call(541,0)?;}}
   GetCaretLineBackAlpha=>{if (isize::from(call(542,0)?.value == call(543,0)?.value))!=0{return Some(call(544,0)?.value);}return Some(call(545,0)?.value);}
   SetCaretLineBackAlpha=>{let response=call(546,0)?;if response.returned!=0{return Some(response.value);}}
   VisibleFromDocLine=>{return Some(call(547,0)?.value);}
   DocLineFromVisible=>{return Some(call(548,0)?.value);}
   WrapCount=>{return Some(call(549,0)?.value);}
   SetFoldLevel=>{let response=call(550,0)?;if response.returned!=0{return Some(response.value);}}
   GetFoldLevel=>{return Some(call(551,0)?.value);}
   GetLastChild=>{return Some(call(552,0)?.value);}
   GetFoldParent=>{return Some(call(553,0)?.value);}
   ShowLines=>{call(554,0)?;call(555,0)?;call(556,0)?;}
   HideLines=>{call(557,0)?;call(558,0)?;call(559,0)?;}
   GetLineVisible=>{return Some(call(560,0)?.value);}
   GetAllLinesVisible=>{return Some(if (call(561,0)?.value)!=0{0isize}else{1isize});}
   SetFoldExpanded=>{call(562,0)?;}
   GetFoldExpanded=>{return Some(call(563,0)?.value);}
   SetAutomaticFold=>{call(564,0)?;}
   GetAutomaticFold=>{return Some(call(565,0)?.value);}
   SetFoldFlags=>{call(566,0)?;call(567,0)?;}
   ToggleFoldShowText=>{call(568,0)?;call(569,0)?;}
   FoldDisplayTextSetStyle=>{call(570,0)?;call(571,0)?;}
   FoldDisplayTextGetStyle=>{return Some(call(572,0)?.value);}
   SetDefaultFoldDisplayText=>{call(573,0)?;call(574,0)?;}
   GetDefaultFoldDisplayText=>{return Some(call(575,0)?.value);}
   ToggleFold=>{call(576,0)?;}
   FoldLine=>{call(577,0)?;}
   FoldChildren=>{call(578,0)?;}
   FoldAll=>{call(579,0)?;}
   ExpandChildren=>{call(580,0)?;}
   ContractedFoldNext=>{return Some(call(581,0)?.value);}
   EnsureVisible=>{call(582,0)?;}
   EnsureVisibleEnforcePolicy=>{call(583,0)?;}
   ScrollRange=>{call(584,0)?;}
   SearchAnchor=>{call(585,0)?;}
   SearchNext|SearchPrev=>{return Some(call(586,0)?.value);}
   SetXCaretPolicy=>{call(587,0)?;}
   SetYCaretPolicy=>{call(588,0)?;}
   SetVisiblePolicy=>{call(589,0)?;}
   LinesOnScreen=>{return Some(call(590,0)?.value);}
   SetSelFore=>{call(591,0)?;call(592,0)?;call(593,0)?;}
   SetSelBack=>{if (wparam as isize)!=0{call(594,0)?;call(595,0)?;}else{call(596,0)?;call(597,0)?;}call(598,0)?;}
   SetSelAlpha=>{let response=call(599,0)?;if response.returned!=0{return Some(response.value);}}
   GetSelAlpha=>{if (isize::from(call(600,0)?.value == call(601,0)?.value))!=0{return Some(call(602,0)?.value);}return Some(call(603,0)?.value);}
   GetSelEOLFilled=>{return Some(call(604,0)?.value);}
   SetSelEOLFilled=>{call(605,isize::from(wparam!=0))?;call(606,0)?;}
   SetWhitespaceFore=>{if (call(607,0)?.value)!=0{call(608,0)?;}}
   SetWhitespaceBack=>{if (call(609,0)?.value)!=0{call(610,0)?;}}
   SetSelectionLayer=>{if (isize::from(call(611,0)?.value != call(612,0)?.value))!=0{call(613,0)?;call(614,0)?;call(615,0)?;}}
   GetSelectionLayer=>{return Some(call(616,0)?.value);}
   SetCaretFore=>{call(617,0)?;call(618,0)?;}
   GetCaretFore=>{return Some(call(619,0)?.value);}
   SetCaretStyle=>{let response=call(620,0)?;if response.returned!=0{return Some(response.value);}}
   GetCaretStyle=>{return Some(call(621,0)?.value);}
   SetCaretWidth=>{let response=call(622,0)?;if response.returned!=0{return Some(response.value);}}
   GetCaretWidth=>{return Some(call(623,0)?.value);}
   AssignCmdKey=>{call(624,0)?;}
   ClearCmdKey=>{call(625,0)?;}
   ClearAllCmdKeys=>{call(626,0)?;}
   IndicSetStyle=>{if (isize::from(((wparam as isize) as usize) <= (call(627,0)?.value as usize)))!=0&& (call(628,0)?.value)!=0{call(629,0)?;}}
   IndicGetStyle=>{return Some(if (isize::from(((wparam as isize) as usize) <= (call(630,0)?.value as usize)))!=0{call(631,0)?.value}else{0isize});}
   IndicSetFore=>{if (isize::from(((wparam as isize) as usize) <= (call(632,0)?.value as usize)))!=0&& (call(633,0)?.value)!=0{call(634,0)?;}}
   IndicGetFore=>{return Some(if (isize::from(((wparam as isize) as usize) <= (call(635,0)?.value as usize)))!=0{call(636,0)?.value}else{0isize});}
   IndicSetHoverStyle=>{if (isize::from(((wparam as isize) as usize) <= (call(637,0)?.value as usize)))!=0{call(638,0)?;}}
   IndicGetHoverStyle=>{return Some(if (isize::from(((wparam as isize) as usize) <= (call(639,0)?.value as usize)))!=0{call(640,0)?.value}else{0isize});}
   IndicSetHoverFore=>{if (isize::from(((wparam as isize) as usize) <= (call(641,0)?.value as usize)))!=0{call(642,0)?;}}
   IndicGetHoverFore=>{return Some(if (isize::from(((wparam as isize) as usize) <= (call(643,0)?.value as usize)))!=0{call(644,0)?.value}else{0isize});}
   IndicSetFlags=>{if (isize::from(((wparam as isize) as usize) <= (call(645,0)?.value as usize)))!=0{call(646,0)?;}}
   IndicGetFlags=>{return Some(if (isize::from(((wparam as isize) as usize) <= (call(647,0)?.value as usize)))!=0{call(648,0)?.value}else{0isize});}
   IndicSetUnder=>{if (isize::from(((wparam as isize) as usize) <= (call(649,0)?.value as usize)))!=0{call(650,0)?;}}
   IndicGetUnder=>{return Some(if (isize::from(((wparam as isize) as usize) <= (call(651,0)?.value as usize)))!=0{call(652,0)?.value}else{0isize});}
   IndicSetAlpha=>{if (isize::from((isize::from(((wparam as isize) as usize) <= (call(653,0)?.value as usize)))!=0 && ({let value=lparam;isize::from((0..=255).contains(&value))})!=0))!=0{call(654,0)?;}}
   IndicGetAlpha=>{return Some(if (isize::from(((wparam as isize) as usize) <= (call(655,0)?.value as usize)))!=0{call(656,0)?.value}else{0isize});}
   IndicSetOutlineAlpha=>{if (isize::from((isize::from(((wparam as isize) as usize) <= (call(657,0)?.value as usize)))!=0 && ({let value=lparam;isize::from((0..=255).contains(&value))})!=0))!=0{call(658,0)?;}}
   IndicGetOutlineAlpha=>{return Some(if (isize::from(((wparam as isize) as usize) <= (call(659,0)?.value as usize)))!=0{call(660,0)?.value}else{0isize});}
   IndicSetStrokeWidth=>{if (isize::from((isize::from(((wparam as isize) as usize) <= (call(661,0)?.value as usize)))!=0 && (isize::from((isize::from(lparam >= 0isize))!=0 && (isize::from(lparam <= call(662,0)?.value))!=0))!=0))!=0{call(663,0)?;}}
   IndicGetStrokeWidth=>{if (isize::from(((wparam as isize) as usize) <= (call(664,0)?.value as usize)))!=0{return Some(call(665,0)?.value);}}
   SetIndicatorCurrent=>{call(666,0)?;}
   GetIndicatorCurrent=>{return Some(call(667,0)?.value);}
   SetIndicatorValue=>{call(668,0)?;}
   GetIndicatorValue=>{return Some(call(669,0)?.value);}
   IndicatorFillRange=>{call(670,0)?;}
   IndicatorClearRange=>{call(671,0)?;}
   IndicatorAllOnFor=>{return Some(call(672,0)?.value);}
   IndicatorValueAt=>{return Some(call(673,0)?.value);}
   IndicatorStart=>{return Some(call(674,0)?.value);}
   IndicatorEnd=>{return Some(call(675,0)?.value);}
   LineDown|LineDownExtend|ParaDown|ParaDownExtend|LineUp|LineUpExtend|ParaUp|ParaUpExtend|CharLeft|CharLeftExtend|CharRight|CharRightExtend|WordLeft|WordLeftExtend|WordRight|WordRightExtend|WordLeftEnd|WordLeftEndExtend|WordRightEnd|WordRightEndExtend|Home|HomeExtend|LineEnd|LineEndExtend|HomeWrap|HomeWrapExtend|LineEndWrap|LineEndWrapExtend|DocumentStart|DocumentStartExtend|DocumentEnd|DocumentEndExtend|ScrollToStart|ScrollToEnd|StutteredPageUp|StutteredPageUpExtend|StutteredPageDown|StutteredPageDownExtend|PageUp|PageUpExtend|PageDown|PageDownExtend|EditToggleOvertype|Cancel|DeleteBack|Tab|LineIndent|BackTab|LineDedent|NewLine|FormFeed|VCHome|VCHomeExtend|VCHomeWrap|VCHomeWrapExtend|VCHomeDisplay|VCHomeDisplayExtend|ZoomIn|ZoomOut|DelWordLeft|DelWordRight|DelWordRightEnd|DelLineLeft|DelLineRight|LineCopy|LineCut|LineDelete|LineTranspose|LineReverse|LineDuplicate|LowerCase|UpperCase|LineScrollDown|LineScrollUp|WordPartLeft|WordPartLeftExtend|WordPartRight|WordPartRightExtend|DeleteBackNotLine|HomeDisplay|HomeDisplayExtend|LineEndDisplay|LineEndDisplayExtend|LineDownRectExtend|LineUpRectExtend|CharLeftRectExtend|CharRightRectExtend|HomeRectExtend|VCHomeRectExtend|LineEndRectExtend|PageUpRectExtend|PageDownRectExtend|SelectionDuplicate=>{return Some(call(676,0)?.value);}
   BraceHighlight=>{call(677,0)?;}
   BraceHighlightIndicator=>{if (isize::from((isize::from(lparam >= 0isize))!=0 && (isize::from((call(678,0)?.value as usize) <= (call(679,0)?.value as usize)))!=0))!=0{{let value=isize::from(((wparam as isize) as usize) != (0isize as usize));call(680,value)?;}call(681,0)?;}}
   BraceBadLight=>{call(682,0)?;}
   BraceBadLightIndicator=>{if (isize::from((isize::from(lparam >= 0isize))!=0 && (isize::from((call(683,0)?.value as usize) <= (call(684,0)?.value as usize)))!=0))!=0{{let value=isize::from(((wparam as isize) as usize) != (0isize as usize));call(685,value)?;}call(686,0)?;}}
   BraceMatch=>{return Some(call(687,0)?.value);}
   BraceMatchNext=>{return Some(call(688,0)?.value);}
   GetViewEOL=>{return Some(call(689,0)?.value);}
   SetViewEOL=>{call(690,0)?;}
   SetZoom=>{if (call(691,0)?.value)!=0{call(692,0)?;}}
   GetZoom=>{return Some(call(693,0)?.value);}
   GetEdgeColumn=>{return Some(call(694,0)?.value);}
   SetEdgeColumn=>{call(695,0)?;}
   GetEdgeMode=>{return Some(call(696,0)?.value);}
   SetEdgeMode=>{call(697,0)?;}
   GetEdgeColour=>{return Some(call(698,0)?.value);}
   SetEdgeColour=>{call(699,0)?;}
   MultiEdgeAddLine=>{call(700,0)?;call(701,0)?;}
   MultiEdgeClearAll=>{call(702,0)?;call(703,0)?;}
   GetMultiEdgeColumn=>{let response=call(704,0)?;if response.returned!=0{return Some(response.value);}}
   GetAccessibility=>{return Some(call(705,0)?.value);}
   SetAccessibility=>{}
   GetDocPointer=>{return Some(call(706,0)?.value);}
   SetDocPointer=>{call(707,0)?;call(708,0)?;return Some(call(709,0)?.value);}
   CreateDocument=>{let response=call(710,0)?;if response.returned!=0{return Some(response.value);}}
   AddRefDocument=>{call(711,0)?;}
   ReleaseDocument=>{call(712,0)?;}
   GetDocumentOptions=>{return Some(call(713,0)?.value);}
   CreateLoader=>{let response=call(714,0)?;if response.returned!=0{return Some(response.value);}}
   SetModEventMask=>{call(715,0)?;return Some(call(716,0)?.value);}
   GetModEventMask=>{return Some(call(717,0)?.value);}
   SetCommandEvents=>{call(718,0)?;return Some(call(719,0)?.value);}
   GetCommandEvents=>{return Some(call(720,0)?.value);}
   ConvertEOLs=>{call(721,0)?;call(722,0)?;return Some(call(723,0)?.value);}
   SetLengthForEncode=>{call(724,0)?;return Some(call(725,0)?.value);}
   SelectionIsRectangle=>{return Some(if (isize::from(call(726,0)?.value == call(727,0)?.value))!=0{1isize}else{0isize});}
   SetSelectionMode=>{call(728,0)?;}
   ChangeSelectionMode=>{call(729,0)?;}
   GetSelectionMode=>{let response=call(730,0)?;if response.returned!=0{return Some(response.value);}}
   SetMoveExtendsSelection=>{call(731,isize::from(wparam!=0))?;}
   GetMoveExtendsSelection=>{return Some(call(732,0)?.value);}
   GetLineSelStartPosition|GetLineSelEndPosition=>{let response=call(733,0)?;if response.returned!=0{return Some(response.value);}}
   SetOvertype=>{if (isize::from(call(734,0)?.value != isize::from(((wparam as isize) as usize) != (0isize as usize))))!=0{{let value=isize::from(((wparam as isize) as usize) != (0isize as usize));call(735,value)?;}call(736,0)?;call(737,0)?;call(738,0)?;}}
   GetOvertype=>{return Some(if (call(739,0)?.value)!=0{1isize}else{0isize});}
   SetFocus=>{call(740,isize::from(wparam!=0))?;}
   GetFocus=>{return Some(call(741,0)?.value);}
   SetStatus=>{call(742,0)?;}
   GetStatus=>{return Some(call(743,0)?.value);}
   SetMouseDownCaptures=>{call(744,isize::from(wparam!=0))?;}
   GetMouseDownCaptures=>{return Some(call(745,0)?.value);}
   SetMouseWheelCaptures=>{call(746,isize::from(wparam!=0))?;}
   GetMouseWheelCaptures=>{return Some(call(747,0)?.value);}
   SetCursor=>{call(748,0)?;call(749,0)?;}
   GetCursor=>{return Some(call(750,0)?.value);}
   SetControlCharSymbol=>{call(751,0)?;}
   GetControlCharSymbol=>{return Some(call(752,0)?.value);}
   SetRepresentation=>{call(753,0)?;}
   GetRepresentation=>{let response=call(754,0)?;if response.returned!=0{return Some(response.value);}}
   ClearRepresentation=>{call(755,0)?;}
   ClearAllRepresentations=>{call(756,0)?;}
   SetRepresentationAppearance=>{call(757,0)?;}
   GetRepresentationAppearance=>{let response=call(758,0)?;if response.returned!=0{return Some(response.value);}}
   SetRepresentationColour=>{call(759,0)?;}
   GetRepresentationColour=>{let response=call(760,0)?;if response.returned!=0{return Some(response.value);}}
   StartRecord=>{call(761,0)?;return Some(call(762,0)?.value);}
   StopRecord=>{call(763,0)?;return Some(call(764,0)?.value);}
   MoveCaretInsideView=>{call(765,0)?;}
   SetFoldMarginColour=>{call(766,0)?;}
   SetFoldMarginHiColour=>{call(767,0)?;}
   SetHotspotActiveFore=>{if (call(768,0)?.value)!=0{call(769,0)?;}}
   GetHotspotActiveFore=>{return Some(call(770,0)?.value);}
   SetHotspotActiveBack=>{if (call(771,0)?.value)!=0{call(772,0)?;}}
   GetHotspotActiveBack=>{return Some(call(773,0)?.value);}
   SetHotspotActiveUnderline=>{call(774,isize::from(wparam!=0))?;call(775,0)?;}
   GetHotspotActiveUnderline=>{return Some(if (call(776,0)?.value)!=0{1isize}else{0isize});}
   SetHotspotSingleLine=>{call(777,isize::from(wparam!=0))?;call(778,0)?;}
   GetHotspotSingleLine=>{return Some(if (call(779,0)?.value)!=0{1isize}else{0isize});}
   SetPasteConvertEndings=>{call(780,isize::from(wparam!=0))?;}
   GetPasteConvertEndings=>{return Some(if (call(781,0)?.value)!=0{1isize}else{0isize});}
   GetCharacterPointer=>{return Some(call(782,0)?.value);}
   GetRangePointer=>{return Some(call(783,0)?.value);}
   GetGapPosition=>{return Some(call(784,0)?.value);}
   SetChangeHistory=>{call(785,0)?;call(786,0)?;}
   GetChangeHistory=>{return Some(call(787,0)?.value);}
   SetUndoSelectionHistory=>{call(788,0)?;}
   GetUndoSelectionHistory=>{return Some(call(789,0)?.value);}
   SetSelectionSerialized=>{call(790,0)?;}
   GetSelectionSerialized=>{let response=call(791,0)?;if response.returned!=0{return Some(response.value);}}
   SetExtraAscent=>{call(792,0)?;call(793,0)?;}
   GetExtraAscent=>{return Some(call(794,0)?.value);}
   SetExtraDescent=>{call(795,0)?;call(796,0)?;}
   GetExtraDescent=>{return Some(call(797,0)?.value);}
   MarginSetStyleOffset=>{call(798,0)?;call(799,0)?;}
   MarginGetStyleOffset=>{return Some(call(800,0)?.value);}
   SetMarginOptions=>{call(801,0)?;}
   GetMarginOptions=>{return Some(call(802,0)?.value);}
   MarginSetText=>{call(803,0)?;}
   MarginGetText=>{let response=call(804,0)?;if response.returned!=0{return Some(response.value);}}
   MarginSetStyle=>{call(805,0)?;}
   MarginGetStyle=>{let response=call(806,0)?;if response.returned!=0{return Some(response.value);}}
   MarginSetStyles=>{call(807,0)?;}
   MarginGetStyles=>{let response=call(808,0)?;if response.returned!=0{return Some(response.value);}}
   MarginTextClearAll=>{call(809,0)?;}
   AnnotationSetText=>{call(810,0)?;}
   AnnotationGetText=>{let response=call(811,0)?;if response.returned!=0{return Some(response.value);}}
   AnnotationGetStyle=>{let response=call(812,0)?;if response.returned!=0{return Some(response.value);}}
   AnnotationSetStyle=>{call(813,0)?;}
   AnnotationSetStyles=>{call(814,0)?;}
   AnnotationGetStyles=>{let response=call(815,0)?;if response.returned!=0{return Some(response.value);}}
   AnnotationGetLines=>{return Some(call(816,0)?.value);}
   AnnotationClearAll=>{call(817,0)?;}
   AnnotationSetVisible=>{call(818,0)?;}
   AnnotationGetVisible=>{return Some(call(819,0)?.value);}
   AnnotationSetStyleOffset=>{call(820,0)?;call(821,0)?;}
   AnnotationGetStyleOffset=>{return Some(call(822,0)?.value);}
   EOLAnnotationSetText=>{call(823,0)?;}
   EOLAnnotationGetText=>{let response=call(824,0)?;if response.returned!=0{return Some(response.value);}}
   EOLAnnotationGetStyle=>{let response=call(825,0)?;if response.returned!=0{return Some(response.value);}}
   EOLAnnotationSetStyle=>{call(826,0)?;}
   EOLAnnotationClearAll=>{call(827,0)?;}
   EOLAnnotationSetVisible=>{call(828,0)?;}
   EOLAnnotationGetVisible=>{return Some(call(829,0)?.value);}
   EOLAnnotationSetStyleOffset=>{call(830,0)?;call(831,0)?;}
   EOLAnnotationGetStyleOffset=>{return Some(call(832,0)?.value);}
   ReleaseAllExtendedStyles=>{call(833,0)?;}
   AllocateExtendedStyles=>{return Some(call(834,0)?.value);}
   SupportsFeature=>{return Some(call(835,0)?.value);}
   AddUndoAction=>{call(836,0)?;}
   SetMouseSelectionRectangularSwitch=>{call(837,isize::from(wparam!=0))?;}
   GetMouseSelectionRectangularSwitch=>{return Some(call(838,0)?.value);}
   SetMultipleSelection=>{call(839,isize::from(wparam!=0))?;call(840,0)?;}
   GetMultipleSelection=>{return Some(call(841,0)?.value);}
   SetAdditionalSelectionTyping=>{call(842,isize::from(wparam!=0))?;call(843,0)?;}
   GetAdditionalSelectionTyping=>{return Some(call(844,0)?.value);}
   SetMultiPaste=>{call(845,0)?;}
   GetMultiPaste=>{return Some(call(846,0)?.value);}
   SetAdditionalCaretsBlink=>{call(847,isize::from(wparam!=0))?;call(848,0)?;}
   GetAdditionalCaretsBlink=>{return Some(call(849,0)?.value);}
   SetAdditionalCaretsVisible=>{call(850,isize::from(wparam!=0))?;call(851,0)?;}
   GetAdditionalCaretsVisible=>{return Some(call(852,0)?.value);}
   GetSelections=>{return Some(call(853,0)?.value);}
   GetSelectionEmpty=>{return Some(call(854,0)?.value);}
   ClearSelections=>{call(855,0)?;call(856,0)?;call(857,0)?;}
   SetSelection=>{call(858,0)?;call(859,0)?;}
   AddSelection=>{call(860,0)?;call(861,0)?;call(862,0)?;}
   SelectionFromPoint=>{return Some(call(863,0)?.value);}
   DropSelectionN=>{call(864,0)?;}
   SetMainSelection=>{call(865,0)?;call(866,0)?;call(867,0)?;}
   GetMainSelection=>{return Some(call(868,0)?.value);}
   SetSelectionNCaret|SetSelectionNAnchor|SetSelectionNCaretVirtualSpace|SetSelectionNAnchorVirtualSpace|SetSelectionNStart|SetSelectionNEnd=>{call(869,0)?;}
   GetSelectionNCaret=>{return Some(call(870,0)?.value);}
   GetSelectionNAnchor=>{return Some(call(871,0)?.value);}
   GetSelectionNCaretVirtualSpace=>{return Some(call(872,0)?.value);}
   GetSelectionNAnchorVirtualSpace=>{return Some(call(873,0)?.value);}
   GetSelectionNStart=>{return Some(call(874,0)?.value);}
   GetSelectionNStartVirtualSpace=>{return Some(call(875,0)?.value);}
   GetSelectionNEnd=>{return Some(call(876,0)?.value);}
   GetSelectionNEndVirtualSpace=>{return Some(call(877,0)?.value);}
   SetRectangularSelectionCaret=>{if (isize::from(!((call(878,0)?.value)!=0)))!=0{call(879,0)?;}call(880,0)?;call(881,0)?;call(882,0)?;call(883,0)?;}
   GetRectangularSelectionCaret=>{return Some(call(884,0)?.value);}
   SetRectangularSelectionAnchor=>{if (isize::from(!((call(885,0)?.value)!=0)))!=0{call(886,0)?;}call(887,0)?;call(888,0)?;call(889,0)?;call(890,0)?;}
   GetRectangularSelectionAnchor=>{return Some(call(891,0)?.value);}
   SetRectangularSelectionCaretVirtualSpace=>{if (isize::from(!((call(892,0)?.value)!=0)))!=0{call(893,0)?;}call(894,0)?;call(895,0)?;call(896,0)?;call(897,0)?;}
   GetRectangularSelectionCaretVirtualSpace=>{return Some(call(898,0)?.value);}
   SetRectangularSelectionAnchorVirtualSpace=>{if (isize::from(!((call(899,0)?.value)!=0)))!=0{call(900,0)?;}call(901,0)?;call(902,0)?;call(903,0)?;call(904,0)?;}
   GetRectangularSelectionAnchorVirtualSpace=>{return Some(call(905,0)?.value);}
   SetVirtualSpaceOptions=>{call(906,0)?;}
   GetVirtualSpaceOptions=>{return Some(call(907,0)?.value);}
   SetAdditionalSelFore=>{call(908,0)?;call(909,0)?;}
   SetAdditionalSelBack=>{call(910,0)?;call(911,0)?;}
   SetAdditionalSelAlpha=>{call(912,0)?;call(913,0)?;}
   GetAdditionalSelAlpha=>{if (isize::from(call(914,0)?.value == call(915,0)?.value))!=0{return Some(call(916,0)?.value);}return Some(call(917,0)?.value);}
   SetAdditionalCaretFore=>{call(918,0)?;call(919,0)?;}
   GetAdditionalCaretFore=>{return Some(call(920,0)?.value);}
   RotateSelection=>{call(921,0)?;call(922,0)?;}
   SwapMainAnchorCaret=>{call(923,0)?;call(924,0)?;}
   MultipleSelectAddNext=>{call(925,0)?;}
   MultipleSelectAddEach=>{call(926,0)?;}
   ChangeLexerState=>{call(927,0)?;}
   SetIdentifier=>{call(928,0)?;}
   GetIdentifier=>{return Some(call(929,0)?.value);}
   SetTechnology=>{}
   GetTechnology=>{return Some(call(930,0)?.value);}
   CountCharacters=>{return Some(call(931,0)?.value);}
   CountCodeUnits=>{return Some(call(932,0)?.value);}
   2283=>{if call(4,0)?.value!=0{return Some((call(5,0)?.value==2) as isize);}return Some(call(3,0)?.value);}
   2284=>{if call(4,0)?.value!=0{if call(6,0)?.value!=0{call(8,0)?;}}else{return Some(call(3,0)?.value);}}
   2090=>{if call(4,0)?.value!=0{call(7,0)?;}else{return Some(call(3,0)?.value);}}
   2091=>{if call(4,0)?.value!=0{return Some(8);}return Some(call(3,0)?.value);}
   _=>return Some(call(3,0)?.value),
  }
  call(2,0)?;Some(0)
 };run().unwrap_or(0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_dispatch_scoped(context:*mut c_void,callback:Callback,handler:u32,wparam:usize,lparam:isize)->Response{
 let call=|op,argument|{let mut response=Response::default();unsafe{callback(context,op,argument,&mut response)}.then_some(response)};
 let run=||->Option<Response>{match handler{
0=>{if lparam==0{return Some(Response{value:call(0,0)?.value,returned:1});}let length=(wparam as isize).min(call(1,0)?.value);call(2,length)?;call(3,length)?;Some(Response{value:length,returned:1})},
1=>{if lparam==0{return Some(Response{value:0,returned:1});}call(0,0)?;call(1,0)?;call(2,0)?;call(3,0)?;Some(Response{value:1,returned:1})},
2=>{call(0,0)?;if call(1,0)?.value==0{call(2,0)?;}call(3,0)?;Some(Response::default())},
3=>{let start=call(0,0)?.value;let end=call(1,0)?.value;let span=end.wrapping_sub(start);if lparam==0{return Some(Response{value:span,returned:1});}call(2,start)?;let length=span;call(3,length)?;Some(Response{value:length,returned:1})},
4=>{let mut start=wparam as isize;let mut end=lparam;if end<0{end=call(0,0)?.value;}
if start<0{start=end;}call(1,start)?;call(2,end)?;call(3,0)?;call(4,0)?;call(5,0)?;call(6,0)?;call(7,0)?;Some(Response::default())},
5=>{call(0,0)?;call(1,0)?;if lparam!=0{let length=call(2,0)?.value;if length!=0{call(3,length)?;}call(4,length)?;}Some(Response{value:call(5,0)?.value,returned:1})},
6=>{if lparam==0{return Some(Response{value:0,returned:1});}call(0,0)?;call(1,0)?;let inserted=call(2,0)?.value;let caret=call(3,0)?.value;call(4,caret.wrapping_add(inserted))?;call(5,0)?;call(6,0)?;Some(Response::default())},
7=>{call(0,0)?;Some(Response{value:call(1,0)?.value,returned:1})},
8=>{let position=call(0,0)?.value;let length=call(1,0)?.value;Some(Response{value:position.clamp(0,length),returned:1})},
9=>{let position=call(0,0)?.value;let length=call(1,0)?.value;Some(Response{value:position.clamp(0,length),returned:1})},
10=>{if lparam<0{return Some(Response{value:0,returned:1});}call(0,0)?;let x=call(1,0)?.value;let start=call(2,0)?.value;let width=call(3,0)?.value;Some(Response{value:x.wrapping_sub(start).wrapping_add(width),returned:1})},
11=>{if lparam<0{return Some(Response{value:0,returned:1});}call(0,0)?;Some(Response{value:call(1,0)?.value,returned:1})},
12=>{if lparam==0{return Some(Response{value:0,returned:1});}Some(Response{value:call(0,0)?.value,returned:1})},
13=>{if lparam==0{return Some(Response{value:0,returned:1});}Some(Response{value:call(0,0)?.value,returned:1})},
14=>{if lparam==0{return Some(Response{value:0,returned:1});}let inserted=call(0,0)?.value;let caret=call(1,0)?.value;call(2,caret.wrapping_add(inserted))?;Some(Response{value:0,returned:1})},
15=>{if lparam==0{return Some(Response{value:0,returned:1});}let mut position=wparam as isize;if position == -1{position=call(0,0)?.value;}call(1,position)?;let mut current=call(2,0)?.value;let inserted=call(3,position)?.value;if current>position{current=current.wrapping_add(inserted);}call(4,current)?;Some(Response{value:0,returned:1})},
16=>{call(0,0)?;Some(Response{value:call(1,0)?.value,returned:1})},
17=>{let position=wparam as isize;let caret=call(0,0)?.value;call(1,position)?;call(2,caret.max(position))?;Some(Response::default())},
18=>{let position=wparam as isize;let anchor=call(0,0)?.value;call(1,position)?;call(2,anchor.min(position))?;Some(Response::default())},
19=>{if lparam==0{return Some(Response{value:0,returned:1});}Some(Response{value:call(0,0)?.value,returned:1})},
20=>{if lparam==0{return Some(Response{value:0,returned:1});}Some(Response{value:call(0,0)?.value,returned:1})},
21=>{let line=call(0,0)?.value;let start=call(1,line)?.value;let end=call(2,line.wrapping_add(1))?.value;let span=end.wrapping_sub(start);if lparam==0{return Some(Response{value:span,returned:1});}call(3,start)?;let length=(span as usize).min(wparam) as isize;call(4,length)?;call(5,length)?;Some(Response{value:call(6,0)?.value.wrapping_sub(start),returned:1})},
22=>{if call(0,0)?.value!=0{call(1,0)?;}Some(Response::default())},
23=>{if call(0,0)?.value!=0{call(1,0)?;}Some(Response::default())},
24=>{Some(Response{value:call(0,0)?.value,returned:1})},
25=>{let mut line=wparam as isize;while line>=0{let marks=call(0,line)?.value;if marks&lparam!=0{return Some(Response{value:line,returned:1});}line-=1;}Some(Response{value:-1,returned:1})},
26=>{let layer=if call(0,0)?.value==call(1,0)?.value{call(2,0)?.value}else{call(3,0)?.value};call(4,layer)?;if call(5,0)?.value!=0{call(6,0)?;}call(7,0)?;Some(Response::default())},
27=>{let previous=call(0,0)?.value;if previous!=call(1,0)?.value{call(2,0)?;}Some(Response{value:previous,returned:1})},
28=>{let layer=if call(0,0)?.value==call(1,0)?.value{call(2,0)?.value}else{call(3,0)?.value};if call(4,0)?.value!=layer{call(5,layer)?;call(6,0)?;}call(7,0)?;call(8,0)?;call(9,0)?;call(10,0)?;call(11,0)?;Some(Response::default())},
29=>{let mut style=call(0,0)?.value;if style>call(1,0)?.value{style=call(2,0)?.value;}call(3,style)?;Some(Response::default())},
30=>{let width=call(0,0)?.value;call(1,width.clamp(0,20))?;Some(Response::default())},
31=>{if wparam>=call(0,0)?.value as usize{return Some(Response{value:-1,returned:1});}Some(Response{value:call(1,0)?.value,returned:1})},
32=>{call(0,0)?;call(1,0)?;call(2,0)?;call(3,0)?;Some(Response{value:call(4,0)?.value,returned:1})},
33=>{call(0,0)?;call(1,0)?;call(2,0)?;call(3,0)?;call(4,0)?;Some(Response{value:call(5,0)?.value,returned:1})},
34=>{let selection=call(0,0)?.value;if selection==call(1,0)?.value{return Some(Response{value:call(2,0)?.value,returned:1});}
if selection==call(3,0)?.value{return Some(Response{value:call(4,0)?.value,returned:1});}
if selection==call(5,0)?.value{return Some(Response{value:call(6,0)?.value,returned:1});}
if selection==call(7,0)?.value{return Some(Response{value:call(8,0)?.value,returned:1});}Some(Response{value:call(9,0)?.value,returned:1})},
35=>{call(0,0)?;let mut index=0usize;while index<call(1,0)?.value as usize{call(2,index as isize)?;if call(3,0)?.value!=0{if call(4,0)?.value==call(5,0)?.value{return Some(Response{value:call(6,0)?.value,returned:1});}return Some(Response{value:call(7,0)?.value,returned:1});}index+=1;}Some(Response{value:call(8,0)?.value,returned:1})},
36=>{call(0,0)?;if call(1,0)?.value!=0{return Some(Response{value:call(2,0)?.value,returned:1});}Some(Response{value:0,returned:1})},
37=>{call(0,0)?;if call(1,0)?.value!=0{return Some(Response{value:call(2,0)?.value,returned:1});}Some(Response{value:0,returned:1})},
38=>{call(0,0)?;if call(1,0)?.value!=0{return Some(Response{value:call(2,0)?.value,returned:1});}Some(Response{value:0,returned:1})},
39=>{call(0,0)?;Some(Response{value:call(1,0)?.value,returned:1})},
40=>{call(0,0)?;Some(Response{value:call(1,0)?.value,returned:1})},
41=>{call(0,0)?;Some(Response{value:call(1,0)?.value,returned:1})},
42=>{call(0,0)?;Some(Response{value:call(1,0)?.value,returned:1})},
43=>{call(0,0)?;Some(Response{value:call(1,0)?.value,returned:1})},
44=>{call(0,0)?;Some(Response{value:call(1,0)?.value,returned:1})},
45=>{call(0,0)?;Some(Response{value:call(1,0)?.value,returned:1})},
46=>{call(0,0)?;Some(Response{value:call(1,0)?.value,returned:1})},
47=>{call(0,0)?;Some(Response{value:call(1,0)?.value,returned:1})},
_=>None}};run().unwrap_or_default()
}
