// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/ComponentBus.ts

//! Calls to whichever parts of the page are there now. Unlike a slot a call may have many listeners, or none.
//!
//! `FOCUS_TEXTAREA.subscribe(|asked| ...)` listens as long as what it answers is kept, so an effect can answer it.

use base::Id;
use std::cell::RefCell;
use std::rc::Rc;
use std::thread::LocalKey;
use view::{Cleanup, IntoCleanup};

type Listener<P, R> = Rc<dyn Fn(P) -> R>;

#[doc(hidden)]
pub struct Listening<P, R> {
    next: u32,
    listeners: Vec<(u32, Listener<P, R>)>,
    buffered: Vec<P>,
}
impl<P, R> Listening<P, R> {
    const NONE: Self = Self { next: 0, listeners: Vec::new(), buffered: Vec::new() };
}

pub struct Bus<P: 'static, R: 'static = ()>(&'static LocalKey<RefCell<Listening<P, R>>>);

impl<P: Clone, R> Bus<P, R> {
    fn listeners(&self) -> Vec<Listener<P, R>> {
        self.0.with_borrow(|on| on.listeners.iter().map(|(_, run)| run.clone()).collect())
    }

    pub fn dispatch(&self, asked: P) {
        for run in self.listeners() {
            run(asked.clone());
        }
    }

    /// Whoever listens first gets it later, if nobody does now.
    pub fn dispatch_or_buffer(&self, asked: P) {
        if self.has_subscribers() {
            self.dispatch(asked);
        } else {
            self.0.with_borrow_mut(|on| on.buffered.push(asked));
        }
    }

    /// Asks one after the other until an answer is the wanted one.
    pub fn dispatch_to_first_result(&self, asked: P, wanted: impl Fn(&R) -> bool) -> Option<R> {
        self.listeners().into_iter().map(|run| run(asked.clone())).find(|answer| wanted(answer))
    }

    pub fn has_subscribers(&self) -> bool {
        self.0.with_borrow(|on| !on.listeners.is_empty())
    }

    pub fn subscribe(&self, run: impl Fn(P) -> R + 'static) -> Subscription {
        let on = self.0;
        let (id, buffered) = on.with_borrow_mut(|on| {
            on.next += 1;
            on.listeners.push((on.next, Rc::new(run)));
            (on.next, std::mem::take(&mut on.buffered))
        });
        buffered.into_iter().for_each(|asked| self.dispatch(asked));
        Subscription(Some(Box::new(move || {
            // The page may be going away.
            let _ = on.try_with(|on| on.borrow_mut().listeners.retain(|(of, _)| *of != id));
        })))
    }
}

#[must_use = "it stops listening when this is dropped"]
pub struct Subscription(Option<Box<dyn FnOnce()>>);
impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(stop) = self.0.take() {
            stop();
        }
    }
}
impl IntoCleanup for Subscription {
    fn into_cleanup(self) -> Cleanup {
        Cleanup::new(move || drop(self))
    }
}

macro_rules! buses {
    ($($(#[$doc:meta])* $name:ident($asked:ty) $(-> $answer:ty)?;)*) => {$(
        $(#[$doc])*
        pub static $name: Bus<$asked $(, $answer)?> = {
            thread_local! { static ON: RefCell<Listening<$asked, buses!(@answer $($answer)?)>> = const { RefCell::new(Listening::NONE) }; }
            Bus(&ON)
        };
    )*};
    (@answer) => { () };
    (@answer $answer:ty) => { $answer };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExpressionTab {
    Emojis,
    Gifs,
    Memes,
    Stickers,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct FocusTextarea {
    /// `None`: any.
    pub channel: Option<Id>,
    pub enter_keyboard_mode: bool,
}
/// A GIF picked in the picker.
#[derive(Clone, PartialEq, Debug)]
pub struct GifSelect {
    /// `resolveShareUrl`
    pub share_url: base::Str,
    pub auto_send: bool,
}
#[derive(Clone, PartialEq, Debug)]
pub struct MemeSelect {
    pub meme: Rc<base::wire::FavoriteMeme>,
    /// `buildShareUrl`, when it came from a GIF provider.
    pub share_url: Option<base::Str>,
    pub auto_send: bool,
}
#[derive(Clone, PartialEq, Debug)]
pub struct SettingsTab {
    pub tab: base::Str,
    pub section: Option<base::Str>,
}

buses! {
    CHANNEL_DETAILS_OPEN(());
    CHANNEL_MEMBER_LIST_TOGGLE(());
    CHANNEL_PINS_OPEN(Option<Id>);
    THREAD_BROWSER_OPEN(());
    /// The channel of the call.
    COMPACT_VOICE_CALL_EXPANSION_TOGGLE(Id);
    DOWNLOADS_POPOUT_OPEN(());
    /// The message it reacts to.
    EMOJI_PICKER_OPEN(Id);
    EMOJI_PICKER_RERENDER(());
    /// The channel.
    ESCAPE_PRESSED(Id);
    /// The channel and the message that is edited in it.
    EDITING_EXPRESSION_PICKER_TAB_TOGGLE((Id, Id, ExpressionTab));
    EXPRESSION_PICKER_TAB_TOGGLE((Id, ExpressionTab));
    FAVORITE_MEME_SELECT(MemeSelect);
    FOCUS_BOTTOMMOST_MESSAGE(());
    FOCUS_TEXTAREA(FocusTextarea);
    FORCE_JUMP_TO_PRESENT(());
    GIF_SELECT(GifSelect);
    INBOX_OPEN(());
    /// The person.
    INSERT_MENTION(Id);
    /// The channel; `None`: every one.
    LAYOUT_RESIZED(Option<Id>);
    MESSAGE_REVEAL(Id);
    MESSAGE_SEARCH_OPEN(());
    /// The channel.
    MESSAGE_SENT(Id);
    SCROLL_PAGE_DOWN(());
    SCROLL_PAGE_UP(());
    SOUNDBOARD_TOGGLE(());
    STICKER_PICKER_RERENDER(());
    STICKER_SELECT(std::rc::Rc<crate::expressions::guild_sticker::GuildSticker>);
    /// The channel; `None`: this composer is of another one. Otherwise whether it began.
    TEXTAREA_SEND_VOICE_MESSAGE(Id) -> Option<bool>;
    /// The channel; did the composer close something of its own (a reply, for one)?
    TEXTAREA_DISMISS_AFFORDANCE(Id) -> bool;
    /// The channel.
    TEXTAREA_UPLOAD_FILE(Id);
    USER_SETTINGS_TAB_SELECT(SettingsTab);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn listeners() {
        let heard: Rc<Cell<u32>> = Rc::default();
        let listen = |by: u32| {
            let heard = heard.clone();
            move |id: Id| heard.set(heard.get() + by * id.0 as u32)
        };
        ESCAPE_PRESSED.dispatch(Id(5));
        ESCAPE_PRESSED.dispatch_or_buffer(Id(1));
        let one = ESCAPE_PRESSED.subscribe(listen(1));
        assert_eq!(heard.get(), 1);
        let ten = ESCAPE_PRESSED.subscribe(listen(10));
        ESCAPE_PRESSED.dispatch(Id(2));
        assert_eq!(heard.get(), 23);
        drop(one);
        ESCAPE_PRESSED.dispatch_or_buffer(Id(3));
        assert_eq!(heard.get(), 53);
        drop(ten);
        assert!(!ESCAPE_PRESSED.has_subscribers());

        let _other = TEXTAREA_SEND_VOICE_MESSAGE.subscribe(|_| None);
        let _this = TEXTAREA_SEND_VOICE_MESSAGE.subscribe(|id| Some(id == Id(7)));
        assert_eq!(TEXTAREA_SEND_VOICE_MESSAGE.dispatch_to_first_result(Id(7), Option::is_some), Some(Some(true)));
    }
}
