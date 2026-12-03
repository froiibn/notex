//! Recent File menu placement; the original popup remains usable by the sidebar.
use std::{cell::RefCell, io, ptr::null_mut};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Default)]
pub struct RecentMenu {
    state: RefCell<Option<Placement>>,
}
struct Placement {
    parent: HMENU,
    source: HMENU,
    position: u32,
    wrapper: Item,
    detached: bool,
    inline_count: usize,
}
impl Drop for Placement {
    fn drop(&mut self) {
        // Attached menus belong to their native parent. Only the detached
        // original popup is ours; the parent owns every inline clone.
        if self.detached && unsafe { IsMenu(self.source) } != 0 {
            unsafe { DestroyMenu(self.source) };
        }
    }
}
impl RecentMenu {
    /// Call after updating `source` on the UI thread. Both handles must remain
    /// the same for this controller's lifetime. The source popup must initially
    /// be a direct child of `parent`. No visible window is required.
    pub fn apply(&self, parent: HMENU, source: HMENU, in_submenu: bool) -> io::Result<()> {
        if parent == source || unsafe { IsMenu(parent) } == 0 || unsafe { IsMenu(source) } == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid recent menu handles",
            ));
        }
        let mut state = self.state.borrow_mut();
        if state.is_none() {
            let position = (0..count(parent)?)
                .find(|position| unsafe { GetSubMenu(parent, *position as i32) } == source)
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "The recent popup is not attached to the File menu",
                    )
                })?;
            *state = Some(Placement {
                parent,
                source,
                position,
                wrapper: Item::read(parent, position)?,
                detached: false,
                inline_count: 0,
            });
        }
        let state = state.as_mut().unwrap();
        if state.parent != parent || state.source != source {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "A recent menu controller cannot change its native menus",
            ));
        }
        if in_submenu {
            if state.detached {
                state.wrapper.insert(parent, state.position)?;
                state.detached = false;
            }
            while state.inline_count != 0 {
                delete(parent, state.position + 1)?;
                state.inline_count -= 1;
            }
            return Ok(());
        }
        // Allocate complete independent subtrees before touching the File menu.
        // Their labels, command IDs, checks, disabled state and item data come
        // from the already localized/refreshed sidebar popup.
        let mut items = (0..count(source)?)
            .map(|position| Item::clone_tree(source, position))
            .collect::<io::Result<Vec<_>>>()?;
        if !state.detached {
            state.wrapper = Item::read(parent, state.position)?;
        }
        let mut inserted = 0u32;
        for item in &mut items {
            if let Err(error) = item.insert(parent, state.position + inserted) {
                // The old arrangement is still intact until all inserts pass.
                for _ in 0..inserted {
                    delete(parent, state.position)?;
                }
                return Err(error);
            }
            inserted += 1;
        }
        if !state.detached {
            if unsafe { RemoveMenu(parent, state.position + inserted, MF_BYPOSITION) } == 0 {
                let error = io::Error::last_os_error();
                for _ in 0..inserted {
                    delete(parent, state.position)?;
                }
                return Err(error);
            }
            state.detached = true;
        }
        let old_count = state.inline_count;
        state.inline_count += inserted as usize;
        for _ in 0..old_count {
            delete(parent, state.position + inserted)?;
            state.inline_count -= 1;
        }
        Ok(())
    }
}

fn count(menu: HMENU) -> io::Result<u32> {
    u32::try_from(unsafe { GetMenuItemCount(menu) }).map_err(|_| io::Error::last_os_error())
}
fn delete(menu: HMENU, position: u32) -> io::Result<()> {
    if unsafe { DeleteMenu(menu, position, MF_BYPOSITION) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
struct OwnedMenu(HMENU);
impl OwnedMenu {
    fn popup() -> io::Result<Self> {
        let menu = unsafe { CreatePopupMenu() };
        if menu.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(menu))
        }
    }
    fn transfer(&mut self) {
        self.0 = null_mut();
    }
}
impl Drop for OwnedMenu {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { DestroyMenu(self.0) };
        }
    }
}
struct Item {
    info: MENUITEMINFOW,
    text: Vec<u16>,
    child: Option<OwnedMenu>,
}
impl Item {
    fn read(menu: HMENU, position: u32) -> io::Result<Self> {
        let mut info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE
                | MIIM_STATE
                | MIIM_ID
                | MIIM_SUBMENU
                | MIIM_STRING
                | MIIM_BITMAP
                | MIIM_CHECKMARKS
                | MIIM_DATA,
            ..Default::default()
        };
        if unsafe { GetMenuItemInfoW(menu, position, 1, &raw mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // Recent menus contain strings/separators, never callbacks or owner draw.
        if info.fType & (MFT_OWNERDRAW | MFT_BITMAP) != 0 {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Unsupported recent menu item type",
            ));
        }
        let mut text = vec![0; info.cch as usize + 1];
        info.dwTypeData = text.as_mut_ptr();
        info.cch = text.len() as u32;
        if unsafe { GetMenuItemInfoW(menu, position, 1, &raw mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            info,
            text,
            child: None,
        })
    }
    fn clone_tree(menu: HMENU, position: u32) -> io::Result<Self> {
        let mut item = Self::read(menu, position)?;
        if !item.info.hSubMenu.is_null() {
            let child = OwnedMenu::popup()?;
            for position in 0..count(item.info.hSubMenu)? {
                Self::clone_tree(item.info.hSubMenu, position)?.insert(child.0, position)?;
            }
            item.info.hSubMenu = child.0;
            item.child = Some(child);
        }
        Ok(item)
    }
    fn insert(&mut self, menu: HMENU, position: u32) -> io::Result<()> {
        self.info.dwTypeData = self.text.as_mut_ptr();
        if unsafe { InsertMenuItemW(menu, position, 1, &raw const self.info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if let Some(child) = &mut self.child {
            child.transfer();
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/preferences_recent_menu_tests.rs"]
mod tests;
