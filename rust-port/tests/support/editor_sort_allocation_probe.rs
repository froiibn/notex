// Standalone allocation gate; run with GNU and static MSVC rustc.
// rustc --edition=2024 -O rust-port/tests/support/editor_sort_allocation_probe.rs -o <output.exe>
#[path = "../../src/scintilla_editor_sort.rs"]
mod native_sort;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static TRACK:Cell<bool>=const{Cell::new(false)};static ALLOCS:Cell<usize>=const{Cell::new(0)};}
struct Counting;
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if TRACK.try_with(Cell::get).unwrap_or(false) {
            ALLOCS.with(|n| n.set(n.get() + 1));
        }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        if TRACK.try_with(Cell::get).unwrap_or(false) {
            ALLOCS.with(|n| n.set(n.get() + 1));
        }
        unsafe { System.realloc(p, l, size) }
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;
fn main() {
    let mut runs = 0;
    for size in [0, 1, 2, 16, 17, 32, 33, 65, 256, 1024, 65536] {
        let mut input: Vec<_> = (0..size).map(|i| ((i * 37 + 11) % 19, i)).collect();
        for heap in [false, true] {
            ALLOCS.with(|n| n.set(0));
            TRACK.with(|n| n.set(true));
            if heap {
                native_sort::heap(&mut input, &|a, b| a.0 < b.0)
            } else {
                native_sort::sort(&mut input, |a, b| a.0 < b.0)
            }
            TRACK.with(|n| n.set(false));
            let count = ALLOCS.with(Cell::get);
            assert_eq!(count, 0, "sort allocated for size={size}, heap={heap}");
            assert!(input.windows(2).all(|p| p[0].0 <= p[1].0));
            runs += 1;
        }
    }
    println!(
        "PASS {runs} allocation-counted introsort/heap calls through65,536 records: zero heap allocations"
    );
}
