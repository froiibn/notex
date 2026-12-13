//! Unit tests of the objects for OLE: what the original leaves undefined or does wrong, and
//! how long everything lives. What the methods answer is compared with the original in
//! `tests/sci_ole_oracle_reference.rs`.

use std::cell::Cell;

use windows::Win32::System::Com::DATADIR_GET;
use windows_sys::core::w;
use windows_sys::Win32::Foundation::{GlobalFree, DRAGDROP_S_CANCEL, HANDLE};
use windows_sys::Win32::System::Com::{DATADIR_SET, DVASPECT_CONTENT, STGMEDIUM_0, TYMED_ISTREAM};
use windows_sys::Win32::System::Memory::GlobalFlags;
use windows_sys::Win32::System::Ole::{CF_UNICODETEXT, DROPEFFECT_COPY};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyWindow, GetPropW, WM_LBUTTONDOWN, WM_MOUSEMOVE};

use super::*;
use crate::sci::editor::Message;
use crate::sci::win32::scintilla_win::test_support::{global_memory, memory_bytes, session, wide_bytes};
use crate::sci::win32::scintilla_win::tests::{on_bench, Bench};

/// Text of another program, in whatever medium a test wants.
#[implement(IDraggedData)]
pub struct TestData {
    /// What `QueryGetData` answers for text.
    pub has_text: i32,
    /// And whether there is the format of a rectangle.
    pub rectangular: bool,
    /// What `GetData` answers.
    pub result: i32,
    /// What it says about the medium.
    pub kind: i32,
    /// The bytes of the memory, or a null handle.
    pub memory: Option<Vec<u8>>,
    /// Instead of memory.
    pub stream: Option<IUnknown>,
    /// Who releases the medium, instead of its receiver.
    pub owner: Option<IUnknown>,
    /// The last memory.
    pub given: Cell<HANDLE>,
}

impl TestData {
    pub fn new(memory: Option<Vec<u8>>) -> Self {
        Self { has_text: S_OK, rectangular: false, result: S_OK, kind: TYMED_HGLOBAL, memory, stream: None, owner: None, given: Cell::new(ptr::null_mut()) }
    }
}

/// Something to count references of.
#[implement(IEnumFORMATETC)]
pub struct Counted;

impl IEnumFORMATETC_Impl for Counted_Impl {
    fn Next(&self, _count: u32, _formats: *mut Com::FORMATETC, _fetched: *mut u32) -> HRESULT {
        HRESULT(E_NOTIMPL)
    }
    fn Skip(&self, _count: u32) -> Result<()> {
        HRESULT(E_NOTIMPL).ok()
    }
    fn Reset(&self) -> Result<()> {
        HRESULT(E_NOTIMPL).ok()
    }
    fn Clone(&self) -> Result<IEnumFORMATETC> {
        Err(HRESULT(E_NOTIMPL).into())
    }
}

/// How many references there are.
pub fn references(object: &impl Interface) -> u32 {
    let object = object.as_raw();
    // SAFETY: any interface begins like this, and the count is the same afterwards.
    unsafe {
        let unknown = IUnknown::from_raw_borrowed(&object).unwrap();
        (unknown.vtable().AddRef)(object);
        (unknown.vtable().Release)(object)
    }
}

impl IDraggedData_Impl for TestData_Impl {
    unsafe fn GetData(&self, format: *const FORMATETC, medium: *mut STGMEDIUM) -> HRESULT {
        let FORMATETC { cfFormat, ptd, dwAspect, lindex, tymed } = unsafe { *format };
        session().say(format!("GetData {cfFormat} {} {dwAspect} {lindex} {tymed}", ptd.is_null()));
        if self.result >= 0 {
            self.given.set(self.memory.as_ref().map_or(ptr::null_mut(), |bytes| global_memory(bytes)));
            let owner = self.owner.clone().map_or(ptr::null_mut(), Interface::into_raw);
            let data = match &self.stream {
                Some(stream) => STGMEDIUM_0 { pstm: stream.clone().into_raw() },
                None => STGMEDIUM_0 { hGlobal: self.given.get() },
            };
            unsafe { medium.write(STGMEDIUM { tymed: self.kind as u32, u: data, pUnkForRelease: owner }) };
        }
        HRESULT(self.result)
    }
    unsafe fn QueryGetData(&self, format: *const FORMATETC) -> HRESULT {
        let FORMATETC { cfFormat, ptd, dwAspect, lindex, tymed } = unsafe { *format };
        session().say(format!("QueryGetData {cfFormat} {} {dwAspect} {lindex} {tymed}", ptd.is_null()));
        HRESULT(match cfFormat {
            CF_UNICODETEXT => self.has_text,
            _ if self.rectangular => S_OK,
            _ => S_FALSE,
        })
    }
    unsafe fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> HRESULT {
        panic!("a method that is not known to be used");
    }
    unsafe fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, _: *mut FORMATETC) -> HRESULT {
        panic!("a method that is not known to be used");
    }
    unsafe fn SetData(&self, _: *const FORMATETC, _: *const STGMEDIUM, _: BOOL) -> HRESULT {
        panic!("a method that is not known to be used");
    }
    unsafe fn EnumFormatEtc(&self, _: u32, _: *mut *mut c_void) -> HRESULT {
        panic!("a method that is not known to be used");
    }
    unsafe fn DAdvise(&self, _: *const FORMATETC, _: u32, _: *mut c_void, _: *mut u32) -> HRESULT {
        panic!("a method that is not known to be used");
    }
    unsafe fn DUnadvise(&self, _: u32) -> HRESULT {
        panic!("a method that is not known to be used");
    }
    unsafe fn EnumDAdvise(&self, _: *mut *mut c_void) -> HRESULT {
        panic!("a method that is not known to be used");
    }
}

const MK_LBUTTON: usize = 1;
const GMEM_INVALID_HANDLE: u32 = 0x8000;

const TEXT_FORMAT: Com::FORMATETC =
    Com::FORMATETC { cfFormat: CF_UNICODETEXT, ptd: ptr::null_mut(), dwAspect: DVASPECT_CONTENT, lindex: -1, tymed: TYMED_HGLOBAL as u32 };

fn wide(text: &str) -> Vec<u8> {
    wide_bytes(&text.encode_utf16().collect::<Vec<_>>())
}

fn code<T>(result: Result<T>) -> i32 {
    result.map_or_else(|error| error.code().0, |_| S_OK)
}

/// The drop target of the window.
fn target() -> IDropTarget {
    session().drop_target.borrow().clone().unwrap()
}

/// What OLE gets when "text" is dragged, kept after that.
fn drag(bench: &Bench) -> (IDataObject, IDropSource) {
    let kept = Rc::new(Cell::new(None));
    let keep = Rc::clone(&kept);
    bench.session.drag_watch.replace(Some(Box::new(move || keep.set(session().dragged.borrow().clone()))));
    bench.set_text("text");
    bench.send(Message::SelectAll, 0, 0);
    for (message, x) in [(WM_LBUTTONDOWN, 30), (WM_MOUSEMOVE, 60)] {
        bench.message(message, MK_LBUTTON, 5 << 16 | x);
    }
    kept.take().expect("a drag")
}

/// Drop data at the start of the text.
fn drop_on(target: &IDropTarget, data: &IDataObject) -> (i32, u32) {
    let mut effect = DROPEFFECT(7);
    let result = unsafe { target.Drop(data, MODIFIERKEYS_FLAGS(8), POINTL { x: 12, y: 22 }, &mut effect) };
    (code(result), effect.0)
}

/// Memory that was freed, right after that.
pub fn is_free(memory: HANDLE) -> bool {
    unsafe { GlobalFlags(memory) == GMEM_INVALID_HANDLE }
}

/// OLE, or another program through it, may hold everything longer than the window exists.
#[test]
fn interfaces_outlive_the_window() {
    on_bench(|bench| {
        let target = target();
        let (data, source) = drag(bench);
        let mut medium = unsafe { data.GetData(&TEXT_FORMAT) }.unwrap();
        let formats = unsafe { data.EnumFormatEtc(DATADIR_GET.0 as u32) }.unwrap();
        unsafe { DestroyWindow(bench.hwnd) };

        let other: IDataObject = other_data(TestData::new(Some(wide("other"))));
        let mut effect = DROPEFFECT(7);
        unsafe {
            for result in [
                code(target.DragEnter(&other, MODIFIERKEYS_FLAGS(1), POINTL::default(), &mut effect)),
                code(target.DragLeave()),
                data.QueryGetData(&TEXT_FORMAT).0,
                code(data.GetData(&TEXT_FORMAT)),
                drop_on(&target, &other).0,
            ] {
                assert_eq!(result, CO_E_OBJNOTCONNECTED);
            }
            assert_eq!(effect, DROPEFFECT_NONE);
            effect = DROPEFFECT(7);
            assert_eq!(code(target.DragOver(MODIFIERKEYS_FLAGS(1), POINTL::default(), &mut effect)), CO_E_OBJNOTCONNECTED);
            assert_eq!(effect, DROPEFFECT_NONE);
            assert!(session().take_log().iter().all(|line| !line.starts_with("GetData") && !line.starts_with("QueryGetData")));
            // What does not need the window
            assert_eq!(source.QueryContinueDrag(true, MODIFIERKEYS_FLAGS(1)).0, DRAGDROP_S_CANCEL);
            assert!(data.EnumFormatEtc(DATADIR_GET.0 as u32).is_ok());
            let mut format = [Com::FORMATETC::default()];
            assert_eq!(formats.Next(&mut format, None).0, S_OK);
            assert_eq!(format, [TEXT_FORMAT]);
            // And the text that somebody has already
            assert_eq!(memory_bytes(medium.u.hGlobal.0), wide("text"));
            windows::Win32::System::Ole::ReleaseStgMedium(&mut medium);
        }
        assert_eq!((references(&target), references(&data), references(&formats)), (1, 2, 1));
    });
}

pub fn other_data(data: TestData) -> IDataObject {
    ComObject::new(data).cast().unwrap()
}

/// Nobody but OLE has the objects, and they do not keep the window.
#[test]
fn references_are_counted() {
    on_bench(|bench| {
        let window = bench.window();
        let before = Rc::weak_count(&window);
        let registered = target();
        assert_eq!(references(&registered), 2);
        let (data, source) = drag(bench);
        assert_eq!((references(&data), references(&source)), (2, 2));
        assert_eq!(Rc::weak_count(&window), before + 1);
        drop((data, source));
        assert_eq!(Rc::weak_count(&window), before);
        OleDragAndDrop.revoke(bench.hwnd);
        assert_eq!(references(&registered), 1);
        drop(registered);
        assert_eq!(Rc::weak_count(&window), before - 1);
    });
}

#[test]
fn null_addresses_are_refused() {
    on_bench(|bench| {
        let target = target();
        let (data, _source) = drag(bench);
        unsafe {
            let nowhere: *mut DROPEFFECT = ptr::null_mut();
            assert_eq!(code(target.DragEnter(&data, MODIFIERKEYS_FLAGS(1), POINTL::default(), nowhere)), E_POINTER);
            assert_eq!(code(target.DragOver(MODIFIERKEYS_FLAGS(1), POINTL::default(), nowhere)), E_POINTER);
            assert_eq!(code(target.Drop(&data, MODIFIERKEYS_FLAGS(1), POINTL::default(), nowhere)), E_POINTER);
            assert_eq!(data.QueryGetData(ptr::null()).0, E_POINTER);
            assert_eq!(code(data.GetData(ptr::null())), E_POINTER);
            assert_eq!((data.vtable().GetData)(data.as_raw(), &TEXT_FORMAT, ptr::null_mut()).0, E_POINTER);
            assert_eq!(data.GetCanonicalFormatEtc(&TEXT_FORMAT, ptr::null_mut()).0, E_POINTER);
            assert_eq!((data.vtable().EnumFormatEtc)(data.as_raw(), DATADIR_GET.0 as u32, ptr::null_mut()).0, E_POINTER);
            assert_eq!((data.vtable().base__.QueryInterface)(data.as_raw(), &IDataObject::IID, ptr::null_mut()).0, E_POINTER);
            // Cleared after a failure
            let mut formats = ptr::dangling_mut();
            assert_eq!((data.vtable().EnumFormatEtc)(data.as_raw(), DATADIR_SET as u32, &mut formats).0, E_FAIL);
            assert!(formats.is_null());
        }
    });
}

#[test]
fn a_medium_is_released_once() {
    on_bench(|bench| {
        let target = target();
        bench.send(Message::SetUndoCollection, 0, 0);
        // By whom it belongs to: its receiver, or somebody else who then keeps the memory
        for owned in [false, true] {
            bench.set_text("");
            let owner: IUnknown = Counted.into();
            let data = ComObject::new(TestData { owner: owned.then(|| owner.clone()), ..TestData::new(Some(wide("drop"))) });
            assert_eq!(drop_on(&target, &data.cast().unwrap()), (S_OK, DROPEFFECT_COPY));
            assert_eq!(bench.text(), "drop");
            assert_eq!(is_free(data.given.get()), !owned);
            assert_eq!(references(&owner), if owned { 2 } else { 1 });
            if owned {
                unsafe { GlobalFree(data.given.get()) };
            }
        }
    });
}

/// Text that has no NUL, or that another one follows.
#[test]
fn text_ends_with_its_memory() {
    on_bench(|bench| {
        let target = target();
        let two_texts = [wide("one"), wide("two")].concat();
        // The size of memory may be rounded up, so it is full up to a round size.
        let unterminated = "x".repeat(4096);
        let unterminated_bytes = wide(&unterminated)[..8192].to_vec();
        for (memory, expected) in [(two_texts, "one"), (unterminated_bytes, &unterminated[..]), (vec![0; 64], "")] {
            bench.set_text("");
            assert_eq!(drop_on(&target, &other_data(TestData::new(Some(memory)))).0, S_OK);
            assert_eq!(bench.text(), expected);
        }
    });
}

/// An interface is not text.
#[test]
fn another_medium_is_refused() {
    on_bench(|bench| {
        let stream: IUnknown = Counted.into();
        let data = TestData { kind: TYMED_ISTREAM, stream: Some(stream.clone()), ..TestData::new(None) };
        assert_eq!(drop_on(&target(), &other_data(data)).0, DV_E_TYMED);
        assert_eq!((bench.text(), references(&stream)), (String::new(), 1));
    });
}

/// Whatever goes wrong inside ends as a status, and OLE gets an error.
#[test]
fn a_panic_becomes_a_status() {
    on_bench(|bench| {
        let target = target();
        let (data, _source) = drag(bench);
        let other = other_data(TestData::new(Some(wide("x"))));
        let mut effect = DROPEFFECT(7);
        unsafe { target.DragEnter(&other, MODIFIERKEYS_FLAGS(1), POINTL::default(), &mut effect) }.unwrap();
        let status = || bench.send(Message::GetStatus, 0, 0);
        assert_eq!(status(), 0);
        let window = bench.window();
        {
            let _borrowed = window.base.model_mut();
            assert_eq!(code(unsafe { target.DragOver(MODIFIERKEYS_FLAGS(1), POINTL::default(), &mut effect) }), E_FAIL);
        }
        assert_eq!(status(), 1);
        assert!(unsafe { data.EnumFormatEtc(DATADIR_GET.0 as u32) }.is_ok());
        assert_eq!(code(unsafe { target.DragOver(MODIFIERKEYS_FLAGS(1), POINTL::default(), &mut effect) }), S_OK);
    });
}

/// The real OLE, for a window on the desktop of the test. Nothing is dragged.
#[test]
fn ole_takes_the_target_and_gives_it_back() {
    on_bench(|bench| {
        let window = bench.window();
        let before = Rc::weak_count(&window);
        let fake = system::replace_system(None);
        assert!(OleDragAndDrop.initialise());
        // Which succeeds differently when the application has done it already
        assert!(OleDragAndDrop.initialise());
        OleDragAndDrop.uninitialise();
        let registered = || unsafe { GetPropW(bench.hwnd, w!("OleDropTargetInterface")) };
        assert!(registered().is_null());
        OleDragAndDrop.register(bench.hwnd, &window);
        assert!(!registered().is_null());
        assert_eq!(Rc::weak_count(&window), before + 1);
        OleDragAndDrop.revoke(bench.hwnd);
        assert!(registered().is_null());
        assert_eq!(Rc::weak_count(&window), before);
        OleDragAndDrop.uninitialise();
        system::replace_system(fake);
    });
}
