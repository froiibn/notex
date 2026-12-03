//! Styled segment boundaries and long-run subdivision over native document views.
use std::ffi::c_void;
type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut isize)->bool;
#[repr(C)]
#[derive(Clone,Copy)]
struct Segment{start:i32,length:i32,representation:*const c_void}
impl Default for Segment{fn default()->Self{Self{start:0,length:0,representation:std::ptr::null()}}}
#[repr(C)]
struct Insertion{position:isize,operation:i32}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_break_insertion(values:*const i32,length:usize,next:i32,value:isize)->Insertion{
    let value=value as i32;
    if value<=next{return Insertion{position:0,operation:0};}
    let(mut first,mut last)=(0,length);
    while first<last{let middle=first+(last-first)/2;if unsafe{*values.add(middle)}<value{first=middle+1;}else{last=middle;}}
    let operation=if first==length{1}else if unsafe{*values.add(first)}!=value{2}else{0};
    Insertion{position:first as isize,operation}
}
#[unsafe(no_mangle)]
extern "C" fn notex_break_more(subdivision:i32,next:i32,last:isize)->bool{subdivision>=0||(next as isize)<last}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_break_next(context:*mut c_void,callback:Callback,kind:u32)->Segment{
    let call=|op,first,second|{let mut result=0;unsafe{callback(context,op,first,second,&mut result)}.then_some(result)};
    let run=||->Option<Segment>{
        if kind==1 {
            let bits=call(40,0,0)? as u32;let width=f32::from_bits(bits);
            if call(0,0,0)?<0&&width>0.0{call(41,bits as isize,0)?;let next=(call(1,0,0)? as i32).wrapping_add(1);call(17,next as isize,0)?;return Some(Segment{start:1,..Segment::default()});}
            return Some(Segment::default());
        }
        if call(0,0,0)?<0 {
            let previous=call(1,0,0)? as i32;
            let mut representation=0;
            while call(1,0,0)?<call(2,0,0)? {
                let mut width=1;
                let character=call(3,0,0)? as u8;
                let mut consistent=true;
                if character>=128&&call(4,0,0)?!=0{
                    width=if call(4,0,0)?==1{call(5,0,0)?}else{call(6,0,0)?} as i32;
                    for trail in 1..width{
                        let next=call(1,0,0)?;let first=call(7,next,0)?;
                        if first!=call(7,next.wrapping_add(trail as isize),0)?{consistent=false;}
                    }
                }
                if !consistent{if call(1,0,0)?==previous as isize{width=1;}else{break;}}
                representation=0;
                if call(8,character as isize,0)?!=0{
                    if character==b'\r'&&call(9,0,0)?!=0&&call(21,1,0)?==b'\n' as isize{width=2;}
                    representation=call(10,width as isize,0)?;
                }
                let mut boundary=false;
                let next=call(1,0,0)?;
                if next>0{boundary=call(7,next,0)?!=call(7,next-1,0)?;}
                if boundary||representation!=0||call(1,0,0)?==call(11,0,0)?{
                    while call(1,0,0)?>=call(11,0,0)?&&call(11,0,0)?<call(2,0,0)?{
                        let current=(call(12,0,0)? as u32).wrapping_add(1);call(13,current as isize,0)?;
                        let next=if (current as usize)<call(14,0,0)? as usize{call(15,current as isize,0)?}else{call(2,0,0)?};call(16,next as i32 as isize,0)?;
                    }
                    if call(1,0,0)?>previous as isize||representation!=0{
                        if call(1,0,0)?==previous as isize{let next=(call(1,0,0)? as i32).wrapping_add(width);call(17,next as isize,0)?;}else{representation=0;}
                        break;
                    }
                }
                let next=(call(1,0,0)? as i32).wrapping_add(width);call(17,next as isize,0)?;
            }
            let length=(call(1,0,0)? as i32).wrapping_sub(previous);
            if length<300{return Some(Segment{start:previous,length,representation:representation as *const c_void});}
            call(18,previous as isize,0)?;
        }
        let start=call(0,0,0)? as i32;
        let remaining=(call(1,0,0)? as i32).wrapping_sub(start);
        let length=if remaining>100{call(19,start as isize,100)? as i32}else{remaining};
        if length<remaining{let next=(call(0,0,0)? as i32).wrapping_add(length);call(18,next as isize,0)?;}else{call(18,-1,0)?;}
        Some(Segment{start,length,representation:std::ptr::null()})
    };run().unwrap_or_default()
}
