//! Remaining native Unicode overload and split-buffer trim controllers.
use std::ffi::c_void;
#[repr(C)]
struct Trim{prefix:usize,suffix:usize}
unsafe extern "C"{
 fn notex_scintilla_classify_utf8(text:*const u8,length:usize)->i32;
 fn notex_document_trim_replacement(left:*const u8,left_len:usize,right:*const u8,right_len:usize,text:*const u8,text_len:usize,start:isize,end:isize)->Trim;
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_unicode_native_classify(text:*const u8,length:usize)->i32{
 if length==0&&!text.is_null()&&unsafe{text.read()}<0x80{1}else{unsafe{notex_scintilla_classify_utf8(text,length)}}
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_unicode_native_draw_bytes(text:*const u8,length:usize)->i32{
 let classification=unsafe{notex_unicode_native_classify(text,length)};
 if classification&8!=0{1}else{classification&7}
}
#[repr(C)]
pub struct Request{text:*const u8,text_len:usize,start:isize,end:isize,left:*const u8,left_len:usize,second:*const u8,total_len:usize,prefix:usize,suffix:usize}
type Call=unsafe extern "C" fn(*mut c_void,i32,*mut Request);
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_trim_control(ctx:*mut c_void,call:Call,r:*mut Request){
 unsafe{call(ctx,0,r);}
 if unsafe{(*r).text_len}==0||unsafe{(*r).start==(*r).end}{return;}
 unsafe{
  call(ctx,1,r);
  let right_len=(*r).total_len.wrapping_sub((*r).left_len);
  let right=if right_len==0{std::ptr::null()}else{(*r).second.wrapping_add((*r).left_len)};
  let trim=notex_document_trim_replacement((*r).left,(*r).left_len,right,right_len,(*r).text,(*r).text_len,(*r).start,(*r).end);
  (*r).prefix=trim.prefix;(*r).suffix=trim.suffix;
  (*r).start=(*r).start.wrapping_add(trim.prefix as isize);(*r).end=(*r).end.wrapping_sub(trim.suffix as isize);
  call(ctx,2,r);call(ctx,3,r);call(ctx,4,r);call(ctx,5,r);
 }
}
