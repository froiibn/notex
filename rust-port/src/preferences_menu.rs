//! Preserve localized menu captions while hiding/restoring their displayed key
//! hints. The command IDs and accelerator dispatch remain unchanged.
use std::{cell::RefCell,collections::{HashMap,HashSet}};
use windows_sys::Win32::{Foundation::HWND,UI::WindowsAndMessaging::*};
type MenuKey = (usize,u32);
type Captions = HashMap<MenuKey,(Vec<u16>,Vec<u16>)>;
thread_local!{static CAPTIONS:RefCell<Captions>=RefCell::new(HashMap::new());}
pub fn apply(window:HWND,root:HMENU){let hide=super::with_current(|s|s.hide_menu_shortcuts);if root.is_null(){return;}CAPTIONS.with(|cache|{let mut cache=cache.borrow_mut();let mut live=HashSet::new();walk(root,hide,&mut cache,&mut live);cache.retain(|key,_|live.contains(key));});unsafe{DrawMenuBar(window)};}
fn walk(menu:HMENU,hide:bool,cache:&mut Captions,live:&mut HashSet<MenuKey>){
    for position in 0..unsafe{GetMenuItemCount(menu)}.max(0)as u32{
        let submenu=unsafe{GetSubMenu(menu,position as i32)};if !submenu.is_null(){walk(submenu,hide,cache,live);}
        let mut buffer=vec![0u16;8192];let mut info=MENUITEMINFOW{cbSize:std::mem::size_of::<MENUITEMINFOW>()as u32,fMask:MIIM_STRING|MIIM_ID,dwTypeData:buffer.as_mut_ptr(),cch:8191,..Default::default()};if unsafe{GetMenuItemInfoW(menu,position,1,&raw mut info)}==0{continue;}buffer.truncate(info.cch as usize);let key=(menu as usize,position);live.insert(key);
        let value=if hide{
            if buffer.contains(&9){let stripped=buffer[..buffer.iter().position(|&c|c==9).unwrap()].to_vec();cache.insert(key,(buffer.clone(),stripped.clone()));Some(stripped)}else{None}
        }else{cache.remove(&key).and_then(|(original,stripped)|(buffer==stripped).then_some(original))};
        if let Some(mut value)=value{value.push(0);info.fMask=MIIM_STRING;info.dwTypeData=value.as_mut_ptr();info.cch=(value.len()-1)as u32;unsafe{SetMenuItemInfoW(menu,position,1,&raw const info)};}
    }
}
