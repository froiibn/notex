//! Whole editor windows painted through Direct2D: the original window, editor and
//! SurfaceD2D.cxx against the ported ones (`src/sci/win32/surface_d2d.rs`). The scenes are
//! those of `tests/sci_surface_gdi_window_reference.rs`, and so is the private desktop.
//!
//! `Technology::DirectWriteDC` draws on whatever device context it gets, so these windows
//! are painted into bitmaps and every pixel is compared. The targets for a window of the
//! other technologies put their pixels on the screen by themselves, and nothing can read
//! them from there on a desktop that is not shown. So what is compared is the content of the
//! target when its drawing ends, not how it gets to the screen: `EndDraw` of Direct2D is
//! replaced for this process by a function that copies the pixels first.

use std::sync::Mutex;

use windows::core::{Interface, HRESULT as ComResult};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1RenderTarget, ID2D1RenderTarget_Vtbl, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_PROPERTIES1,
    D2D1_MAP_OPTIONS_READ,
};
use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_READWRITE};
use windows_sys::Win32::Graphics::Gdi::{DeleteObject, GetObjectW, BITMAP};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyCursor, GetIconInfo, HCURSOR, ICONINFO};

use super::*;
use crate::sci_surface_d2d_oracle_reference::{fresh_factory, references};
use crate::sci::win32::cursor::load_reverse_arrow_cursor;
use crate::sci::win32::scintilla_win::seam::{RenderTarget, RenderTargets, TargetRequest, WindowTargetProperties};
use crate::sci::win32::surface_d2d::targets::WindowTargets;
use crate::sci::win32::surface_d2d::{self, direct2d};

unsafe extern "C" {
    fn notex_win_oracle_reverse_arrow_cursor(dpi: u32) -> HCURSOR;
}

const DIRECT_WRITE: usize = 1;
const DIRECT_WRITE_RETAIN: usize = 2;
const DIRECT_WRITE_DC: usize = 3;
const DIRECT_WRITE_1: usize = 4;

/// Like `both`, with a technology and maybe text in both directions.
fn both_direct2d<T>(seed: u64, technology: usize, with: impl Fn(&Bench) -> T) -> [T; 2] {
    both(seed, |bench| {
        fresh_factory();
        let mut rng = Rng::new(seed ^ 0xD2D);
        if rng.chance(20) {
            // From one technology to another, with what has been made for the first
            bench.send(m(Message::SetTechnology), DIRECT_WRITE_DC, 0);
            bench.send(m(Message::TextHeight), 0, 0);
        }
        bench.send(m(Message::SetTechnology), technology, 0);
        assert_eq!(bench.send(m(Message::GetTechnology), 0, 0), technology as isize, "Direct2D");
        if rng.chance(40) {
            // Only for Unicode
            bench.send(m(Message::SetCodePage), 65001, 0);
            bench.send(m(Message::SetBidirectional), rng.range(1, 2) as usize, 0);
        }
        if rng.chance(30) {
            bench.send(m(Message::SetLayoutThreads), 4, 0);
        }
        with(bench)
    })
}

/// An image of a window with its width.
type Image = (i32, Vec<u8>);

/// Compare images and numbers of both sides. It also depends a little on what the process
/// has drawn before, and the original differs from itself by a few pixels then. So when the
/// images differ, both draw the same once more. Returns how often that was, and the number
/// of colours of each image.
fn compare(seed: u64, technology: usize, with: impl Fn(&Bench) -> (Vec<Image>, Vec<isize>)) -> (usize, Vec<usize>) {
    for attempt in 0..4 {
        let [original, port] = both_direct2d(seed, technology, &with);
        assert_eq!(original.1, port.1, "technology {technology}, seed {seed}");
        assert_eq!(original.0.len(), port.0.len());
        let mut differences = original.0.iter().zip(&port.0).filter(|(a, b)| a != b);
        let Some((a, b)) = differences.next() else {
            return (attempt, original.0.iter().map(|image| colours(&image.1)).collect());
        };
        assert_eq!(a.0, b.0, "technology {technology}, seed {seed}");
        assert!(attempt < 3, "technology {technology}, seed {seed}: {}", difference(&a.1, &b.1, a.0));
    }
    unreachable!()
}

/// Compare a window for each seed. Most of them must have some colours.
fn compare_all(seeds: impl Iterator<Item = u64>, technology: usize, with: impl Fn(u64, &Bench) -> (Vec<Image>, Vec<isize>)) {
    let (mut again, mut most_colours) = (0, Vec::new());
    for seed in seeds {
        let (attempts, colours) = compare(seed, technology, |bench| with(seed, bench));
        again += attempts;
        most_colours.extend(colours);
    }
    most_colours.sort_unstable();
    let half = most_colours[most_colours.len() / 2];
    eprintln!("technology {technology}: {} windows, {half} colours in half of them, {again} drawn again", most_colours.len());
    assert!(half > 50);
    assert!(again * 10 <= most_colours.len());
}

fn metrics(bench: &Bench) -> Vec<isize> {
    let lines = (0..4).map(|line| bench.send(m(Message::TextHeight), line, 0));
    let positions = (0..200).map(|position| bench.send(m(Message::PointXFromPosition), 0, position));
    let points = (0..60).map(|x| bench.send(m(Message::PositionFromPoint), x * 5, (x as isize * 37) % 200));
    lines.chain(positions).chain(points).collect()
}

#[test]
fn painted_windows_match_original() {
    on_bench(|| {
        compare_all(seeds(120), DIRECT_WRITE_DC, |_, bench| {
            let canvas = Canvas::new(Pixels::Section(32, true), WIDTH, HEIGHT);
            let mut painted = Vec::new();
            for focus in [false, true] {
                bench.session.quietly(|| bench.send(m(Message::SetFocus), focus.into(), 0));
                canvas.fill_randomly(1);
                bench.send(WM_PRINTCLIENT, canvas.hdc.expose_provenance(), PRF_CLIENT as isize);
                painted.push((WIDTH, canvas.read()));
            }
            bench.run(&Op::Paint(Some([20, 10, 200, 90])));
            (painted, metrics(bench))
        });
    });
}

type EndDraw = unsafe extern "system" fn(*mut c_void, *mut u64, *mut u64) -> ComResult;

/// `EndDraw` of the system for each kind of target that is watched, with its table.
static END_DRAW: Mutex<Vec<(usize, EndDraw)>> = Mutex::new(Vec::new());

thread_local! {
    /// What was drawn on targets since this was set.
    static DRAWN: RefCell<Option<Vec<Image>>> = const { RefCell::new(None) };
}

/// The pixels of a target.
fn content(target: &ID2D1RenderTarget) -> windows::core::Result<Image> {
    unsafe {
        let context: ID2D1DeviceContext = target.cast()?;
        target.Flush(None, None)?;
        let size = target.GetPixelSize();
        let properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: target.GetPixelFormat(),
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        let bitmap = context.CreateBitmap(size, None, 0, &properties)?;
        bitmap.CopyFromRenderTarget(None, target, None)?;
        let mapped = bitmap.Map(D2D1_MAP_OPTIONS_READ)?;
        let row = |y| std::slice::from_raw_parts(mapped.bits.add((y * mapped.pitch) as usize), size.width as usize * 4);
        let pixels = (0..size.height).flat_map(row).copied().collect();
        bitmap.Unmap()?;
        Ok((size.width as i32, pixels))
    }
}

unsafe extern "system" fn watched_end_draw(this: *mut c_void, tag1: *mut u64, tag2: *mut u64) -> ComResult {
    unsafe {
        DRAWN.with_borrow_mut(|drawn| {
            if let Some(drawn) = drawn {
                drawn.push(content(ID2D1RenderTarget::from_raw_borrowed(&this).unwrap()).expect("the pixels of a target"));
            }
        });
        let table = *this.cast::<usize>();
        let end_draw = END_DRAW.lock().unwrap().iter().find(|(watched, _)| *watched == table).unwrap().1;
        end_draw(this, tag1, tag2)
    }
}

/// Replace `EndDraw` for all targets like this one.
fn watch(target: &dyn RenderTarget) {
    unsafe {
        let table = *target.surface_id().cast::<*mut ID2D1RenderTarget_Vtbl>();
        let mut watched = END_DRAW.lock().unwrap();
        if watched.iter().any(|(watched, _)| *watched == table as usize) {
            return;
        }
        let slot = &raw mut (*table).EndDraw;
        watched.push((table as usize, *slot));
        let mut protection = 0;
        assert_ne!(VirtualProtect(slot.cast(), size_of::<EndDraw>(), PAGE_READWRITE, &mut protection), 0);
        *slot = watched_end_draw;
        VirtualProtect(slot.cast(), size_of::<EndDraw>(), protection, &mut protection);
    }
}

/// What is drawn on the targets for windows while this runs.
fn drawn(bench: &Bench, run: impl FnOnce()) -> Vec<Image> {
    let hwnd = bench.parent;
    for request in [TargetRequest::Window(WindowTargetProperties { hwnd, width: 10, height: 10, dpi: 96.0, retain_contents: false }), TargetRequest::SwapChain { hwnd }] {
        let targets = WindowTargets::default();
        targets.create(request);
        watch(&*targets.target().expect("a target for a window"));
    }
    DRAWN.set(Some(Vec::new()));
    run();
    DRAWN.take().unwrap()
}

#[test]
fn shown_windows_match_original() {
    on_bench(|| {
        for technology in [DIRECT_WRITE, DIRECT_WRITE_RETAIN, DIRECT_WRITE_1] {
            compare_all(seeds(25).map(|seed| seed + 40_000), technology, |seed, bench| {
                let mut rng = Rng::new(seed);
                let images = drawn(bench, || {
                    bench.run(&Op::Paint(None));
                    let (width, height) = (rng.range(40, 400) as i32, rng.range(30, 300) as i32);
                    unsafe { SetWindowPos(bench.hwnd, ptr::null_mut(), 0, 0, width, height, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE) };
                    bench.run(&Op::Paint(None));
                });
                assert!(images.len() > 1, "{} paintings", images.len());
                (images, metrics(bench))
            });
        }
    });
}

/// The call tip has a target of its own, and the completion list draws on a bitmap with a
/// target for device contexts.
#[test]
fn painted_popups_match_original() {
    on_bench(|| {
        for technology in [DIRECT_WRITE, DIRECT_WRITE_RETAIN, DIRECT_WRITE_DC, DIRECT_WRITE_1] {
            let mut again = 0;
            for seed in seeds(15) {
                let (attempts, colours) = compare(seed + 50_000, technology, |bench| {
                    let mut rng = Rng::new(seed);
                    bench.run(&Op::Focus(true));
                    let mut images = drawn(bench, || {
                        let tip = show_call_tip(bench, &mut rng);
                        unsafe {
                            InvalidateRect(tip, ptr::null(), 0);
                            UpdateWindow(tip);
                        }
                    });
                    images.drain(..images.len() - 1);
                    bench.send(m(Message::CallTipCancel), 0, 0);
                    images.push(print_popup(show_list(bench, &mut rng), "a list"));
                    bench.send(m(Message::AutoCCancel), 0, 0);
                    (images, Vec::new())
                });
                again += attempts;
                assert!(colours.len() == 2 && colours.iter().all(|&colours| colours > 3), "{colours:?} colours");
            }
            eprintln!("technology {technology}: call tips and lists, {again} drawn again");
        }
    });
}

/// A window that is gone leaves nothing that was made by the factory.
#[test]
fn windows_release_their_targets() {
    on_bench(|| {
        for technology in [DIRECT_WRITE, DIRECT_WRITE_DC, DIRECT_WRITE_1] {
            let held = Cell::new(Vec::new());
            for seed in 0..4 {
                both_direct2d(seed, technology, |bench| {
                    bench.run(&Op::Paint(None));
                    unsafe { SetWindowPos(bench.hwnd, ptr::null_mut(), 0, 0, 200, 150, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE) };
                    bench.run(&Op::Paint(None));
                    show_list(bench, &mut Rng::new(seed));
                    let factory = direct2d::load().unwrap().d2d;
                    held.set([held.take(), vec![factory]].concat());
                });
            }
            let held: Vec<u32> = held.take().iter().map(references).collect();
            // The last one is still loaded.
            assert_eq!(held, [0, 0, 0, 0, 0, 0, 0, 1], "technology {technology}");
        }
    });
}

/// The size of a cursor, where it points to and its pixels.
fn cursor_pixels(cursor: HCURSOR) -> (u32, u32, i32, i32, Vec<u8>) {
    unsafe {
        let mut info = ICONINFO::default();
        assert_ne!(GetIconInfo(cursor, &mut info), 0);
        let mut bitmap = BITMAP::default();
        assert_ne!(GetObjectW(info.hbmColor, size_of::<BITMAP>() as i32, (&raw mut bitmap).cast()), 0);
        let mut pixels = vec![0; (bitmap.bmWidthBytes * bitmap.bmHeight) as usize];
        windows_sys::Win32::Graphics::Gdi::GetBitmapBits(info.hbmColor, pixels.len() as i32, pixels.as_mut_ptr().cast());
        DeleteObject(info.hbmColor);
        DeleteObject(info.hbmMask);
        DestroyCursor(cursor);
        (info.xHotspot, info.yHotspot, bitmap.bmWidth, bitmap.bmHeight, pixels)
    }
}

#[test]
fn the_reverse_arrow_matches_original() {
    on_bench(|| {
        start_session().real_surfaces.set(true);
        unsafe { notex_win_oracle_prepare_again() };
        for dpi in [96, 120, 144, 168, 192, 240, 288, 384] {
            let original = cursor_pixels(unsafe { notex_win_oracle_reverse_arrow_cursor(dpi) });
            let port = cursor_pixels(load_reverse_arrow_cursor(dpi, Some(&surface_d2d::paint_arrow)));
            let gdi = cursor_pixels(load_reverse_arrow_cursor(dpi, None));
            assert_eq!((original.0, original.1, original.2, original.3), (port.0, port.1, port.2, port.3), "{dpi}");
            assert!(original.4 == port.4, "{dpi}: {}", difference(&original.4, &port.4, original.2));
            eprintln!("{dpi}: {} x {}, {} colours and {} with GDI", original.2, original.3, colours(&original.4), colours(&gdi.4));
            assert!(original.4 != gdi.4, "{dpi}: drawn by Direct2D");
        }
    });
}
