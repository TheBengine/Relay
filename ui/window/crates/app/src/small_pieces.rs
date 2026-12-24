// SPDX-License-Identifier: AGPL-3.0-or-later

//! Memory for the many small pieces a screen is made of. One screen asks for and gives back some hundred thousand of
//! them; the ordinary allocator looks for a fitting gap each time, this one keeps a list per size. Larger pieces go to
//! the ordinary one.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;
use std::ptr::null_mut;

const STEP: usize = 16;
const LARGEST: usize = 512;
const SIZES: usize = LARGEST / STEP;
const BLOCK: usize = 64 * 1024;

struct Lists {
    free: [*mut u8; SIZES],
    /// What is left of the newest block.
    at: *mut u8,
    left: usize,
}

pub struct SmallPieces(UnsafeCell<Lists>);

// SAFETY: the window is one thread; it is built without threads for the browser.
unsafe impl Sync for SmallPieces {}

impl SmallPieces {
    pub const fn new() -> Self {
        Self(UnsafeCell::new(Lists { free: [null_mut(); SIZES], at: null_mut(), left: 0 }))
    }
}

/// The list a piece of this layout is kept in, if it is a small one.
fn list_of(layout: &Layout) -> Option<usize> {
    let is_small = layout.size() <= LARGEST && layout.size() > 0 && layout.align() <= STEP;
    is_small.then(|| (layout.size() - 1) / STEP)
}

// SAFETY: a piece in a list is large enough for every layout of that list and is in use nowhere; blocks are never given
// back, so what was cut from them stays valid.
unsafe impl GlobalAlloc for SmallPieces {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some(list) = list_of(&layout) else { return unsafe { System.alloc(layout) } };
        let lists = unsafe { &mut *self.0.get() };
        let first = lists.free[list];
        if !first.is_null() {
            lists.free[list] = unsafe { first.cast::<*mut u8>().read() };
            return first;
        }
        let size = (list + 1) * STEP;
        if lists.left < size {
            let block = unsafe { System.alloc(Layout::from_size_align_unchecked(BLOCK, STEP)) };
            if block.is_null() {
                return block;
            }
            (lists.at, lists.left) = (block, BLOCK);
        }
        let piece = lists.at;
        lists.at = unsafe { piece.add(size) };
        lists.left -= size;
        piece
    }

    unsafe fn dealloc(&self, piece: *mut u8, layout: Layout) {
        let Some(list) = list_of(&layout) else { return unsafe { System.dealloc(piece, layout) } };
        let lists = unsafe { &mut *self.0.get() };
        unsafe { piece.cast::<*mut u8>().write(lists.free[list]) };
        lists.free[list] = piece;
    }

    unsafe fn realloc(&self, piece: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let wanted = unsafe { Layout::from_size_align_unchecked(size, layout.align()) };
        match (list_of(&layout), list_of(&wanted)) {
            (None, None) => unsafe { System.realloc(piece, layout, size) },
            (old, new) if old == new => piece,
            _ => {
                let made = unsafe { self.alloc(wanted) };
                if !made.is_null() {
                    unsafe {
                        std::ptr::copy_nonoverlapping(piece, made, layout.size().min(size));
                        self.dealloc(piece, layout);
                    }
                }
                made
            }
        }
    }
}
