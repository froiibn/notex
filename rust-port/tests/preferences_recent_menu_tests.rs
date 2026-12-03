use super::*;
fn append(menu: HMENU, id: usize, text: &str, flags: u32) {
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    assert_ne!(unsafe { AppendMenuW(menu, flags, id, text.as_ptr()) }, 0);
}
fn text(menu: HMENU, index: u32) -> String {
    let item = Item::read(menu, index).unwrap();
    String::from_utf16(&item.text[..item.info.cch as usize]).unwrap()
}
struct Fixture {
    parent: OwnedMenu,
    source: HMENU,
    limits: HMENU,
}
impl Fixture {
    fn new() -> Self {
        let parent = OwnedMenu::popup().unwrap();
        let mut source = OwnedMenu::popup().unwrap();
        let mut limits = OwnedMenu::popup().unwrap();
        append(parent.0, 10, "Before", MF_STRING);
        append(
            source.0,
            9000,
            &format!("&1 한글 && {}", "long".repeat(150)),
            MF_STRING,
        );
        append(source.0, 0, "", MF_SEPARATOR);
        append(source.0, 42040, "모두 열기", MF_STRING | MF_GRAYED);
        append(source.0, 42041, "기록 지우기", MF_STRING);
        append(limits.0, 9040, "Disabled", MF_STRING);
        append(limits.0, 9042, "10", MF_STRING | MF_CHECKED);
        let limits_handle = limits.0;
        append(source.0, limits.0 as usize, "History Limit", MF_POPUP);
        limits.transfer();
        let source_handle = source.0;
        append(parent.0, source.0 as usize, "최근 파일(&R)", MF_POPUP);
        source.transfer();
        append(parent.0, 11, "After", MF_STRING);
        Self {
            parent,
            source: source_handle,
            limits: limits_handle,
        }
    }
}

#[test]
fn inline_and_submenu_preserve_commands_localized_labels_checks_and_sidebar() {
    let fixture = Fixture::new();
    let placement = RecentMenu::default();
    for _ in 0..40 {
        placement
            .apply(fixture.parent.0, fixture.source, false)
            .unwrap();
        assert_eq!(count(fixture.parent.0).unwrap(), 7);
        assert_eq!(text(fixture.parent.0, 0), "Before");
        assert_eq!(text(fixture.parent.0, 6), "After");
        assert_eq!(text(fixture.parent.0, 1), text(fixture.source, 0));
        assert_eq!(unsafe { GetMenuItemID(fixture.parent.0, 1) }, 9000);
        assert_ne!(
            Item::read(fixture.parent.0, 3).unwrap().info.fState & MFS_DISABLED,
            0
        );
        let cloned_limits = unsafe { GetSubMenu(fixture.parent.0, 5) };
        assert!(!cloned_limits.is_null() && cloned_limits != fixture.limits);
        assert_ne!(
            Item::read(cloned_limits, 1).unwrap().info.fState & MFS_CHECKED,
            0
        );
        assert_eq!(unsafe { GetMenuItemID(cloned_limits, 1) }, 9042);
        assert_eq!(count(fixture.source).unwrap(), 5);
        assert_eq!(unsafe { GetSubMenu(fixture.source, 4) }, fixture.limits);
        placement
            .apply(fixture.parent.0, fixture.source, true)
            .unwrap();
        assert_eq!(count(fixture.parent.0).unwrap(), 3);
        assert_eq!(unsafe { GetSubMenu(fixture.parent.0, 1) }, fixture.source);
        assert_eq!(text(fixture.parent.0, 1), "최근 파일(&R)");
        assert_eq!(
            unsafe { IsMenu(cloned_limits) },
            0,
            "inline submenu clone leaked"
        );
    }
}

#[test]
fn inline_refresh_tracks_source_state_and_releases_old_child_clones() {
    let fixture = Fixture::new();
    let placement = RecentMenu::default();
    placement
        .apply(fixture.parent.0, fixture.source, false)
        .unwrap();
    let old_clone = unsafe { GetSubMenu(fixture.parent.0, 5) };
    let label: Vec<u16> = "&2 refreshed && path".encode_utf16().chain([0]).collect();
    assert_ne!(
        unsafe {
            InsertMenuW(
                fixture.source,
                1,
                MF_BYPOSITION | MF_STRING,
                9001,
                label.as_ptr(),
            )
        },
        0
    );
    unsafe {
        EnableMenuItem(fixture.source, 42040, MF_BYCOMMAND | MF_ENABLED);
        CheckMenuItem(fixture.limits, 9042, MF_BYCOMMAND | MF_UNCHECKED);
    }
    placement
        .apply(fixture.parent.0, fixture.source, false)
        .unwrap();
    assert_eq!(count(fixture.parent.0).unwrap(), 8);
    assert_eq!(unsafe { GetMenuItemID(fixture.parent.0, 2) }, 9001);
    assert_eq!(text(fixture.parent.0, 2), "&2 refreshed && path");
    assert_eq!(
        Item::read(fixture.parent.0, 4).unwrap().info.fState & MFS_DISABLED,
        0
    );
    let cloned = unsafe { GetSubMenu(fixture.parent.0, 6) };
    assert_eq!(Item::read(cloned, 1).unwrap().info.fState & MFS_CHECKED, 0);
    assert_eq!(unsafe { IsMenu(old_clone) }, 0);
}

#[test]
fn detached_and_attached_ownership_survives_both_drop_orders() {
    let fixture = Fixture::new();
    let placement = RecentMenu::default();
    placement
        .apply(fixture.parent.0, fixture.source, false)
        .unwrap();
    let clone = unsafe { GetSubMenu(fixture.parent.0, 5) };
    let source = fixture.source;
    let limits = fixture.limits;
    drop(fixture);
    assert_ne!(unsafe { IsMenu(source) }, 0);
    assert_eq!(unsafe { IsMenu(clone) }, 0);
    drop(placement);
    assert_eq!(unsafe { IsMenu(source) }, 0);
    assert_eq!(unsafe { IsMenu(limits) }, 0);
    let fixture = Fixture::new();
    let placement = RecentMenu::default();
    placement
        .apply(fixture.parent.0, fixture.source, false)
        .unwrap();
    let source = fixture.source;
    drop(placement);
    assert_eq!(unsafe { IsMenu(source) }, 0);
    assert_eq!(count(fixture.parent.0).unwrap(), 7);
    let fixture = Fixture::new();
    let placement = RecentMenu::default();
    placement
        .apply(fixture.parent.0, fixture.source, false)
        .unwrap();
    placement
        .apply(fixture.parent.0, fixture.source, true)
        .unwrap();
    let source = fixture.source;
    drop(placement);
    assert_ne!(unsafe { IsMenu(source) }, 0);
    drop(fixture);
    assert_eq!(unsafe { IsMenu(source) }, 0);
}

#[test]
fn invalid_handles_or_rebinding_leave_existing_owner_intact() {
    let fixture = Fixture::new();
    let placement = RecentMenu::default();
    assert!(placement.apply(null_mut(), fixture.source, false).is_err());
    assert_eq!(unsafe { GetSubMenu(fixture.parent.0, 1) }, fixture.source);
    placement
        .apply(fixture.parent.0, fixture.source, false)
        .unwrap();
    let other = Fixture::new();
    assert!(placement.apply(other.parent.0, other.source, true).is_err());
    assert_eq!(unsafe { GetSubMenu(other.parent.0, 1) }, other.source);
}
