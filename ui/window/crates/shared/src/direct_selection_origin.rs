// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/DirectSelectionOrigin.ts

//! Which list the user just picked something in, so that this list does not scroll by itself.

use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DirectSelectionSurface {
    GuildRail,
    ChannelList,
    FavoritesList,
}

thread_local! {
    static MARKED: Cell<[bool; 3]> = const { Cell::new([false; 3]) };
}

fn replace(surface: DirectSelectionSurface, marked: bool) -> bool {
    MARKED.with(|all| {
        let mut surfaces = all.get();
        let before = std::mem::replace(&mut surfaces[surface as usize], marked);
        all.set(surfaces);
        before
    })
}

pub fn mark_direct_selection(surface: DirectSelectionSurface) {
    replace(surface, true);
}

pub fn peek_direct_selection(surface: DirectSelectionSurface) -> bool {
    MARKED.with(Cell::get)[surface as usize]
}

pub fn consume_direct_selection(surface: DirectSelectionSurface) -> bool {
    replace(surface, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_mark_counts_once() {
        mark_direct_selection(DirectSelectionSurface::GuildRail);
        assert!(!consume_direct_selection(DirectSelectionSurface::ChannelList));
        assert!(peek_direct_selection(DirectSelectionSurface::GuildRail));
        assert!(consume_direct_selection(DirectSelectionSurface::GuildRail));
        assert!(!consume_direct_selection(DirectSelectionSurface::GuildRail));
    }
}
