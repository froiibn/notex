//! Smart occurrences, paired markup tags and brace feedback use legacy reserved
//! indicators. They never change the selection, search target or document bytes.
use std::{cell::Cell,ops::Range};
use windows_sys::Win32::{Foundation::HWND,UI::WindowsAndMessaging::SendMessageW};
thread_local!{
    #[allow(clippy::missing_const_for_thread_local)] // GNU Windows lowers this to dynamic TLS.
    static BUSY:Cell<bool>=const{Cell::new(false)};}
fn send(w:HWND,m:u32,a:usize,b:isize)->isize{unsafe{SendMessageW(w,m,a,b)}}
struct Target{window:HWND,start:isize,end:isize,flags:isize,indicator:isize,value:isize}
impl Target{fn save(window:HWND)->Self{Self{window,start:send(window,2191,0,0),end:send(window,2193,0,0),flags:send(window,2199,0,0),indicator:send(window,2501,0,0),value:send(window,2503,0,0)}}}
impl Drop for Target{fn drop(&mut self){send(self.window,2686,self.start as usize,self.end);send(self.window,2198,self.flags as usize,0);send(self.window,2500,self.indicator as usize,0);send(self.window,2502,self.value as usize,0);}}
fn clear(window:HWND,indicator:usize){send(window,2500,indicator,0);send(window,2505,0,send(window,2006,0,0));}
fn paint(window:HWND,indicator:usize,ranges:impl IntoIterator<Item=Range<usize>>,colour:isize){send(window,2080,indicator,7);send(window,2082,indicator,colour);send(window,2510,indicator,1);send(window,2523,indicator,70);send(window,2558,indicator,150);send(window,2500,indicator,0);send(window,2502,1,0);for range in ranges{send(window,2504,range.start,range.len()as isize);}}
/// Called for selection/content/scroll updates, with current Find match flags.
pub fn update(active:HWND,other:HWND,restricted:bool,find_flags:u16){
    if active.is_null(){return;}
if BUSY.with(|busy|busy.replace(true)){return;}
    struct Guard;impl Drop for Guard{fn drop(&mut self){BUSY.with(|busy|busy.set(false));}}let _guard=Guard;
    let settings=super::with_current(Clone::clone);
    let active_target=Target::save(active);let other_target=(!other.is_null()).then(||Target::save(other));
    clear(active,29);if !other.is_null(){clear(other,29);}
    let case=if settings.smart_find_settings{find_flags&2!=0}else{settings.smart_match_case};
    let whole=if settings.smart_find_settings{find_flags&1!=0}else{settings.smart_whole_word};
    if settings.smart_highlight&&(!restricted||settings.large_allow_smart)&&send(active,2570,0,0)==1{
        let start=send(active,2143,0,0).max(0)as usize;let end=send(active,2145,0,0).max(0)as usize;
        if start<end&&end-start<=16384&&(!whole||(send(active,2266,start,1)==start as isize&&send(active,2267,start,1)==end as isize)){
            let mut bytes=vec![0u8;end-start+1];send(active,2161,0,bytes.as_mut_ptr()as isize);bytes.truncate(end-start);
            if !bytes.contains(&b'\n')&&!bytes.contains(&b'\r')&&!bytes.contains(&0){
                occurrences(active,&bytes,case,whole);
                if settings.smart_another_view&&!other.is_null(){occurrences(other,&bytes,case,whole);}
            }
        }
    }
    for id in [26,27]{clear(active,id);}
    if settings.tag_highlight&&(!restricted||settings.large_allow_smart)&&matches!(send(active,4002,0,0),4|5){
        let caret=send(active,2008,0,0).max(0)as usize;
        if settings.tag_non_html||send(active,2010,caret,0)<9{
            // Read only a bounded neighbourhood; very large documents keep
            // matching available without allocating the full document.
            let length=send(active,2006,0,0).max(0)as usize;let start=caret.saturating_sub(512*1024);let end=length.min(caret.saturating_add(512*1024));
            let mut bytes=vec![0u8;end-start+1];send(active,2686,start,end as isize);send(active,2687,bytes.len(),bytes.as_mut_ptr()as isize);bytes.truncate(end-start);
            if let Some(pair)=tag_pair(&bytes,caret-start){
                paint(active,27,pair.iter().map(|t|start+t.name.start..start+t.name.end),0x803080);
                if settings.tag_attributes{paint(active,26,pair.iter().filter_map(|t|t.attributes.clone()).map(|r|start+r.start..start+r.end),0xa08030);}
            }
        }
    }
    if !restricted||settings.large_allow_braces{
        let position=send(active,2008,0,0).max(0)as usize;
        let is_brace=|p|matches!(send(active,2007,p,0)as u8,b'('|b')'|b'['|b']'|b'{'|b'}');
        let brace=if position>0&&is_brace(position-1){Some(position-1)}else{is_brace(position).then_some(position)};
        if let Some(brace)=brace{let other=send(active,2353,brace,0);if other>=0{send(active,2351,brace,other);}else{send(active,2352,brace,0);}}else{send(active,2351,usize::MAX,-1);}
    }else{send(active,2351,usize::MAX,-1);}
    drop(other_target);drop(active_target);
}
fn occurrences(window:HWND,pattern:&[u8],case:bool,whole:bool){
    let first=send(window,2152,0,0);let last=first+send(window,2370,0,0).clamp(0,10000)+1;
    let start=send(window,2167,send(window,2221,first as usize,0)as usize,0).max(0)as usize;
    let end=send(window,2167,send(window,2221,last as usize,0).max(0)as usize,0);let end=if end<0{send(window,2006,0,0)}else{end};
    send(window,2198,usize::from(case)*4+usize::from(whole)*2,0);
    let mut position=start;let mut ranges=Vec::new();while position<end as usize&&ranges.len()<10000{send(window,2686,position,end);if send(window,2197,pattern.len(),pattern.as_ptr()as isize)<0{break;}let a=send(window,2191,0,0)as usize;let b=send(window,2193,0,0)as usize;if b<=position{break;}ranges.push(a..b);position=b;}
    paint(window,29,ranges,0x409040);
}
#[derive(Clone,Debug)]struct Tag{name:Range<usize>,attributes:Option<Range<usize>>,end:usize,closing:bool,empty:bool}
fn tag_pair(text:&[u8],caret:usize)->Option<[Tag;2]>{
    let mut tags=Vec::new();let mut position=0;while position<text.len(){if text[position]!=b'<'{position+=1;continue;}
        if text[position..].starts_with(b"<!--"){position=text[position+4..].windows(3).position(|s|s==b"-->").map_or(text.len(),|i|position+4+i+3);continue;}
        if text[position..].starts_with(b"<!")||text[position..].starts_with(b"<?"){position=text[position..].iter().position(|&b|b==b'>').map_or(text.len(),|i|position+i+1);continue;}
        let begin=position;position+=1;let closing=text.get(position)==Some(&b'/');position+=usize::from(closing);let start=position;
        while text.get(position).is_some_and(|b|b.is_ascii_alphanumeric()||b"_:.-".contains(b)||*b>=128){position+=1;}if position==start{continue;}let name=start..position;let attr_start=position;let mut quote=None;
        while position<text.len(){let b=text[position];if let Some(q)=quote{if b==q{quote=None;}}else if b==b'\''||b==b'"'{quote=Some(b);}else if b==b'>'{break;}position+=1;}
        if position==text.len(){break;}let empty=text[..position].iter().rposition(|b|!b.is_ascii_whitespace()).is_some_and(|i|text[i]==b'/');let attr_end=position-usize::from(empty);position+=1;
        tags.push((begin,Tag{name,attributes:(attr_end>attr_start).then_some(attr_start..attr_end),end:position,closing,empty}));
    }
    let index=tags.iter().position(|(start,tag)|*start<=caret&&(caret<tag.end||caret==text.len()&&caret==tag.end))?;let selected=&tags[index].1;if selected.empty{return None;}let name=&text[selected.name.clone()];let mut depth=0;
    if !selected.closing{for(_,tag)in &tags[index+1..]{if &text[tag.name.clone()]!=name||tag.empty{continue;}
if tag.closing{if depth==0{return Some([selected.clone(),tag.clone()]);}depth-=1;}else{depth+=1;}}}
    else{for(_,tag)in tags[..index].iter().rev(){if &text[tag.name.clone()]!=name||tag.empty{continue;}
if !tag.closing{if depth==0{return Some([tag.clone(),selected.clone()]);}depth-=1;}else{depth+=1;}}}None
}
#[cfg(test)]mod tests{use super::*;#[test]fn matches_nested_tags_and_quoted_angles_without_comments(){let bytes=b"<!-- <a></a> --><a x='>'><a/></a>";let pair=tag_pair(bytes,18).unwrap();assert_eq!(&bytes[pair[0].name.clone()],b"a");assert_eq!(&bytes[pair[1].name.clone()],b"a");assert_eq!(pair[1].end,bytes.len());assert!(tag_pair(bytes,29).is_some());}#[test]fn different_names_and_incomplete_tags_do_not_false_match(){assert!(tag_pair(b"<a><b></b>",2).is_none());assert!(tag_pair(b"<a x='unterminated>",2).is_none());}}
