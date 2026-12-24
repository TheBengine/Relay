// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/components/ForumPostActions.tsx

use crate::reactions::reaction_utils::to_reaction_emoji;
use crate::threads::report_thread_action_error;
use base::Permissions;
use base::tr;
use css::ForumPostActions as styles;
use icons::{BellIcon, CheckIcon, LinkSimpleIcon, SmileyIcon, Weight};
use state::emoji::emoji_types::FlatEmoji;
use state::messaging::reaction_commands::add_reaction;
use state::slots::{self, EmojiPick};
use state::threads::thread_action_rules::can_join_thread_channel;
use state::threads::thread_commands::{join_thread, leave_thread};
use state::{permission, runtime_config, thread_memberships, Channel};
use std::rc::Rc;
use ui::button::{Button, ButtonVariant};
use ui::commands::{text_copy_commands, toast_commands};
use ui_base::floating::Placement;
use ui_base::popover::{Popout, PopoutRender};
use ui_base::theme::rem_from_px;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// Below the first message of a post, which has the number of the post.
#[component]
pub fn ForumPostActions(post: Rc<Channel>) -> Node {
    let busy = use_state(|| false);
    let id = post.id;
    let is_following = thread_memberships().is_member(id);
    let can_react = permission().can(Permissions::ADD_REACTIONS, &*post) && !post.is_locked() && !post.is_archived();
    let can_follow = is_following || can_join_thread_channel(&post);
    let toggle_follow = with!((post) move || {
        let post = post.clone();
        busy.set(true);
        view::spawn(async move {
            let done = if is_following { leave_thread(&post).await } else { join_thread(&post).await };
            if let Err(error) = done {
                report_thread_action_error(&error);
            }
            busy.set(false);
        });
    });
    let guild_id = post.guild_id;
    let copy_link = move || {
        let place = guild_id.map_or_else(|| "@me".to_owned(), |id| id.to_string());
        let link = format!("{}/channels/{place}/{id}", rx::untracked(|| runtime_config().web_app_base_url()));
        view::spawn(async move {
            text_copy_commands::copy(&link, true).await;
        });
        toast_commands::brief_success(tr!("Post link copied"));
    };
    let picker = move |popout: PopoutRender| {
        let close = popout.on_close.clone();
        let on_select = Callback::new(move |(emoji, _): (Rc<FlatEmoji>, bool)| {
            add_reaction(id, id, &to_reaction_emoji(&emoji));
            close.run();
            true
        });
        slots::EMOJI_PICKER.call(EmojiPick { on_select, on_close: popout.on_close, channel: Some(id), as_reaction: true })
    };
    let size = rem_from_px(16.0);
    let smiley = jsx! { <SmileyIcon size={size.clone()} weight={Weight::Bold} data-flx="forum.forum-post-actions.smiley-icon" /> };
    let follow = if is_following {
        jsx! { <CheckIcon size={size.clone()} weight={Weight::Bold} data-flx="forum.forum-post-actions.check-icon" /> }
    } else {
        jsx! { <BellIcon size={size.clone()} weight={Weight::Bold} data-flx="forum.forum-post-actions.bell-icon" /> }
    };
    let link = jsx! { <LinkSimpleIcon size={size} weight={Weight::Bold} data-flx="forum.forum-post-actions.link-icon" /> };
    jsx! {
        <div className={styles::actions} data-flx="forum.forum-post-actions.actions">
            {can_react.then(|| jsx! {
                <Popout position={Placement::TOP_START} render={picker}>
                    <Button variant={ButtonVariant::Secondary} small={true} fitContent={true} leftIcon={smiley}
                        data-flx="forum.forum-post-actions.button.react">
                        {tr!("React to post")}
                    </Button>
                </Popout>
            })}
            {can_follow.then(|| jsx! {
                <Button variant={ButtonVariant::Secondary} small={true} fitContent={true} submitting={busy.get()}
                    aria-pressed={is_following} leftIcon={follow} onClick={toggle_follow} data-flx="forum.forum-post-actions.button.follow">
                    {if is_following { tr!("Following") } else { tr!("Follow") }}
                </Button>
            })}
            <Tooltip text={tr!("Copy post link")} data-flx="forum.forum-post-actions.copy-tooltip">
                <Button variant={ButtonVariant::Secondary} small={true} square={true} icon={link} aria-label={tr!("Copy post link")}
                    onClick={copy_link} data-flx="forum.forum-post-actions.button.copy-link" />
            </Tooltip>
        </div>
    }
}
