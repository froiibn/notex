//! Editor keyboard command routing over one-operation native callbacks.
//! Values are read at the original sequence point, including after notifications.
#![allow(non_upper_case_globals)]
use std::ffi::c_void;
#[allow(non_upper_case_globals,dead_code)]
mod message {include!(concat!(env!("OUT_DIR"),"/notex_editor_messages.rs"));}
pub type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut isize)->bool;
struct Editor{context:*mut c_void,callback:Callback}
impl Editor{
 fn call(&self,operation:u32,a:isize,b:isize)->Result<isize,()>{let mut result=0;if unsafe{(self.callback)(self.context,operation,a,b,&mut result)}{Ok(result)}else{Err(())}}
 fn command(&self,message:i32)->Result<i32,()>{
  use message::*;
  match message{
   LineDown|LineDownExtend|LineDownRectExtend=>{self.call(0,1,if message==LineDown{0}else if message==LineDownExtend{1}else{2})?;}
   LineUp|LineUpExtend|LineUpRectExtend=>{self.call(0,-1,if message==LineUp{0}else if message==LineUpExtend{1}else{2})?;}
   ParaDown|ParaDownExtend|ParaUp|ParaUpExtend=>{self.call(1,if matches!(message,ParaDown|ParaDownExtend){1}else{-1},isize::from(matches!(message,ParaDownExtend|ParaUpExtend)))?;}
   LineScrollDown|LineScrollUp=>{let top=self.call(43,0,0)?;self.call(42,top+if message==LineScrollDown{1}else{-1},0)?;self.call(3,0,0)?;}
   CharLeft|CharLeftExtend|CharLeftRectExtend|CharRight|CharRightExtend|CharRightRectExtend|
   WordLeft|WordLeftExtend|WordRight|WordRightExtend|WordLeftEnd|WordLeftEndExtend|WordRightEnd|WordRightEndExtend|
   WordPartLeft|WordPartLeftExtend|WordPartRight|WordPartRightExtend|
   Home|HomeExtend|HomeRectExtend|HomeDisplay|HomeDisplayExtend|HomeWrap|HomeWrapExtend|
   VCHome|VCHomeExtend|VCHomeRectExtend|VCHomeDisplay|VCHomeDisplayExtend|VCHomeWrap|VCHomeWrapExtend|
   LineEnd|LineEndExtend|LineEndRectExtend|LineEndDisplay|LineEndDisplayExtend|LineEndWrap|LineEndWrapExtend=>return Ok(self.call(4,message as isize,0)? as i32),
   DocumentStart|DocumentStartExtend|DocumentEnd|DocumentEndExtend=>{
    let position=if matches!(message,DocumentEnd|DocumentEndExtend){self.call(7,0,0)?}else{0};
    self.call(5,position,isize::from(matches!(message,DocumentStartExtend|DocumentEndExtend)))?;self.call(6,0,0)?;
   }
   StutteredPageUp|StutteredPageUpExtend|StutteredPageDown|StutteredPageDownExtend|PageUp|PageUpExtend|PageUpRectExtend|PageDown|PageDownExtend|PageDownRectExtend=>{
    let direction=if matches!(message,StutteredPageUp|StutteredPageUpExtend|PageUp|PageUpExtend|PageUpRectExtend){-1}else{1};
    let selection=if matches!(message,PageUpRectExtend|PageDownRectExtend){2}else{isize::from(matches!(message,StutteredPageUpExtend|StutteredPageDownExtend|PageUpExtend|PageDownExtend))};
    self.call(8,direction,selection|if matches!(message,StutteredPageUp|StutteredPageUpExtend|StutteredPageDown|StutteredPageDownExtend){4}else{0})?;
   }
   EditToggleOvertype=>{let over=self.call(10,0,0)?;self.call(9,isize::from(over==0),0)?;self.call(11,0,0)?;self.call(12,0,0)?;self.call(13,1,0)?;}
   Cancel=>{self.call(14,0,0)?;if self.call(15,0,0)?>1&&self.call(16,0,0)?==0{self.call(17,0,0)?;self.call(18,0,0)?;}}
   DeleteBack|DeleteBackNotLine=>{self.call(19,isize::from(message==DeleteBack),0)?;if matches!(self.call(20,0,0)?,0|2){self.call(6,0,0)?;}self.call(21,0,0)?;}
   Tab|LineIndent|BackTab|LineDedent=>{
    let forwards=matches!(message,Tab|LineIndent);self.call(22,isize::from(forwards),isize::from(matches!(message,LineIndent|LineDedent)))?;
    let sticky=self.call(20,0,0)?;if sticky==0||!forwards&&sticky==2{self.call(6,0,0)?;}self.call(21,0,0)?;self.call(12,0,0)?;
   }
   NewLine=>{self.call(23,0,0)?;}
   FormFeed=>{self.call(24,12,0)?;}
   ZoomIn|ZoomOut=>{let zoom=self.call(25,0,0)?;if message==ZoomIn&&zoom<60||message==ZoomOut&&zoom> -10{self.call(26,zoom+if message==ZoomIn{1}else{-1},0)?;self.call(27,0,0)?;self.call(28,0,0)?;}}
   DelWordLeft|DelWordRight|DelWordRightEnd|DelLineLeft|DelLineRight=>return Ok(self.call(29,message as isize,0)? as i32),
   LineCopy|LineCut=>{
    let start=self.call(30,0,0)?;let line_start=self.call(31,start,0)?;
    let end=self.call(30,1,0)?;let line_end=self.call(31,end,0)?;
    let start=self.call(32,line_start,0)?;let end=self.call(32,line_end+1,0)?;
    if message==LineCopy{self.call(33,start,end)?;}else{self.call(34,start,end)?;self.call(35,0,0)?;self.call(6,0,0)?;}
   }
   LineDelete=>{self.call(36,0,0)?;}
   LineTranspose=>{self.call(37,0,0)?;}
   LineReverse=>{self.call(38,0,0)?;}
   LineDuplicate|SelectionDuplicate=>{self.call(39,isize::from(message==LineDuplicate),0)?;}
   LowerCase|UpperCase=>{self.call(40,if message==LowerCase{2}else{1},0)?;}
   ScrollToStart|ScrollToEnd=>{let line=if message==ScrollToEnd{self.call(41,0,0)?}else{0};self.call(42,line,0)?;}
   _=>{}
  }
  Ok(0)
 }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_key_command(context:*mut c_void,message:i32,callback:Callback)->i32{Editor{context,callback}.command(message).unwrap_or(0)}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_key_down(context:*mut c_void,key:i32,modifiers:i32,consumed:*mut bool,callback:Callback)->i32{
 let editor=Editor{context,callback};
 let run=||->Result<i32,()>{editor.call(44,0,0)?;let message=editor.call(45,key as isize,modifiers as isize)?;if message!=0{if let Some(consumed)=unsafe{consumed.as_mut()}{*consumed=true;}Ok(editor.call(46,message,0)? as i32)}else{if let Some(consumed)=unsafe{consumed.as_mut()}{*consumed=false;}Ok(editor.call(47,key as isize,modifiers as isize)? as i32)}};
 run().unwrap_or(0)
}
