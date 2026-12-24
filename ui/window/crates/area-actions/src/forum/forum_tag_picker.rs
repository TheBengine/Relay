// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/components/ForumTagPicker.tsx

use super::can_use_tag;
use super::forum_tag_pill::ForumTagPill;
use base::constants::thread_constants::MAX_APPLIED_TAGS_PER_THREAD;
use base::{tr, wire, Id};
use css::Forum as styles;
use icons::{TagIcon, Weight};
use state::forum::forum_channel_utils::{get_forum_tags, is_tag_required};
use state::Channel;
use std::rc::Rc;
use ui::button::{Button, ButtonVariant};
use ui_base::floating::Placement;
use ui_base::popover::{Popout, PopoutRender};
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn without(selected: &[Id], id: Id) -> Vec<Id> {
    selected.iter().copied().filter(|known| *known != id).collect()
}

#[component]
pub fn ForumTagPicker(forum: Rc<Channel>, selected: Vec<Id>, on_change: Callback<Vec<Id>>) -> Node {
    let is_full = selected.len() >= MAX_APPLIED_TAGS_PER_THREAD as usize;
    let pill = |tag: &wire::ForumTag| {
        let id = tag.id;
        let is_selected = selected.contains(&id);
        let toggle = with!((selected, on_change) move || {
            let next = if is_selected { without(&selected, id) } else { selected.iter().copied().chain([id]).collect() };
            on_change.call(next);
        });
        jsx! {
            <ForumTagPill
                key={id.to_string()}
                tag={tag}
                selected={is_selected}
                disabled={!can_use_tag(&forum, tag.moderated) || (!is_selected && is_full)}
                onClick={toggle}
            />
        }
    };
    jsx! {
        <div className={styles::tagPicker} data-flx="forum.forum-tag-picker.tag-picker">
            <div className={styles::tagRow} data-flx="forum.forum-tag-picker.tag-row">
                {forum.available_tags().iter().map(pill).collect::<Vec<_>>()}
            </div>
            <span className={styles::hint} data-flx="forum.forum-tag-picker.hint">
                {tr!("You can pick up to {count} tags.", count = MAX_APPLIED_TAGS_PER_THREAD)}
            </span>
        </div>
    }
}

/// What a popout shows is drawn once; its own state keeps up with what is picked.
#[component]
fn ForumTagPopoutContent(forum: Rc<Channel>, initial: Vec<Id>, on_change: Callback<Vec<Id>>) -> Node {
    let selected = use_state(|| initial.clone());
    let change = move |next: Vec<Id>| {
        selected.set(next.clone());
        on_change.call(next);
    };
    jsx! {
        <div className={styles::tagPopout} data-flx="forum.forum-composer-tags.tag-popout">
            <ForumTagPicker forum={forum} selected={selected.get()} onChange={change} />
        </div>
    }
}

/// The button "Add tags" and the tags of the post that is being written.
#[component]
pub fn ForumComposerTags(forum: Rc<Channel>, selected: Vec<Id>, on_change: Callback<Vec<Id>>) -> Node {
    let chosen = get_forum_tags(&forum, &selected);
    let latest = use_ref(|| (selected.clone(), on_change.clone()));
    latest.set((selected.clone(), on_change.clone()));
    let render = with!((forum) move |_: PopoutRender| {
        let (initial, _) = latest.get();
        let change = move |next: Vec<Id>| latest.get().1.call(next);
        jsx! { <ForumTagPopoutContent forum={&forum} initial={initial} onChange={change} /> }
    });
    let is_missing = is_tag_required(&forum) && chosen.is_empty();
    let pill = |tag: wire::ForumTag| {
        let id = tag.id;
        let remove = with!((selected, on_change) move || on_change.call(without(&selected, id)));
        jsx! { <ForumTagPill key={id.to_string()} tag={tag} selected={true} onClick={remove} /> }
    };
    let sign = jsx! { <TagIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="forum.forum-composer-tags.tag-icon" /> };
    jsx! {
        <div className={styles::composerTags} data-flx="forum.forum-composer-tags.composer-tags">
            <Popout position={Placement::TOP_START} render={render}>
                <Button variant={ButtonVariant::Secondary} small={true} fitContent={true} leftIcon={sign} aria-haspopup="dialog"
                    data-flx="forum.forum-composer-tags.button.add-tags">
                    {tr!("Add tags")}
                </Button>
            </Popout>
            {chosen.into_iter().map(pill).collect::<Vec<_>>()}
            {is_missing.then(|| jsx! {
                <span className={styles::hint} data-flx="forum.forum-composer-tags.required">{tr!("Required")}</span>
            })}
        </div>
    }
}
