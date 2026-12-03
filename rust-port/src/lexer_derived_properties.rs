//! Derived lexer word-list routing/change protocols and property status policies.
use core::ffi::c_void;
#[repr(C)]pub struct Slot{key:i32,lower:u32}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut isize)->bool;
struct Derived{context:*mut c_void,call:Call}
fn equal(text:*const u8,expected:&[u8])->bool{if text.is_null(){return false;}for(index,byte)in expected.iter().copied().enumerate(){if unsafe{text.add(index).read()}!=byte{return false;}}(unsafe{text.add(expected.len()).read()})==0}
fn contains(text:*const u8,needle:u8)->bool{if text.is_null(){return false;}let mut at=0;loop{let byte=unsafe{text.add(at).read()};if byte==0{return false;}
if byte==needle{return true;}at+=1;}}
impl Derived{
 fn q(&self,op:u32,mut value:isize)->Result<isize,()>{if unsafe{(self.call)(self.context,op,&mut value)}{Ok(value)}else{Err(())}}
 fn words(&self,mode:u32,index:i32,slots:*const Slot,count:usize,text:*const u8)->Result<isize,()>{
  if index<0{return Ok(-1);}let selected=if slots.is_null(){if(index as usize)<count{Some((index as usize,(mode>>8)&1))}else{None}}else{let mut found=None;for at in 0..count{let key=unsafe{(*slots.add(at)).key};if key==index{found=Some((at,unsafe{(*slots.add(at)).lower}));break;}}found};let Some((selected,lower))=selected else{return Ok(-1)};self.q(0,selected as isize)?;
  match mode&255{
   0=>Ok(if self.q(1,lower as isize)?!=0{0}else{-1}),
   1|3|4=>{self.q(2,0)?;self.q(3,0)?;let comparison=self.q(4,0)?;if comparison==0{return Ok(-1);}self.q(1,lower as isize)?;
    if mode&255==4{let abridged=contains(text,b'~');self.q(6,isize::from(abridged))?;let section=contains(text,b':');self.q(7,isize::from(section))?;}
    if mode&255==3&&index==5{self.q(8,0)?;}Ok(0)
   }
   2=>{self.q(5,0)?;self.q(1,lower as isize)?;Ok(0)}
   _=>Err(())
  }
 }
 fn property(&self,mode:u32,key:*const u8,value:*const u8)->Result<isize,()>{match mode{
  0=>Ok(if self.q(0,0)?!=0{0}else{-1}),1=>Ok(isize::from(self.q(0,0)?!=0)),2=>Ok(-1),
  3=>{let enabled=!equal(value,b"0");let operation=if equal(key,b"fold"){0}else if equal(key,b"lexer.edifact.highlight.un.all"){1}else{return Ok(-1)};self.q(operation,isize::from(enabled))?;Ok(0)}
  4=>{if !equal(key,b"fold"){return Ok(-1);}let enabled=!equal(value,b"0");self.q(0,isize::from(enabled))?;Ok(0)}
  _=>Err(())
 }}
}
#[unsafe(no_mangle)]pub extern "C" fn notex_derived_lexer_words(context:*mut c_void,mode:u32,index:i32,slots:*const Slot,count:usize,text:*const u8,call:Call)->isize{Derived{context,call}.words(mode,index,slots,count,text).unwrap_or(-1)}
#[unsafe(no_mangle)]pub extern "C" fn notex_derived_lexer_property(context:*mut c_void,mode:u32,key:*const u8,value:*const u8,call:Call)->isize{Derived{context,call}.property(mode,key,value).unwrap_or(-1)}
