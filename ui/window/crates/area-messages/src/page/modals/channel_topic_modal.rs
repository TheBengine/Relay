// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/ChannelTopicModal.tsx and utils/ChannelTopicModalUtils.ts

use base::Id;
use css::{ChannelTopicModal as styles, Markup as markup_styles};
use markdown::{MarkdownContext, MarkdownOptions, SafeMarkdown};
use state::{channels, navigation};
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use view::prelude::*;

pub fn get_channel_topic_info(channel_id: Id) -> Option<(Str, Str)> {
    let channel = channels().get_channel(channel_id)?;
    let topic = channel.topic.clone().filter(|topic| !topic.is_empty())?;
    Some((topic, format!("#{}", channel.name.as_deref().unwrap_or("null")).into()))
}

#[component]
pub fn ChannelTopicModal(channel_id: Id) -> Node {
    let pathname = navigation().pathname();
    let opened_at = use_ref(with!((pathname) move || pathname));
    use_effect(pathname.clone(), move || {
        if opened_at.get() != pathname {
            modal_commands::pop_by_type::<ChannelTopicModal>();
        }
    });
    let Some((topic, title)) = get_channel_topic_info(channel_id) else { return Node::Empty };
    let options = MarkdownOptions {
        channel_id: Some(channel_id),
        disable_emoji_info_card: true,
        ..MarkdownOptions::of(MarkdownContext::StandardWithoutJumbo)
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="channel.channel-topic-modal.modal-root">
            <modal::Header title={title} data-flx="channel.channel-topic-modal.modal-header" />
            <modal::Content className={styles::selectable} data-flx="channel.channel-topic-modal.selectable">
                <modal::ContentLayout data-flx="channel.channel-topic-modal.modal-content-layout">
                    <div className={cx![markup_styles::markup, styles::topic]} data-flx="channel.channel-topic-modal.topic">
                        <SafeMarkdown content={topic} options={options} />
                    </div>
                </modal::ContentLayout>
            </modal::Content>
        </modal::Root>
    }
}
