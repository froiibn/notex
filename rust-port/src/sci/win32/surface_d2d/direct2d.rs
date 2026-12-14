//! The libraries of Direct2D, DirectWrite and Direct3D: `LoadD2D`, `ReleaseD2D` and
//! `CreateD3D`. They are loaded when they are first needed, so that an editor that draws
//! with GDI starts without them.

use std::ffi::c_void;
use std::ptr;
use std::sync::{LazyLock, Mutex, PoisonError};

use windows::core::{Interface, GUID, HRESULT};
use windows::Win32::Graphics::Direct2D::{ID2D1Factory1, D2D1_FACTORY_OPTIONS, D2D1_FACTORY_TYPE, D2D1_FACTORY_TYPE_MULTI_THREADED};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0,
    D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_9_1, D3D_FEATURE_LEVEL_9_2, D3D_FEATURE_LEVEL_9_3,
};
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_FLAG, D3D11_SDK_VERSION};
use windows::Win32::Graphics::DirectWrite::{IDWriteFactory1, DWRITE_FACTORY_TYPE, DWRITE_FACTORY_TYPE_SHARED};
use windows_sys::core::{s, w, PCSTR, PCWSTR};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

/// What makes everything else. Both can be used from any thread.
#[derive(Clone)]
pub(crate) struct Direct2d {
    pub d2d: ID2D1Factory1,
    pub dwrite: IDWriteFactory1,
}

/// `pD2DFactory` and `pIDWriteFactory`.
static FACTORIES: Mutex<Option<Direct2d>> = Mutex::new(None);

type D2d1CreateFactory = unsafe extern "system" fn(D2D1_FACTORY_TYPE, *const GUID, *const D2D1_FACTORY_OPTIONS, *mut *mut c_void) -> HRESULT;
type DWriteCreateFactory = unsafe extern "system" fn(DWRITE_FACTORY_TYPE, *const GUID, *mut *mut c_void) -> HRESULT;
type D3d11CreateDevice = unsafe extern "system" fn(
    adapter: *mut c_void,
    driver_type: D3D_DRIVER_TYPE,
    software: *mut c_void,
    flags: D3D11_CREATE_DEVICE_FLAG,
    feature_levels: *const D3D_FEATURE_LEVEL,
    feature_level_count: u32,
    sdk_version: u32,
    device: *mut Option<ID3D11Device>,
    feature_level: *mut D3D_FEATURE_LEVEL,
    immediate_context: *mut *mut c_void,
) -> HRESULT;

/// `DLLFunction` of a system library, which stays loaded.
///
/// # Safety
/// `F` is the type of that function.
unsafe fn system_function<F: Copy>(library: PCWSTR, name: PCSTR) -> Option<F> {
    const { assert!(size_of::<F>() == size_of::<usize>()) };
    unsafe {
        let module = LoadLibraryExW(library, ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        let function = if module.is_null() { None } else { GetProcAddress(module, name) };
        function.map(|function| std::mem::transmute_copy(&function))
    }
}

/// `LoadD2D`: the factories, made when there are none. `None` when Direct2D or DirectWrite
/// cannot be used.
pub(crate) fn load() -> Option<Direct2d> {
    let mut factories = FACTORIES.lock().unwrap_or_else(PoisonError::into_inner);
    if factories.is_none() {
        *factories = create_factories();
    }
    factories.clone()
}

/// `ReleaseD2D`: drop the factories. They live on as long as something made by them is used.
pub fn release() {
    let factories = FACTORIES.lock().unwrap_or_else(PoisonError::into_inner).take();
    drop(factories);
}

fn create_factories() -> Option<Direct2d> {
    let options = D2D1_FACTORY_OPTIONS::default();
    let (mut d2d, mut dwrite) = (ptr::null_mut(), ptr::null_mut());
    // SAFETY: the types are those of the functions, and both give a new reference to the
    // interface that is asked for.
    unsafe {
        // A multi threaded factory in case Scintilla is used with multiple GUI threads
        let create: D2d1CreateFactory = system_function(w!("d2d1.dll"), s!("D2D1CreateFactory"))?;
        create(D2D1_FACTORY_TYPE_MULTI_THREADED, &ID2D1Factory1::IID, &options, &mut d2d).ok().ok()?;
        let d2d = ID2D1Factory1::from_raw(d2d);
        let create: DWriteCreateFactory = system_function(w!("dwrite.dll"), s!("DWriteCreateFactory"))?;
        create(DWRITE_FACTORY_TYPE_SHARED, &IDWriteFactory1::IID, &mut dwrite).ok().ok()?;
        Some(Direct2d { d2d, dwrite: IDWriteFactory1::from_raw(dwrite) })
    }
}

/// `CreateD3D`: a device for drawing with Direct2D, made by the hardware or, if that fails,
/// by the Warp software rasterizer.
pub(super) fn create_d3d() -> Option<ID3D11Device> {
    static CREATE: LazyLock<Option<D3d11CreateDevice>> = LazyLock::new(|| unsafe { system_function(w!("d3d11.dll"), s!("D3D11CreateDevice")) });
    const FEATURE_LEVELS: [D3D_FEATURE_LEVEL; 7] = [
        D3D_FEATURE_LEVEL_11_1,
        D3D_FEATURE_LEVEL_11_0,
        D3D_FEATURE_LEVEL_10_1,
        D3D_FEATURE_LEVEL_10_0,
        D3D_FEATURE_LEVEL_9_3,
        D3D_FEATURE_LEVEL_9_2,
        D3D_FEATURE_LEVEL_9_1,
    ];
    let create = (*CREATE)?;
    [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP].into_iter().find_map(|driver_type| {
        let mut device = None;
        let result = unsafe {
            create(
                ptr::null_mut(),
                driver_type,
                ptr::null_mut(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                FEATURE_LEVELS.as_ptr(),
                FEATURE_LEVELS.len() as u32,
                D3D11_SDK_VERSION,
                &mut device,
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        device.filter(|_| result.is_ok())
    })
}
