//! Runtime counterpart of the native constexpr geometry value interface.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_geometry_inline(op:u32,input:*const f64,output:*mut f64){
    let get=|i:usize|unsafe{*input.add(i)};
    let put=|i:usize,v:f64|unsafe{*output.add(i)=v};
    let boolean=|v:bool|put(0,if v{1.}else{0.});
    match op{
        0=>boolean(get(0)==get(2)&&get(1)==get(3)),
        1=>boolean(get(0)!=get(2)||get(1)!=get(3)),
        2|3=>for i in 0..2{put(i,if op==2{get(i)+get(i+2)}else{get(i)-get(i+2)})},
        4=>for i in 0..2{put(i,get(i)*get(2))},
        5=>boolean(get(0)==get(2)&&get(1)==get(3)),
        6=>put(0,get(1)-get(0)),7=>boolean(get(1)-get(0)<=0.),
        8=>boolean(get(1)>get(2)&&get(0)<get(3)),
        9=>{put(0,get(0)+get(2));put(1,get(1)+get(2));},
        10=>{put(0,get(0));put(1,get(0)+get(1));},
        11=>boolean(get(4)==get(0)&&get(6)==get(2)&&get(5)==get(1)&&get(7)==get(3)),
        12|13=>for i in 0..4{put(i,if op==12{get(i)*get(4)}else{get(i)/get(4)})},
        14=>boolean(get(4)>=get(0)&&get(4)<=get(2)&&get(5)>=get(1)&&get(5)<=get(3)),
        15=>boolean(get(4)>=get(0)&&get(4)+1.<=get(2)&&get(5)>=get(1)&&get(5)+1.<=get(3)),
        16=>boolean(get(4)>=get(0)&&get(6)<=get(2)&&get(5)>=get(1)&&get(7)<=get(3)),
        17=>boolean(get(2)>get(4)&&get(0)<get(6)&&get(3)>get(5)&&get(1)<get(7)),
        18=>boolean(get(2)>get(4)&&get(0)<get(5)),
        19=>{put(0,get(0)+get(4));put(1,get(1)+get(5));put(2,get(2)+get(4));put(3,get(3)+get(5));},
        20=>{put(0,get(4));put(1,get(1));put(2,get(5));put(3,get(3));},
        21|22=>{let y=if op==21{get(4)}else{get(5)};put(0,get(0)+get(4));put(1,get(1)+y);put(2,get(2)-get(4));put(3,get(3)-y);},
        23=>{put(0,(get(0)+get(2))/2.);put(1,(get(1)+get(3))/2.);},
        24=>put(0,get(2)-get(0)),25=>put(0,get(3)-get(1)),
        26=>boolean(get(3)-get(1)<=0.||get(2)-get(0)<=0.),_=>{},
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_geometry_colour_inline(op:u32,a:u32,b:u32,c:u32,d:u32)->u32{
    match op{
        0=>a|(b<<8)|(c<<16)|(d<<24),1=>(a&0xffffff)|(b<<24),
        2=>a|0xff000000,3=>a&0xffffff,
        4..=7=>(a>>((op-4)*8))&255,
        8=>u32::from(a==b),9=>u32::from(a!=b),10=>u32::from((a>>24)&255==255),_=>0,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_geometry_component_inline(component:u8)->f32{component as f32/255.}
