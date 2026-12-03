//! Line layout storage lifecycle and accumulated text/tab positions.
use std::ffi::c_void;
type Callback = unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut isize) -> bool;
type FloatCallback = unsafe extern "C" fn(*mut c_void, u32, isize, f64, *mut f64) -> bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_line_layout_control(context: *mut c_void, callback: Callback, kind: u32, first: isize, second: isize) {
    let call=|op,a,b|{let mut result=0;unsafe{callback(context,op,a,b,&mut result)}.then_some(result)};
    let run=||->Option<()> {
        match kind {
            0 => {
                let requested=first as i32;
                if requested as isize > call(0,0,0)? {
                    let length=requested.wrapping_add(1) as isize;
                    call(1,length,0)?;call(2,length,0)?;call(3,length.wrapping_add(1),0)?;
                    call(4,0,0)?;call(5,0,0)?;call(6,0,0)?;call(7,requested as isize,0)?;
                }
            }
            1 => {call(8,first,0)?;call(9,second as i32 as isize,0)?;call(10,0,0)?;call(11,0,0)?;}
            2 => {if call(12,0,0)?==0 {call(13,0,0)?;call(14,0,0)?;}}
            3 => {
                let lines=(call(15,0,0)? as i32).wrapping_add(1);
                call(10,lines as isize,0)?;
                if lines as isize >= call(16,0,0)? {
                    let capacity=lines.wrapping_mul(2).wrapping_add(4);
                    call(17,capacity as isize,0)?;
                    if call(16,0,0)?!=0 {call(18,0,0)?;}
                    call(19,0,0)?;call(20,capacity as isize,0)?;
                }
                call(21,first as i32 as isize,0)?;
            }
            _=>{}
        }
        Some(())
    };
    let _=run();
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_line_layout_positions(context:*mut c_void, callback:FloatCallback) {
    let call=|op,index,value|{let mut result=0.0;unsafe{callback(context,op,index,value,&mut result)}.then_some(result)};
    let run=||->Option<()> {
        let mut accurate=0.0;let mut index=0;
        while index < call(0,0,0.0)? as isize {
            accurate+=call(1,index,0.0)?;
            if call(2,index,0.0)?==9.0 && call(3,0,0.0)?!=2.0 {accurate=call(5,0,accurate)?;}
            index+=1;
        }
        let length=call(0,0,0.0)?;
        call(6,0,accurate/if length!=0.0{length}else{1.0})?;
        let mut position=0.0;index=0;
        while index < call(0,0,0.0)? as isize {
            let width=call(1,index,0.0)?;
            call(7,index,position)?;
            position+=width;
            if call(2,index,0.0)?==9.0 && call(3,0,0.0)?!=2.0 {position=call(5,0,position)?;}
            index+=1;
        }
        call(7,call(0,0,0.0)? as isize,position)?;
        let eol=call(8,0,0.0)? as isize;
        if eol>0 && call(2,eol-1,0.0)?!=32.0 && call(11,eol-1,0.0)?!=0.0 {
            call(7,call(0,0,0.0)? as isize,position+call(12,0,0.0)?)?;
        }
        Some(())
    };let _=run();
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_line_layout_query(starts:*const i32,lines:i32,chars:i32,eol:i32,line:i32,value:i32,query:u32)->i32 {
    let at=|index:i32|unsafe{*starts.offset(index as isize)};
    let start=|index:i32|if index<=0{0}else if index>=lines||starts.is_null(){chars}else{at(index)};
    let last=|index:i32,visible:bool|if index<0{0}else if index>=lines.wrapping_sub(1)||starts.is_null(){if visible{eol}else{chars}}else{at(index.wrapping_add(1))};
    match query {
        0=>start(line),
        1=>if starts.is_null(){chars}else if line>=lines.wrapping_sub(1){chars.wrapping_sub(at(line))}else{at(line.wrapping_add(1)).wrapping_sub(at(line))},
        2|3=>last(line,query==2),
        4=>((value>=start(line)&&value<start(line.wrapping_add(1)))||(value==chars&&line==lines.wrapping_sub(1))) as i32,
        5=>eol.wrapping_sub(1).max(0),
        6=>line.min(value),
        _=>0,
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_screen_representation_count(values:*const f64,length:usize)->usize {
    let mut count=0;for index in 0..length {if unsafe{*values.add(index)}>0.0{count+=1;}}count
}
#[unsafe(no_mangle)]
extern "C" fn notex_screen_tab_after(x:f64,minimum:f64,width:f64)->f64 {(((x+minimum)/width).floor()+1.0)*width}
#[unsafe(no_mangle)]
extern "C" fn notex_significant_line(line:isize,caret:isize,top:isize,screen:isize,level:i32)->bool {
    match level {0=>false,1=>line==caret,2=>line.wrapping_sub(caret).wrapping_abs()<screen||(line>=top&&line<=top.wrapping_add(screen)),_=>true}
}
#[unsafe(no_mangle)]
extern "C" fn notex_line_layout_can_hold(number:isize,requested:isize,length:i32,capacity:i32)->bool {number==requested&&length<=capacity}
