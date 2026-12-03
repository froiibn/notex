//! ScintillaBase message routing and multi-action policy over typed native operations.
#![allow(non_upper_case_globals)]
use std::ffi::c_void;
#[allow(non_upper_case_globals,dead_code)]
mod message {include!(concat!(env!("OUT_DIR"),"/notex_editor_messages.rs"));}
type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,*mut isize)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_base_dispatch(context:*mut c_void,callback:Callback,message:i32,wparam:usize,lparam:isize)->isize {
 let call=|op,argument|{let mut result=0;unsafe{callback(context,op,argument,&mut result)}.then_some(result)};
 let run=||->Option<isize>{
  use message::*;
  match message {
   AutoCShow=>{call(2,0)?;call(3,0)?;}
   AutoCCancel=>{call(4,0)?;}
   AutoCActive=>{return call(5,0);}
   AutoCPosStart=>{return call(6,0);}
   AutoCComplete=>{call(7,0)?;}
   AutoCSetSeparator=>{call(8,0)?;}
   AutoCGetSeparator=>{return call(9,0);}
   AutoCStops=>{call(10,0)?;}
   AutoCSelect=>{call(11,0)?;}
   AutoCGetCurrent=>{return call(12,0);}
   AutoCGetCurrentText=>{return call(13,0);}
   AutoCSetCancelAtStart=>{call(14,isize::from(wparam!=0))?;}
   AutoCGetCancelAtStart=>{return call(15,0);}
   AutoCSetFillUps=>{call(16,0)?;}
   AutoCSetChooseSingle=>{call(17,isize::from(wparam!=0))?;}
   AutoCGetChooseSingle=>{return call(18,0);}
   AutoCSetIgnoreCase=>{call(19,isize::from(wparam!=0))?;}
   AutoCGetIgnoreCase=>{return call(20,0);}
   AutoCSetCaseInsensitiveBehaviour=>{call(21,0)?;}
   AutoCGetCaseInsensitiveBehaviour=>{return call(22,0);}
   AutoCSetMulti=>{call(23,0)?;}
   AutoCGetMulti=>{return call(24,0);}
   AutoCSetOrder=>{call(25,0)?;}
   AutoCGetOrder=>{return call(26,0);}
   UserListShow=>{call(27,0)?;call(28,0)?;}
   AutoCSetAutoHide=>{call(29,isize::from(wparam!=0))?;}
   AutoCGetAutoHide=>{return call(30,0);}
   AutoCSetOptions=>{call(31,0)?;}
   AutoCGetOptions=>{return call(32,0);}
   AutoCSetDropRestOfWord=>{call(33,isize::from(wparam!=0))?;}
   AutoCGetDropRestOfWord=>{return call(34,0);}
   AutoCSetMaxHeight=>{call(35,0)?;}
   AutoCGetMaxHeight=>{return call(36,0);}
   AutoCSetMaxWidth=>{call(37,0)?;}
   AutoCGetMaxWidth=>{return call(38,0);}
   AutoCSetStyle=>{call(39,0)?;call(40,0)?;}
   AutoCGetStyle=>{return call(41,0);}
   AutoCSetImageScale=>{call(42,((wparam as f32)/100.0f32).to_bits() as isize)?;}
   AutoCGetImageScale=>{return Some((f32::from_bits(call(43,0)? as u32)*100.0f32) as i32 as isize);}
   RegisterImage=>{call(44,0)?;}
   RegisterRGBAImage=>{call(45,0)?;}
   ClearRegisteredImages=>{call(46,0)?;}
   AutoCSetTypeSeparator=>{call(47,0)?;}
   AutoCGetTypeSeparator=>{return call(48,0);}
   CallTipShow=>{call(49,0)?;}
   CallTipCancel=>{call(50,0)?;}
   CallTipActive=>{return call(51,0);}
   CallTipPosStart=>{return call(52,0);}
   CallTipSetPosStart=>{call(53,0)?;}
   CallTipSetHlt=>{call(54,0)?;}
   CallTipSetBack=>{call(55,0)?;call(56,0)?;call(57,0)?;}
   CallTipSetFore=>{call(58,0)?;call(59,0)?;call(60,0)?;}
   CallTipSetForeHlt=>{call(61,0)?;call(62,0)?;}
   CallTipUseStyle=>{call(63,0)?;call(64,0)?;}
   CallTipSetPosition=>{call(65,isize::from(wparam!=0))?;call(66,0)?;}
   UsePopUp=>{call(67,0)?;}
   GetLexer=>{return call(68,0);}
   SetILexer=>{call(69,0)?;return Some(0);}
   Colourise=>{if call(70,0)?!=0{call(71,0)?;let end=if lparam == -1{call(72,0)?}else{lparam};call(73,end)?;}else{call(74,0)?;}call(75,0)?;}
   SetProperty=>{call(76,0)?;}
   GetProperty=>{return call(77,0);}
   GetPropertyExpanded=>{return call(78,0);}
   GetPropertyInt=>{return call(79,0);}
   SetKeyWords=>{call(80,0)?;}
   GetLexerLanguage=>{return call(81,0);}
   PrivateLexerCall=>{return call(82,0);}
   PropertyNames=>{return call(83,0);}
   PropertyType=>{return call(84,0);}
   DescribeProperty=>{return call(85,0);}
   DescribeKeyWordSets=>{return call(86,0);}
   GetLineEndTypesSupported=>{return call(87,0);}
   AllocateSubStyles=>{return call(88,0);}
   GetSubStylesStart=>{return call(89,0);}
   GetSubStylesLength=>{return call(90,0);}
   GetStyleFromSubStyle=>{return call(91,0);}
   GetPrimaryStyleFromStyle=>{return call(92,0);}
   FreeSubStyles=>{call(93,0)?;}
   SetIdentifiers=>{call(94,0)?;}
   DistanceToSecondaryStyles=>{return call(95,0);}
   GetSubStyleBases=>{return call(96,0);}
   GetNamedStyles=>{return call(97,0);}
   NameOfStyle=>{return call(98,0);}
   TagsOfStyle=>{return call(99,0);}
   DescriptionOfStyle=>{return call(100,0);}
   4011=>{if call(0,0)?!=0{return Some(8);}return call(1,0);}
   _=>return call(1,0),
  }
  Some(0)
 };run().unwrap_or(0)
}
