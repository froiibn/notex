//! Preserve native standard-library equal-key permutations for cached selections.
// Compatibility reimplementation of libstdc++ 15 introsort (GNU toolchain) and
// Microsoft STL 14.44 introsort (MSVC). Equal-range ordering affects which range
// has already changed if an editor callback throws partway through insertion.
// GNU algorithm notices: Copyright 2001-2025 Free Software Foundation, Inc.;
// Copyright 1994 Hewlett-Packard Company; Copyright 1996 Silicon Graphics
// Computer Systems, Inc. GPL-3.0-or-later WITH GCC-exception-3.1.
// MSVC algorithm notice: Copyright (c) Microsoft Corporation.
// MSVC-part license: Apache-2.0 WITH LLVM-exception

fn insertion<T: Copy, F: Fn(T, T) -> bool>(items: &mut [T], first: usize, last: usize, less: &F) {
    for index in first + 1..last {
        let value = items[index];
        let mut hole = index;
        while hole > first && less(value, items[hole - 1]) {
            items[hole] = items[hole - 1];
            hole -= 1;
        }
        items[hole] = value;
    }
}
fn adjust<T: Copy, F: Fn(T, T) -> bool>(
    items: &mut [T],
    mut hole: usize,
    count: usize,
    value: T,
    less: &F,
) {
    let top = hole;
    let mut child = hole;
    while child < (count - 1) / 2 {
        child = 2 * (child + 1);
        if less(items[child], items[child - 1]) {
            child -= 1;
        }
        items[hole] = items[child];
        hole = child;
    }
    if count & 1 == 0 && child == (count - 2) / 2 {
        child = 2 * (child + 1);
        items[hole] = items[child - 1];
        hole = child - 1;
    }
    while hole > top {
        let parent = (hole - 1) / 2;
        if !less(items[parent], value) {
            break;
        }
        items[hole] = items[parent];
        hole = parent;
    }
    items[hole] = value;
}
pub(super) fn heap<T: Copy, F: Fn(T, T) -> bool>(items: &mut [T], less: &F) {
    let count = items.len();
    if count < 2 {
        return;
    }
    for parent in (0..count / 2).rev() {
        adjust(items, parent, count, items[parent], less);
    }
    for end in (1..count).rev() {
        let value = items[end];
        items[end] = items[0];
        adjust(items, 0, end, value, less);
    }
}
#[cfg(not(target_env = "msvc"))]
fn partition<T: Copy, F: Fn(T, T) -> bool>(
    items: &mut [T],
    first: usize,
    last: usize,
    less: &F,
) -> usize {
    let a = first + 1;
    let b = first + (last - first) / 2;
    let c = last - 1;
    let median = if less(items[a], items[b]) {
        if less(items[b], items[c]) {
            b
        } else if less(items[a], items[c]) {
            c
        } else {
            a
        }
    } else if less(items[a], items[c]) {
        a
    } else if less(items[b], items[c]) {
        c
    } else {
        b
    };
    items.swap(first, median);
    let mut left = first + 1;
    let mut right = last;
    loop {
        while less(items[left], items[first]) {
            left += 1;
        }
        right -= 1;
        while less(items[first], items[right]) {
            right -= 1;
        }
        if left >= right {
            return left;
        }
        items.swap(left, right);
        left += 1;
    }
}
#[cfg(not(target_env = "msvc"))]
fn quick<T: Copy, F: Fn(T, T) -> bool>(
    items: &mut [T],
    first: usize,
    mut last: usize,
    mut limit: usize,
    less: &F,
) {
    while last - first > 16 {
        if limit == 0 {
            heap(&mut items[first..last], less);
            return;
        }
        limit -= 1;
        let cut = partition(items, first, last, less);
        quick(items, cut, last, limit, less);
        last = cut;
    }
}
#[cfg(target_env = "msvc")]
fn median<T: Copy, F: Fn(T, T) -> bool>(
    items: &mut [T],
    first: usize,
    middle: usize,
    last: usize,
    less: &F,
) {
    if less(items[middle], items[first]) {
        items.swap(middle, first);
    }
    if less(items[last], items[middle]) {
        items.swap(last, middle);
        if less(items[middle], items[first]) {
            items.swap(middle, first);
        }
    }
}
#[cfg(target_env = "msvc")]
fn partition<T: Copy, F: Fn(T, T) -> bool>(
    items: &mut [T],
    first: usize,
    last: usize,
    less: &F,
) -> (usize, usize) {
    let middle = first + (last - first) / 2;
    let inclusive = last - 1;
    if inclusive - first > 40 {
        let step = (inclusive - first + 1) / 8;
        let twice = step * 2;
        median(items, first, first + step, first + twice, less);
        median(items, middle - step, middle, middle + step, less);
        median(items, inclusive - twice, inclusive - step, inclusive, less);
        median(items, first + step, middle, inclusive - step, less);
    } else {
        median(items, first, middle, inclusive, less);
    }
    let mut pivot_first = middle;
    let mut pivot_last = pivot_first + 1;
    while first < pivot_first
        && !less(items[pivot_first - 1], items[pivot_first])
        && !less(items[pivot_first], items[pivot_first - 1])
    {
        pivot_first -= 1;
    }
    while pivot_last < last
        && !less(items[pivot_last], items[pivot_first])
        && !less(items[pivot_first], items[pivot_last])
    {
        pivot_last += 1;
    }
    let mut forward = pivot_last;
    let mut backward = pivot_first;
    loop {
        while forward < last {
            if less(items[pivot_first], items[forward]) {
                forward += 1;
                continue;
            } else if less(items[forward], items[pivot_first]) {
                break;
            } else if pivot_last != forward {
                items.swap(pivot_last, forward);
                pivot_last += 1;
            } else {
                pivot_last += 1;
            }
            forward += 1;
        }
        while first < backward {
            let previous = backward - 1;
            if less(items[previous], items[pivot_first]) {
                backward -= 1;
                continue;
            } else if less(items[pivot_first], items[previous]) {
                break;
            } else {
                pivot_first -= 1;
                if pivot_first != previous {
                    items.swap(pivot_first, previous);
                }
            }
            backward -= 1;
        }
        if backward == first && forward == last {
            return (pivot_first, pivot_last);
        }
        if backward == first {
            if pivot_last != forward {
                items.swap(pivot_first, pivot_last);
            }
            pivot_last += 1;
            items.swap(pivot_first, forward);
            pivot_first += 1;
            forward += 1;
        } else if forward == last {
            backward -= 1;
            pivot_first -= 1;
            if backward != pivot_first {
                items.swap(backward, pivot_first);
            }
            pivot_last -= 1;
            items.swap(pivot_first, pivot_last);
        } else {
            backward -= 1;
            items.swap(forward, backward);
            forward += 1;
        }
    }
}
#[cfg(target_env = "msvc")]
fn quick<T: Copy, F: Fn(T, T) -> bool>(
    items: &mut [T],
    mut first: usize,
    mut last: usize,
    mut ideal: usize,
    less: &F,
) {
    loop {
        if last - first <= 32 {
            insertion(items, first, last, less);
            return;
        }
        if ideal == 0 {
            heap(&mut items[first..last], less);
            return;
        }
        let (low, high) = partition(items, first, last, less);
        ideal = (ideal >> 1) + (ideal >> 2);
        if low - first < last - high {
            quick(items, first, low, ideal, less);
            first = high;
        } else {
            quick(items, high, last, ideal, less);
            last = low;
        }
    }
}
pub(super) fn sort<T: Copy, F: Fn(T, T) -> bool>(items: &mut [T], less: F) {
    let count = items.len();
    if count < 2 {
        return;
    }
    #[cfg(target_env = "msvc")]
    {
        quick(items, 0, count, count, &less);
    }
    #[cfg(not(target_env = "msvc"))]
    {
        let limit = (usize::BITS - 1 - count.leading_zeros()) as usize * 2;
        quick(items, 0, count, limit, &less);
        insertion(items, 0, count, &less);
    }
}

#[cfg(feature = "native-lexer-reference-tests")]
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Record {
    pub keys: [isize; 4],
    pub identity: usize,
}
#[cfg(feature = "native-lexer-reference-tests")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_sort_reference(
    records: *mut Record,
    length: usize,
    heap_only: bool,
) {
    let records = if length == 0 {
        &mut []
    } else {
        unsafe { std::slice::from_raw_parts_mut(records, length) }
    };
    if heap_only {
        heap(records, &|a, b| a.keys < b.keys)
    } else {
        sort(records, |a, b| a.keys < b.keys)
    }
}
