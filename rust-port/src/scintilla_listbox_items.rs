//! Windows completion-list parsing and selection order. Native vectors retain storage.
use std::ffi::{c_char, c_void};
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Item { pub text: *const c_char, pub image: i32 }
#[repr(C)]
pub struct Frame { pub text: *const c_char, pub words: *mut c_char, pub image: i32 }
pub type Callback = unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut Frame,*mut isize)->bool;
unsafe extern "C" { fn strlen(text:*const c_char)->usize; }
struct List { context:*mut c_void, callback:Callback, frame:Frame }
impl List {
    fn q(&mut self,op:u32,a:isize,b:isize)->Result<isize,()> {
        let mut out=0;
        if unsafe{(self.callback)(self.context,op,a,b,&mut self.frame,&mut out)} {Ok(out)} else {Err(())}
    }
    fn append(&mut self,text:*const c_char,mut number:*const c_char)->Result<(),()> {
        let mut image=-1i32;
        if !number.is_null() {
            image=0;
            loop {
                number=unsafe{number.add(1)};
                let byte=unsafe{*number};
                if byte==0 {break;}
                // Original accepts arbitrary signed char values, not only digits.
                // Wrapping guards original signed-overflow UB deterministically.
                image=image.wrapping_mul(10).wrapping_add(byte as i32-'0' as i32);
            }
        }
        self.frame.text=text; self.frame.image=image;
        self.q(4,0,0)?;
        let previous=self.q(5,0,0)? as i32;
        let length=unsafe{strlen(text)} as i32;
        self.q(6,previous.max(length) as isize,0)?;
        Ok(())
    }
    fn clear(&mut self)->Result<(),()> {
        self.q(10,0,0)?; self.q(6,0,0)?; self.q(11,0,0)?; Ok(())
    }
    fn set_list(&mut self,list:*const c_char,separator:c_char,typesep:c_char)->Result<(),()> {
        self.q(0,0,0)?; self.clear()?;
        let size=unsafe{strlen(list)};
        self.frame.text=list; self.q(3,0,0)?;
        let words=self.frame.words;
        let mut start=words as *const c_char;
        let mut number:*mut c_char=std::ptr::null_mut();
        for index in 0..size {
            let place=unsafe{words.add(index)};
            let byte=unsafe{*place};
            if byte==separator {
                unsafe{*place=0;}
                if !number.is_null() {unsafe{*number=0;}}
                self.append(start,number)?;
                start=unsafe{place.add(1)}; number=std::ptr::null_mut();
            } else if byte==typesep {number=place;}
        }
        if !start.is_null() {
            if !number.is_null() {unsafe{*number=0;}}
            self.append(start,number)?;
        }
        let count=self.q(7,0,0)?;
        self.q(8,count,0)?;
        for index in 0..count {self.q(9,index+1,0)?;}
        self.q(0,1,0)?; Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_listbox_items(context:*mut c_void,action:u32,a:isize,b:isize,text:*const c_char,number:*const c_char,callback:Callback) {
    let mut list=List{context,callback,frame:Frame{text,words:std::ptr::null_mut(),image:0}};
    let _= match action {
        0=>list.set_list(text,a as c_char,b as c_char),
        1=>list.append(text,number),
        2=>list.clear(),
        3=>(||{list.q(0,0,0)?;list.q(12,a,0)?;list.q(13,a,0)?;list.q(14,0,0)?;list.q(0,1,0)?;Ok(())})(),
        _=>Ok(())
    };
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_listbox_get(data:*const Item,count:usize,index:usize,empty:*const c_char,result:*mut Item) {
    unsafe{*result=if index<count {*data.add(index)} else {Item{text:empty,image:-1}};}
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_listbox_frame_style(options:u32)->u32 {if options&1!=0 {0x00800000} else {0x00040000}}
