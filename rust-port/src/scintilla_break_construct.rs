//! Selection, indicator and edge boundaries used to initialize a segment finder.
use std::ffi::c_void;
type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut isize)->bool;
type PositionReader=unsafe extern "C" fn(*const c_void,isize)->f64;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_layout_x_in_line(context:*const c_void,read:PositionReader,index:isize,length:i32)->f64{
    if index<=length as isize{unsafe{read(context,index)}}else{(unsafe{read(context,length as isize)})+1.0}
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_break_construct(context:*mut c_void,callback:Callback,line_start:isize,x_start:f64,flags:u32){
    let call=|op,first,second|{let mut result=0;unsafe{callback(context,op,first,second,&mut result)}.then_some(result)};
    let run=||->Option<()>{
        if x_start>0.0{let next=call(4,0,0)?;call(1,next,0)?;}
        while call(0,0,0)?>call(2,0,0)?{
            let next=call(0,0,0)?;
            if call(5,next,0)?!=call(5,next-1,0)?{break;}
            call(1,(call(0,0,0)? as i32).wrapping_sub(1) as isize,0)?;
        }
        if flags&1!=0 {
            call(8,line_start,line_start.wrapping_add(call(3,0,0)?))?;
            let mut index=0;
            while (index as usize)<call(6,0,0)? as usize {
                call(9,index,0)?;
                if call(10,0,0)?==0{let first=call(11,0,0)?.wrapping_sub(line_start);call(13,first,0)?;let last=call(12,0,0)?.wrapping_sub(line_start);call(13,last,0)?;}
                index+=1;
            }
            if call(14,0,0)?&0x20!=0&&call(15,0,0)?==0{
                let caret=call(16,0,0)?;let anchor=call(17,0,0)?;
                if caret<anchor {let position=call(18,caret.wrapping_add(1),1)?;call(13,position.wrapping_sub(line_start),0)?;}
                else if caret>anchor&&call(19,0,0)?!=0{let position=call(18,caret.wrapping_sub(1),-1)?;if position>anchor{call(13,position.wrapping_sub(line_start),0)?;}}
            }
        }
        if flags&2!=0&&call(20,0,0)?!=0{
            let count=call(21,0,0)?;
            for index in 0..count {
                call(22,index,0)?;
                if call(23,0,0)?!=0{
                    let mut position=call(24,line_start,0)?;
                    while position<line_start.wrapping_add(call(3,0,0)?){call(13,position.wrapping_sub(line_start),0)?;position=call(24,position,0)?;}
                }
            }
        }
        call(13,call(25,0,0)?,0)?;call(13,call(3,0,0)?,0)?;
        let next=if call(26,0,0)?!=0{call(27,0,0)?}else{-1};call(28,next,0)?;
        Some(())
    };let _=run();
}
