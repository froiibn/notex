//! Remaining call-tip state, paint, placement and arrow policies.
use std::ffi::c_void;
#[repr(C)]
#[derive(Clone,Copy,Default)]
pub struct State {
    highlight_start:usize,highlight_end:usize,pos:isize,
    line_height:i32,offset:i32,tab:i32,inset:i32,arrow:i32,border:i32,vertical:i32,code:i32,click:i32,
    above:bool,use_style:bool,in_mode:bool,
    bg:u32,unselected:u32,selected:u32,shade:u32,light:u32,
    up:[f64;4],down:[f64;4],
}
#[repr(C)]
#[derive(Default)]
pub struct Request { state:State,i:[isize;4],f:[f64;8],text:*const u8,length:usize }
type Call=unsafe extern "C" fn(*mut c_void,i32,*mut Request)->bool;
unsafe fn invoke(ctx:*mut c_void,call:Call,op:i32,r:&mut Request)->bool{unsafe{call(ctx,op,r)}}
unsafe fn set(ctx:*mut c_void,call:Call,op:i32,v:isize,r:&mut Request)->bool{r.i[0]=v;unsafe{invoke(ctx,call,op,r)}}
fn contains(r:[f64;4],x:f64,y:f64)->bool{x>=r[0]&&x<=r[2]&&y>=r[1]&&y<=r[3]}
fn to_i32(v:f64)->i32{if !v.is_finite()||v.trunc()<i32::MIN as f64||v.trunc()>i32::MAX as f64{i32::MIN}else{v.trunc() as i32}}
fn rgba(r:u32,g:u32,b:u32)->u32{r|(g<<8)|(b<<16)|0xff000000}

#[unsafe(no_mangle)]
extern "C" fn notex_call_tip_defaults()->State{
    State{line_height:1,inset:5,arrow:14,border:2,vertical:1,bg:rgba(255,255,255),unselected:rgba(128,128,128),selected:rgba(0,0,128),shade:rgba(0,0,0),light:rgba(192,192,192),..State::default()}
}
#[unsafe(no_mangle)]
extern "C" fn notex_call_tip_chunk_valid(start:usize,end:usize)->bool{start<=end}
#[unsafe(no_mangle)]
extern "C" fn notex_call_tip_chunk_length(start:usize,end:usize)->usize{end.wrapping_sub(start)}
#[unsafe(no_mangle)]
extern "C" fn notex_call_tip_text_colour(selected:bool,selection:u32,normal:u32)->u32{if selected{selection}else{normal}}
#[unsafe(no_mangle)]
extern "C" fn notex_style_default_font_size(success:bool,value:i32,fallback:i32)->i32{if success{value}else{fallback}}
#[unsafe(no_mangle)]
extern "C" fn notex_style_scaled_font_size(value:i32,multiplier:i32)->i32{value.wrapping_mul(multiplier)}
#[unsafe(no_mangle)]
extern "C" fn notex_call_tip_ascent(ascent:f64,leading:f64)->i32{to_i32((ascent-leading).round())}

#[expect(clippy::too_many_arguments, reason = "Native adapter keeps pointer ownership and call arguments explicit")]
unsafe fn chunk(ctx:*mut c_void,call:Call,r:&mut Request,text:*const u8,len:usize,mut x:i32,baseline:i32,rect:[f64;4],selected:bool,draw:bool)->Option<i32>{
    if len==0{return Some(x);}
    macro_rules! call {($op:expr)=>{if !unsafe{invoke(ctx,call,$op,r)}{return None;}}}
    macro_rules! set {($op:expr,$v:expr)=>{if !unsafe{set(ctx,call,$op,$v,r)}{return None;}}}
    call!(37);
    for i in 0..len{
        let byte=unsafe{text.add(i).read()};call!(30);
        if byte<=2||(r.state.tab>0&&byte==b'\t'){
            call!(38);if r.i[0] as usize!=i{set!(39,i as isize);}
            set!(39,(i+1) as isize);
        }
    }
    call!(38);if r.i[0] as usize!=len{set!(39,len as isize);}
    call!(40);call!(41);let count=r.i[0] as usize;
    let mut start=0;
    for index in 0..count{
        set!(42,index as isize);let end=r.i[0] as usize;
        let first=unsafe{text.add(start).read()};call!(30);
        let mut rc=rect;rc[0]=x as f64;
        if first<=2{
            let xend=x.wrapping_add(r.state.arrow);rc[2]=xend as f64;
            r.f[..4].copy_from_slice(&rc);
            if draw{set!(22,(first==1) as isize);}
            set!(18,xend as isize);call!(if first==1{16}else{17});x=xend;
        }else if r.state.tab>0&&first==b'\t'{
            x=x.wrapping_sub(r.state.inset);
            x=x.wrapping_add(r.state.tab).wrapping_div(r.state.tab);
            x=r.state.tab.wrapping_mul(x).wrapping_add(r.state.inset);
        }else{
            r.text=unsafe{text.add(start)};r.length=end-start;call!(35);
            let xend=x.wrapping_add(to_i32(r.f[0].round()));
            if draw{
                rc[2]=xend as f64;r.f[..4].copy_from_slice(&rc);r.i[0]=baseline as isize;r.i[1]=selected as isize;call!(36);
            }
            x=xend;
        }
        start=end;
    }
    call!(43);Some(x)
}

unsafe fn layout(ctx:*mut c_void,call:Call,r:&mut Request,draw:bool)->bool{
    macro_rules! call {($op:expr)=>{if !unsafe{invoke(ctx,call,$op,r)}{return false;}}}
    call!(1);let mut rect=[1.0,1.0,r.f[2]-r.f[0]-1.0,r.f[3]-r.f[1]-1.0];
    call!(32);let ascent=r.i[0] as i32;
    let mut baseline=1i32.wrapping_add(ascent).wrapping_add(1);
    call!(44);rect[3]=baseline as f64+r.f[0]+1.0;
    call!(34);let mut text=r.text;let mut remaining=r.length;let mut line_start=0usize;let mut max_width=0;
    while remaining!=0{
        let mut length=0;
        while length<remaining&&unsafe{text.add(length).read()}!=b'\n'{length+=1;}
        let skip=if length<remaining{length+1}else{length};
        call!(30);let line_end=line_start+length;
        let start=r.state.highlight_start.clamp(line_start,line_end)-line_start;
        let end=r.state.highlight_end.clamp(line_start,line_end)-line_start;
        rect[1]=baseline.wrapping_sub(ascent).wrapping_sub(1) as f64;
        let mut x=r.state.inset;
        for (offset,len,selected) in [(0,start,false),(start,end.wrapping_sub(start),true),(end,length-end,false)]{
            let Some(next)= (unsafe{chunk(ctx,call,r,text.add(offset),len,x,baseline,rect,selected,draw)}) else{return false;};x=next;
        }
        call!(30);baseline=baseline.wrapping_add(r.state.line_height);rect[3]+=r.state.line_height as f64;
        max_width=max_width.max(x);line_start+=length+1;text=unsafe{text.add(skip)};remaining-=skip;
    }
    r.i[0]=max_width as isize;true
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_call_tip_control(method:i32,ctx:*mut c_void,call:Call,r:*mut Request)->bool{
    let r=unsafe{&mut*r};
    macro_rules! call {($op:expr)=>{if !unsafe{invoke(ctx,call,$op,r)}{return false;}}}
    macro_rules! set {($op:expr,$v:expr)=>{if !unsafe{set(ctx,call,$op,$v,r)}{return false;}}}
    match method{
        0=>{ // PaintCT
            call!(0);if r.i[0]!=0{return true;} // empty
            call!(1);let rc=[0.0,0.0,r.f[2]-r.f[0],r.f[3]-r.f[1]];
            r.f[..4].copy_from_slice(&[1.0,1.0,rc[2]-1.0,rc[3]-1.0]);
            call!(30);r.i[0]=r.state.bg as isize;call!(2);
            call!(30);set!(18,r.state.inset as isize);
            set!(3,1);
            // Keep the exact original left,right,bottom,top border order.
            for edge in [0,3,2,1]{
                let mut side=rc;
                match edge{0=>side[2]=if rc[0]+1.0<rc[2]{rc[0]+1.0}else{rc[2]},1=>side[3]=if rc[1]+1.0<rc[3]{rc[1]+1.0}else{rc[3]},3=>side[0]=if rc[0]<rc[2]-1.0{rc[2]-1.0}else{rc[0]},_=>side[1]=if rc[1]<rc[3]-1.0{rc[3]-1.0}else{rc[1]}}
                r.f[..4].copy_from_slice(&side);call!(30);
                r.i[0]=if edge==0||edge==1{r.state.light}else{r.state.shade} as isize;call!(2);
            }
        },
        1=>{ // MouseClick
            let x=r.f[0];let y=r.f[1];set!(21,0);call!(30);
            if contains(r.state.up,x,y){set!(21,1);}
            call!(30);if contains(r.state.down,x,y){set!(21,2);}
        },
        2=>{ // CallTipStart: each external call can mutate fields before the next read.
            set!(21,0);call!(4);call!(15);set!(11,0);set!(12,0);set!(13,1);call!(14);call!(5);
            r.f[..4].fill(0.0);call!(16);call!(17);
            call!(30);set!(18,r.state.inset as isize);
            call!(6);let height=to_i32(r.f[0].round());set!(19,height as isize);
            set!(20,height.wrapping_mul(9).wrapping_div(10) as isize);
            // The original `PaintContents(...) + insetX` has unspecified
            // operand order. Match the native x64 compiler's chosen order.
            call!(47);let before=r.i[0]!=0;let mut inset=0;
            if before{call!(30);inset=r.state.inset;}
            set!(3,0);let measured=r.i[0] as i32;
            if !before{call!(30);inset=r.state.inset;}
            let width=measured.wrapping_add(inset);
            call!(34);let mut lines=1i32;
            for i in 0..r.length{if unsafe{r.text.add(i).read()}==b'\n'{lines=lines.wrapping_add(1);}}
            call!(30);let rows=r.state.line_height.wrapping_mul(lines);
            call!(7);let leading=to_i32(r.f[0]);call!(30);
            let height=rows.wrapping_sub(leading).wrapping_add(r.state.border.wrapping_mul(2));
            call!(31);let x=r.f[0];let y=r.f[1];let text_height=r.i[0] as i32;
            let vertical=r.state.vertical as f64;
            let offset=r.state.offset as f64;
            r.f[..4].copy_from_slice(&if r.state.above{[x-offset,y-vertical-height as f64,x+width as f64-offset,y-vertical]}else{[x-offset,y+vertical+text_height as f64,x+width as f64-offset,y+vertical+text_height as f64+height as f64]});
        },
        3=>{set!(13,0);call!(8);if r.i[0]!=0{call!(9);}},
        4=>{ // SetHighlight, compare requested end before clamping.
            let start=r.i[0] as usize;let end=r.i[1] as usize;call!(30);
            if start!=r.state.highlight_start||end!=r.state.highlight_end{
                set!(11,start as isize);set!(12,if end>start{end}else{start} as isize);
                call!(8);if r.i[0]!=0{call!(10);}
            }
        },
        5=>{ // PaintContents arrow callback: optional draw then offset then target rectangle.
            let up=r.i[0]!=0;let draw=r.i[1]!=0;
            if draw{set!(22,up as isize);}
            let end=r.i[2];set!(18,end);call!(if up{16}else{17});
        },
        6=>return unsafe{layout(ctx,call,r,r.i[0]!=0)},
        _=>return false,
    }
    true
}

type Draw=unsafe extern "C" fn(*mut c_void,i32,*const f64,u32)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_call_tip_arrow(ctx:*mut c_void,draw:Draw,rect:*const f64,up:bool,bg:u32,fore:u32)->bool{
    let rc=unsafe{std::slice::from_raw_parts(rect,4)};
    if !unsafe{draw(ctx,0,rc.as_ptr(),bg)}{return false;}
    let mut inner=[rc[0]+1.0,rc[1]+1.0,rc[2]-1.0,rc[3]-1.0];
    let position=rc[2]-2.0;
    inner[2]=if position<inner[0]{inner[0]}else if inner[2]<position{inner[2]}else{position};
    if !unsafe{draw(ctx,0,inner.as_ptr(),fore)}{return false;}
    let width=(inner[2]-inner[0]).floor();
    let half=(width/2.0).floor()-1.0;
    let quarter=(half/2.0).floor();
    let x=inner[0]+width/2.0;
    let y=((inner[1]+inner[3])/2.0).floor();
    let points=if up{[x-half+0.0,y+quarter+0.5,x+half+0.0,y+quarter+0.5,x+0.0,y-half+quarter+0.5]}else{[x-half+0.0,y-quarter+0.5,x+half+0.0,y-quarter+0.5,x+0.0,y+half-quarter+0.5]};
    unsafe{draw(ctx,1,points.as_ptr(),bg)}
}
