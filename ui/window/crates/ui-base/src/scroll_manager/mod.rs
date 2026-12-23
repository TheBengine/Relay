// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/ScrollManager.ts

//! The message column's scrolling: it stays at the end, keeps its place while
//! messages load or change their height, jumps to messages and remembers where
//! each channel was. `channel/components/ChannelMessages.tsx` uses it so:
//!
//! ```ignore
//! let manager = use_scroll_manager(ScrollManagerProps { messages, stores, channel, .. });
//! jsx! {
//!     <Scroller handle={manager.scroller()} onScroll={manager.on_scroll()}
//!         onScrollIntent={manager.on_scroll_intent()} onResize={manager.on_resize()}>...</Scroller>
//! }
//! manager.scroll_set_to_bottom(false);
//! ```

mod anchors;
mod jumping;
mod lifecycle;
mod loading;
pub mod message_node_selectors;
mod scrolling;
mod shared;

pub use lifecycle::use_scroll_manager;
pub use shared::*;

use crate::scroller::ScrollerHandle;
use crate::utils::Debounced;
use base::Id;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;

/// What a loaded stretch of messages knows of a jump (`ChannelMessages.jump...`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Jump {
    pub destination_id: Option<Id>,
    /// Not that message but the one so many places further.
    pub destination_offset: i64,
    /// Another number for each jump.
    pub ticket: u32,
    pub kind: JumpType,
    pub highlight: bool,
    pub landed_at_live_edge: bool,
    pub return_message_id: Option<Id>,
    pub return_channel_id: Option<Id>,
    pub return_guild_id: Option<Id>,
}

/// The messages that a channel shows: `ChannelMessages.ts`, one unchanging picture of it per render.
pub trait MessageWindow {
    fn channel_id(&self) -> Id;
    fn ready(&self) -> bool;
    fn loading_more(&self) -> bool;
    fn has_more_before(&self) -> bool;
    fn has_more_after(&self) -> bool;
    /// Shown from what was stored, before the server answered.
    fn cached(&self) -> bool;
    fn len(&self) -> usize;
    fn id_at(&self, index: usize) -> Option<Id>;
    /// The newest one is on its way to the server (`state === 'SENDING'`).
    fn last_is_sending(&self) -> bool;
    /// Also among those that are kept but not shown.
    fn has(&self, id: Id) -> bool;
    fn jump(&self) -> Jump;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn index_of(&self, id: Id) -> Option<usize> {
        (0..self.len()).find(|index| self.id_at(*index) == Some(id))
    }
    fn first(&self) -> Option<Id> {
        self.id_at(0)
    }
    fn last_id(&self) -> Option<Id> {
        self.id_at(self.len().checked_sub(1)?)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RestoredScroll {
    Bottom,
    Anchor { message_id: Id, offset_px: f64 },
}

/// Where the window is: community, channel, message.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Location {
    pub guild_id: Option<Id>,
    pub channel_id: Option<Id>,
    pub message_id: Option<Id>,
}

/// What the manager asks of the stores and commands of messages.
pub trait MessageStores {
    /// `MessageCommands.fetchMessages(channel, before, after, limit)`.
    fn fetch_messages(&self, channel_id: Id, before: Option<Id>, after: Option<Id>, limit: u32);
    /// `MessageCommands.jumpToLiveEdge`.
    fn jump_to_live_edge(&self, channel_id: Id, limit: u32);
    /// `Messages.handleClearJumpTarget`.
    fn clear_jump_target(&self, channel_id: Id, clear_return_target: bool);
    /// `Messages.hasDeferredOlderMessages`: older ones are here already, but not shown.
    fn has_deferred_older_messages(&self, channel_id: Id) -> bool;
    /// `Messages.prependDeferredOlderMessages`.
    fn prepend_deferred_older_messages(&self, channel_id: Id, count: usize);
    /// `MessageCommands.jumpToMessage` with `flash: false, jumpType: INSTANT`.
    fn jump_to_message(&self, channel_id: Id, message_id: Id);
    /// `Messages.setPendingJumpDispatch` with `flash: false, jumpType: INSTANT`.
    fn set_pending_jump(&self, channel_id: Id, message_id: Id);
    /// `NavigationCommands.navigateToMessage(..., 'replace')`.
    fn navigate_to_message(&self, guild_id: Option<Id>, channel_id: Id, message_id: Id);
    /// `Navigation`.
    fn location(&self) -> Location;
    /// `takeRestoredScroll`: where a window that was closed in this channel stood; answers once.
    fn take_restored_scroll(&self, _channel_id: Id) -> Option<RestoredScroll> {
        None
    }
    /// `afterBootReveal`: runs it once the window shows.
    fn after_boot_reveal(&self, task: Box<dyn FnOnce()>) {
        task();
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollChannel {
    pub id: Id,
    pub guild_id: Option<Id>,
    /// `channel_types::*`.
    pub kind: u32,
}

/// `compact`, `windowId` and `canAutoAck` of the source are used by nothing there.
#[derive(Clone)]
pub struct ScrollManagerProps {
    pub messages: Rc<dyn MessageWindow>,
    pub stores: Rc<dyn MessageStores>,
    pub channel: ScrollChannel,
    pub has_pending_unreads: bool,
    pub focus_anchor_id: Option<Id>,
    /// Of the placeholders that stand for messages not loaded, at the usual text size.
    pub unloaded_spacer_height: f64,
    pub allow_history_fetch: bool,
    /// Told `true` when the column reached its end, `false` when it left it.
    pub on_pinned_to_bottom: Callback<bool>,
    pub extra_list_padding: f64,
    /// The message to light up after a jump, and the jump's ticket.
    pub handle_jump_highlight: Callback<(Option<Id>, u32)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Direction {
    Before,
    After,
}

/// The restored position: `Pending` until the messages are there.
#[derive(Clone, Copy, PartialEq)]
enum Initial {
    Pending(Option<f64>),
    Done,
}

struct Data {
    scroller: ScrollerHandle,
    props: RefCell<Rc<ScrollManagerProps>>,
    anchor_automatic: Cell<Option<AnchorData>>,
    anchor_fetch: Cell<Option<AnchorData>>,
    anchor_fetch_fallback: Cell<Option<AnchorData>>,
    anchor_focus: Cell<Option<AnchorData>>,
    load_is_active: Cell<bool>,
    jump_is_active: Cell<bool>,
    pin_is_at_bottom: Cell<bool>,
    pin_is_currently_at_bottom: Cell<bool>,
    pin_is_scrolling_programmatically: Cell<bool>,
    is_disposed: Cell<bool>,
    edit_is_active: Cell<bool>,
    anchor_timer: RefCell<Option<Timer>>,
    anchor_deadline: Cell<f64>,
    deferred_older_timer: RefCell<Option<Timer>>,
    resize_reentry_guard: Cell<bool>,
    resize_container_height: Cell<f64>,
    initial: Cell<Initial>,
    cache_offset_height: Cell<f64>,
    cache_scroll_height: Cell<f64>,
    cache_scroll_top: Cell<f64>,
    cache_previous_scroll_top: Cell<Option<f64>>,
    /// `scrollTop` and `scrollHeight` before older messages were asked for.
    load_prepend_snapshot: Cell<Option<(f64, f64)>>,
    load_last_direction: Cell<Option<Direction>>,
    load_scroll_height_before: Cell<f64>,
    load_paused_until_user_scroll: Cell<bool>,
    pin_pre_update_state: Cell<Option<ScrollPinResult>>,
    cached_view_anchor: Cell<Option<AnchorData>>,
    jump_ticket: Cell<Option<u32>>,
    jump_token: Cell<u32>,
    persist_debounced: Debounced<()>,
}

/// `Copy`; made by [`use_scroll_manager`].
#[derive(Clone, Copy, PartialEq)]
pub struct ScrollManager(Ref<Rc<Data>>);

impl ScrollManager {
    fn data(self) -> Rc<Data> {
        self.0.get()
    }
    fn props(self) -> Rc<ScrollManagerProps> {
        self.data().props.borrow().clone()
    }

    /// `manager.ref`: goes to the `handle` of the `Scroller`.
    pub fn scroller(self) -> ScrollerHandle {
        self.data().scroller
    }
    /// The element that scrolls.
    pub fn viewport(self) -> Option<HtmlElement> {
        self.scroller().viewport()
    }

    /// False until the first position was found; the column is not shown before.
    pub fn is_initialized(self) -> bool {
        self.data().initial.get() == Initial::Done
    }
    pub fn is_ready(self) -> bool {
        self.props().messages.ready()
    }
    pub fn load_is_in_progress(self) -> bool {
        self.data().load_is_active.get() || self.props().messages.loading_more()
    }
    pub fn pin_is_at_bottom(self) -> bool {
        self.data().pin_is_at_bottom.get()
    }
    pub fn jump_is_active(self) -> bool {
        self.data().jump_is_active.get()
    }
    pub fn edit_enter(self) {
        self.data().edit_is_active.set(true);
    }
    pub fn edit_exit(self) {
        self.data().edit_is_active.set(false);
    }

    /// For `onScroll` of the `Scroller`.
    pub fn on_scroll(self) -> Callback<AnyEvent> {
        Callback::new(move |event: AnyEvent| self.handle_scroll(Some(&event)))
    }
    /// For `onScrollIntent` of the `Scroller`.
    pub fn on_scroll_intent(self) -> Callback {
        Callback::new(move |()| self.handle_user_intent())
    }

    fn handle(self) -> Callback {
        Callback::new(move |()| self.scroll_handle())
    }
}
