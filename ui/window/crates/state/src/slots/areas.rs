// SPDX-License-Identifier: AGPL-3.0-or-later
// What areas offer each other; keep it sorted by owner.

use crate::emoji::emoji_types::FlatEmoji;
use crate::expressions::guild_sticker::GuildSticker;
use crate::guild::guild_commands::GuildBan;
use crate::messaging::composer_key::ComposerKey;
use crate::user::account_gates::AccountGateResult;
use crate::{Channel, Guild, GuildMember, Message, User};
use base::wire::{self, ProfileBadgeResponse, VoiceState};
use base::{Id, Str};
use std::rc::Rc;
use view::{Callback, ElementRef, Node, Ref};

crate::slots! {
    // P1 area-frame
    /// Goes to a channel or a message, past the age and access gates.
    pub OPEN_CHANNEL(OpenChannel);
    /// What a link inside the window does instead of opening the browser.
    pub IN_APP_LINK(InAppLink) -> Option<Callback>;
    /// `handleDeepLinkUrl`: settings and pages of the window.
    pub OPEN_DEEP_LINK(Str);
    pub OPEN_ROLES_PAGE(Id);
    pub SHOW_ACCESS_DENIED(());
    /// `LogoutModal`: "Sign out?"
    pub OPEN_LOGOUT(());
    /// The page inside every layout; `app` draws it inside the router.
    pub WINDOW(()) -> Node;
    /// `showDmActionErrorModal`: why a conversation could not be opened.
    pub DM_ACTION_ERROR(host::http::Error);
    /// `useFluxerDocumentTitle`, a hook: the parts of the title while the page that calls it is there.
    pub USE_DOCUMENT_TITLE(Vec<Str>);

    // P2 area-channels
    pub CHANNEL_ICON(ChannelIcon) -> Node;
    /// `ChannelItemCore`: the row of a text channel that is not there, for "Appearance".
    pub CHANNEL_ITEM_PREVIEW(ChannelItemPreview) -> Node;
    pub CHANNEL_MENU(ChannelMenu);
    /// Header and channel list of the community in the address, with the page beside them.
    pub GUILD_LAYOUT(Node) -> Node;
    pub FAVORITES_LAYOUT(Node) -> Node;
    /// "Create or join a community".
    pub OPEN_ADD_GUILD(());
    pub GUILD_CONTEXT_MENU(MenuFor<Rc<Guild>>) -> Node;
    /// `promptForChannelGate`: "this channel is for adults", then what was confirmed.
    pub ASK_CHANNEL_GATE(ChannelGate);
    /// Lists of invites are drawn from these.
    pub INVITE_LIST_PART(InviteListPart) -> Node;
    /// The communities this person can be invited to, by name.
    pub INVITABLE_COMMUNITIES(Id) -> Vec<InvitableCommunity>;
    /// Makes an invite and sends it to them.
    pub INVITE_TO_COMMUNITY((Id, InvitableCommunity));
    /// Of a folder in the rail, with the communities in it.
    pub GUILD_FOLDER_CONTEXT_MENU(MenuFor<(Option<i64>, Vec<Rc<Guild>>)>) -> Node;
    pub FAVORITES_CONTEXT_MENU(MenuFor<()>) -> Node;
    /// `InviteModal` of a channel.
    pub OPEN_INVITE(Id);
    /// The bell in a channel's header.
    pub CHANNEL_NOTIFICATION_BUTTON(Rc<Channel>) -> Node;
    /// `ChannelNotificationSettingsDropdown`: the menu that bell opens.
    pub CHANNEL_NOTIFICATION_SETTINGS(MenuFor<Rc<Channel>>) -> Node;
    pub CHANNEL_CONTEXT_MENU(MenuFor<Rc<Channel>>) -> Node;

    // P3 area-people
    /// Direct messages and friends, with the page beside them; empty: the friends page.
    pub DM_LAYOUT(Node) -> Node;
    pub GUILD_MEMBERS_PAGE(Id) -> Node;
    /// The members beside this channel, a community's or a group's.
    pub CHANNEL_MEMBERS(Id) -> Node;
    /// The menu of a person (first) in a group (second).
    pub GROUP_DM_MEMBER_CONTEXT_MENU(MenuFor<(Id, Id)>) -> Node;
    pub DM_CONTEXT_MENU(MenuFor<(Rc<Channel>, Option<Rc<User>>)>) -> Node;
    pub GROUP_DM_CONTEXT_MENU(MenuFor<Rc<Channel>>) -> Node;
    pub GROUP_DM_AVATAR(GroupAvatar) -> Node;
    pub EDIT_GROUP(Id);
    pub ADD_FRIENDS_TO_GROUP(Id);
    /// The group and the person whose name in it changes.
    pub CHANGE_GROUP_NICKNAME((Id, Id));
    /// `MuteDMMenuItem`
    pub MUTE_DM_MENU_ITEM(MenuFor<Rc<Channel>>) -> Node;
    /// Asks first.
    pub LEAVE_GROUP(Id);
    /// Asks whether to close this direct conversation, with the name it is called by.
    pub CLOSE_DM((Id, Str));
    /// Above the first message with a person, in a group, and in the notes to oneself.
    pub DM_WELCOME_SECTION((Id, Rc<Channel>)) -> Node;
    pub GROUP_DM_WELCOME_SECTION(Rc<Channel>) -> Node;
    pub PERSONAL_NOTES_WELCOME_SECTION(Id) -> Node;
    /// `DMChannelView`: a direct message or a group, with its header.
    pub DM_CHANNEL_VIEW(Id) -> Node;
    /// "Create group DM" with the people of this channel chosen.
    pub OPEN_CREATE_GROUP_DM(Rc<Channel>);

    // P4 area-messages
    /// The channel in the address, or the message in it, or the thread beside it.
    pub CHANNEL_PAGE(()) -> Node;
    /// Instead of the page of a community with mature content nobody has agreed to yet.
    pub MATURE_CONTENT_GATE(Id) -> Node;
    /// Who writes in a channel now, without oneself and those one has blocked. Followed while drawing.
    pub TYPING_USERS(Id) -> Vec<Rc<User>>;
    /// "Anna is typing...", with the names as the message list writes them.
    pub TYPING_TEXT((Id, Vec<Rc<User>>)) -> Node;
    /// Messages nobody sent, one after another, as "Appearance" and "Accessibility" show them.
    pub MESSAGES_IN_SETTINGS(MessagesInSettings) -> Node;
    /// The messages of a channel one after another, as the inbox shows what is unread.
    pub MESSAGE_STREAM_PREVIEW(MessageStreamPreview) -> Node;
    /// The threads under a channel in the channel list.
    pub SIDEBAR_THREADS(SidebarThreads) -> Node;
    /// Activity and mentions in the threads under a channel.
    pub SIDEBAR_THREAD_ACTIVITY(Id) -> (bool, bool);

    // P5 area-media
    /// `MessageAttachments`: everything of a message below its text.
    pub MESSAGE_ATTACHMENTS(MessageAttachments) -> Node;
    /// `MediaViewerModal`: a picture large over the window, nothing while none is open.
    pub MEDIA_VIEWER(()) -> Node;
    /// `openMediaViewer` with the pictures of a post in a forum, beginning with the one whose number this is.
    pub OPEN_POST_MEDIA(PostMedia);
    /// "Open image in full view", if the viewer can show this file.
    pub FULL_VIEW_LABEL(wire::Attachment) -> Option<Str>;
    /// `isSensitiveMediaHidden`: pictures in this channel are covered or left out. Followed while drawing.
    pub SENSITIVE_MEDIA_HIDDEN(Id) -> bool;
    /// Shows a picture that is only on this computer large over the window.
    pub SHOW_LOCAL_PICTURE(LocalMedia);
    /// `EmbedVideo` of a film that is only on this computer.
    pub LOCAL_VIDEO(LocalMedia) -> Node;

    // P6 area-actions
    /// `PollVotersModal`: who voted, with this answer chosen at first. Its lists are those of the reactions.
    pub OPEN_POLL_VOTERS((Rc<Message>, u32));
    /// `MessageReactions`: the row of reactions below a message.
    pub MESSAGE_REACTIONS(MessageReactionsShown) -> Node;
    /// `MessageThreadChip`: the thread that hangs on a message.
    pub MESSAGE_THREAD_CHIP(Rc<Message>) -> Node;
    /// `MessageContextMenu`, with the items of the picture, sticker or emoji that was clicked.
    pub MESSAGE_MENU(MessageMenu) -> Node;
    /// `SystemMessageUtils.stringify`: "Alex pinned a message to this channel"; nothing for a message somebody wrote.
    pub SYSTEM_MESSAGE_TEXT(Rc<Message>) -> Option<Str>;
    /// The bar above every page: name and buttons of a channel, or `left` on pages that are none.
    pub CHANNEL_HEADER(ChannelHeader) -> Node;
    /// `Message` with `MessagePreviewContext.LIST_POPOUT`: one message as a list outside its channel shows it.
    pub MESSAGE_PREVIEW(MessagePreview) -> Node;
    /// `SearchResultMessageList`: messages of one channel, those of people one has blocked folded together.
    pub MESSAGE_RESULTS(MessageResults) -> Node;
    /// `BarrierBase`: any sentence in place of the composer.
    pub BARRIER_BASE(BarrierShown) -> Node;
    /// `Messages`: everything said in a channel.
    pub MESSAGE_LIST(Rc<Channel>) -> Node;
    /// What stands in place of the composer; the typing people of `channel` above it.
    pub CHANNEL_BARRIER(Barrier) -> Node;
    /// `openChannelFollowModal`; Relay's servers cannot copy announcements yet.
    pub OPEN_CHANNEL_FOLLOW(Id);

    // P5 area-media
    pub MESSAGE_POLL(Rc<Message>) -> Node;
    /// The line "the poll ended", with its result.
    pub POLL_RESULT_MESSAGE(Rc<Message>) -> Node;

    // P6 area-actions
    pub CHANNEL_PINS_BUTTON(Rc<Channel>) -> Node;
    pub THREADS_BUTTON(Rc<Channel>) -> Node;
    pub THREAD_NOTIFICATION_BUTTON(Rc<Channel>) -> Node;
    pub THREAD_CONTEXT_MENU(MenuFor<Rc<Channel>>) -> Node;
    /// `ThreadParentCrumb` before a thread's name; the class of its icon.
    pub THREAD_PARENT_CRUMB((Rc<Channel>, &'static str)) -> Node;
    /// `ThreadSplitView`: the page of a channel with the thread that is open beside it.
    pub THREAD_SPLIT_VIEW((Rc<Channel>, Node)) -> Node;
    pub THREAD_COMPOSER(Rc<Channel>) -> Node;
    pub FORUM_CHANNEL(Rc<Channel>) -> Node;
    pub JUMP_TO_ORIGINAL_POST_BUTTON(Rc<Channel>) -> Node;
    /// What the inbox button opens.
    pub INBOX_POPOUT(()) -> Node;
    pub MESSAGE_ACTION_BAR(MessageActionBar) -> Node;
    /// `getMessagePermissions`, the part a double click on a message asks for.
    pub MESSAGE_PERMISSIONS((Rc<Message>, Rc<Channel>)) -> Option<MessagePermissions>;
    /// "started a thread" and the first line in a thread, by the message's kind.
    pub THREAD_SYSTEM_MESSAGE(Rc<Message>) -> Node;
    /// Below the message a thread began with.
    pub THREAD_STARTER_DIVIDER(Rc<Message>) -> Node;
    /// Below the first message of a post in a forum.
    pub FORUM_POST_ACTIONS(Rc<Channel>) -> Node;
    /// `getMessagePermissions`; the channel when it is not the one the store knows.
    pub MESSAGE_ABILITIES((Rc<Message>, Option<Rc<Channel>>)) -> MessageAbilities;
    /// `MessageReactionsModal`: who reacted, the first reaction chosen.
    pub OPEN_MESSAGE_REACTIONS(Rc<Message>);
    /// `requestMessageReply`
    pub REPLY_TO_MESSAGE((Rc<Message>, Option<Rc<Channel>>));
    /// `requestMessageForward`: opens the window that asks where to.
    pub FORWARD_MESSAGE(MessageForward);
    /// `ExternalLinkWarningModal`
    pub WARN_OF_LINK(Str);
    /// `openCreateThread`: a new thread in this channel, or on this message of it.
    pub OPEN_CREATE_THREAD((Rc<Channel>, Option<Rc<Message>>));
    /// Above the first message of a thread.
    pub THREAD_WELCOME_SECTION(Rc<Channel>) -> Node;

    // P5 area-media
    /// `downloadFile`: saves what stands at an address (`data:` too) under a name.
    pub SAVE_FILE(SaveFile);

    // P7 area-composer
    /// Takes files dropped on or pasted into the messages of a channel.
    pub UPLOAD_MANAGER(UploadManager) -> Node;
    /// `ChannelTextarea`; `true`: a call covers it.
    /// A composer inside something else, with the channel its rules come from and whether it is switched off.
    pub EMBEDDED_COMPOSER((Rc<Channel>, bool, EmbeddedComposer)) -> Node;
    pub CHANNEL_TEXTAREA((Rc<Channel>, bool)) -> Node;
    /// `LexicalRichInput` in a form: Markdown with emojis, mentions and suggestions.
    pub RICH_TEXT_FIELD(RichTextField) -> Node;
    /// `TypingUsers`, told in what it may overflow.
    pub TYPING_USERS_LINE((Rc<Channel>, ElementRef)) -> Node;
    pub TYPING_ANNOUNCER(Rc<Channel>) -> Node;
    /// Instead of a message's text while it is edited.
    pub EDITING_MESSAGE_INPUT(EditingMessageInput) -> Node;

    // P7 area-composer
    /// `MessageUploadProgress`: instead of the files of a message that is on its way.
    pub MESSAGE_UPLOAD_PROGRESS(MessageUpload) -> Node;

    // P8 area-pickers
    /// `ExpressionPickerPopout`: emojis, GIFs, media and stickers, on the page of `expression_picker()`.
    pub EXPRESSION_PICKER(ExpressionPicker) -> Node;
    /// `ExpressionInfoPopout` around a sticker in a message.
    pub STICKER_POPOUT(StickerPopout) -> Node;
    /// `StickerInlineMenuItems`
    pub STICKER_MENU_ITEMS(MenuFor<base::wire::MessageSticker>) -> Node;
    /// `StickerContextMenuItems`: opens the menu of a sticker of a community.
    pub OPEN_STICKER_MENU(StickerMenu);
    /// Whether a picture or GIF is among the favorites; followed while drawing.
    pub MEDIA_IS_FAVORITE(MediaFavorite) -> bool;
    /// Takes it out, or asks for a name and puts it in.
    pub TOGGLE_MEDIA_FAVORITE(MediaFavorite);
    /// `checkEmojiAvailability`: given when this custom emoji cannot be used in the channel, with why if that is known.
    pub EMOJI_LOCK((Id, Rc<Channel>)) -> Option<Option<Str>>;
    pub EMOJI_POPOUT(EmojiPopout) -> Node;
    pub EMOJI_MENU(EmojiMenu);
    /// `ExpressionPickerPopout` with emojis only, for a field outside the message column.
    pub EMOJI_PICKER(EmojiPick) -> Node;
    // P7 area-composer
    /// `LexicalRichInput` for the words beside something that is sent, with its `MessageCharacterCounter`.
    pub COMMENT_INPUT(CommentInput) -> Node;
    /// `GifPickerSelectModal`: a GIF to use as a picture.
    pub GIF_PICKER(GifPick);

    // P9 area-search
    pub OPEN_QUICK_SWITCHER(());
    pub QUICK_SWITCHER_IS_OPEN(()) -> bool;
    /// `WebSearchMenuItems` for this text; a group of its own.
    pub WEB_SEARCH_MENU_ITEMS(MenuFor<Str>) -> Node;
    /// `TranslateMenuItems` for this text; a group of its own.
    pub TRANSLATE_MENU_ITEMS(MenuFor<Str>) -> Node;
    /// The search field in the header with its text, and what it finds.
    pub MESSAGE_SEARCH_BAR(MessageSearchBar) -> Node;
    pub CHANNEL_SEARCH_RESULTS(Rc<Channel>) -> Node;
    /// `SearchResultMessageList`: messages of one channel shown outside its list (found, pinned, a thread's first), with
    /// blocked people and spammers folded.
    pub SEARCH_RESULT_MESSAGES(SearchResultMessages) -> Node;
    /// `useChannelSearchState`, followed while drawing.
    pub CHANNEL_SEARCH(Option<Rc<Channel>>) -> ChannelSearch;
    /// `setIsSearchActive(false)`
    pub HIDE_CHANNEL_SEARCH(Rc<Channel>);

    // P10 area-profiles
    pub USER_POPOUT(UserPopout) -> Node;
    /// `USER_POPOUT` for a child that looks otherwise while the card is open.
    pub USER_POPOUT_FOLLOWED((UserPopout, view::Callback<bool>)) -> Node;
    /// The same beside the member list, where it slides the other way.
    pub MEMBER_POPOUT(MemberPopout) -> Node;
    pub GUILD_MEMBER_CONTEXT_MENU(MenuFor<MemberShown>) -> Node;
    pub VOICE_ACTIVITY_CARD(VoiceActivity) -> Node;
    /// `PreloadableUserPopout` around a message's name or avatar, with the menu of a right click.
    pub AUTHOR_POPOUT(AuthorPopout) -> Node;
    pub USER_AREA_POPOUT(()) -> Node;
    /// `UserProfileBadges`
    pub PROFILE_BADGES(ProfileBadges) -> Node;
    pub CUSTOM_STATUS(CustomStatusShown) -> Node;
    /// `/users/<id>`: opens the profile over the page before it.
    pub OPEN_LINKED_PROFILE(Id);
    /// `RelationshipActionUtils`; all but a request ask first.
    pub CHANGE_RELATIONSHIP(ChangeRelationship);
    pub CHANGE_FRIEND_NICKNAME(Id);
    /// A line about a person that several menus have.
    pub USER_CONTEXT_MENU(MenuFor<Rc<User>>) -> Node;
    pub USER_MENU_ITEM(UserMenuItem) -> Node;
    /// `ManageRolesMenuItem`: the roles of somebody in a community, as a submenu.
    pub MANAGE_ROLES_MENU_ITEM((Id, Id)) -> Node;
    /// What several menus of a person do.
    pub PERSON_ACTION(PersonAction);
    /// `unblockUser`, which says so when it fails.
    pub UNBLOCK_USER(Id);
    /// `openReportUserProfileModal` and `openReportGuildModal`; of a message: `REPORT_MESSAGE`.
    pub OPEN_REPORT(ReportAbout);
    /// `BanDetailsModal`, with what lifts the ban if this person may.
    pub BAN_DETAILS((Rc<GuildBan>, Option<Callback<()>>));

    /// What others see of me, beside the fields that change it.
    pub PROFILE_PREVIEW(ProfilePreview) -> Node;

    // P11 area-settings
    /// The tab, or the one open last.
    pub OPEN_USER_SETTINGS(Option<&'static str>);
    /// The tab and the part of it to begin with, such as `("my_profile", "profile-badges")`.
    pub OPEN_USER_SETTINGS_SECTION((&'static str, Str));
    /// `ComponentBus` `USER_SETTINGS_TAB_SELECT`: another tab in the settings window that is open.
    pub SELECT_USER_SETTINGS_TAB((&'static str, Option<Str>));
    pub SETTINGS_CONTEXT_MENU(MenuFor<()>) -> Node;
    /// `GuildNotificationSettingsModal`
    pub OPEN_GUILD_NOTIFICATION_SETTINGS(Id);
    /// `GuildFolderSettingsModal`, by the number of the folder.
    pub OPEN_GUILD_FOLDER_SETTINGS(i64);
    /// `AccountGateSlate`: what the account needs before it can do this.
    pub ACCOUNT_GATE(AccountGateResult) -> Node;
    /// `AssetSourceModal` and `AssetCropModal`, with what they say about files that cannot be used.
    pub CHOOSE_IMAGE(ChooseImage);

    // P12 area-preferences
    pub QUICK_CSS_EDITOR(()) -> Node;
    /// `RecordDebugModal`, in developer mode.
    pub RECORD_DEBUG(RecordDebug);
    pub NEKO(()) -> Node;
    /// A theme somebody shared, by the code in its address.
    pub OPEN_SHARED_THEME(Str);

    // P13 area-community
    /// `MatureMediaGateDetailsModal`: why a picture is not shown.
    pub OPEN_MATURE_MEDIA_GATE_DETAILS(());
    pub SELF_ASSIGNABLE_ROLES_PAGE(Id) -> Node;
    /// `InviteAcceptModal`, by the code of the invitation.
    pub ACCEPT_INVITE(Str);
    /// `GuildSettingsModal`, at a tab.
    pub OPEN_GUILD_SETTINGS((Id, Option<&'static str>));
    /// `ChannelSettingsModal`, at a tab; also of a category.
    pub OPEN_CHANNEL_SETTINGS((Id, Option<&'static str>));

    // P14 area-calls
    /// `TtsUtils.hasVoices()` and `isSpeaking()`; asked again and again, not followed.
    pub SPEECH(()) -> Speech;
    /// "Voice connected" above the user area.
    pub VOICE_CONNECTION_STATUS(()) -> Node;
    pub VOICE_AUDIO_SETTINGS_MENU(MenuFor<()>) -> Node;
    /// What the call keeps doing whatever page is open: sounds, reconnecting, incoming calls.
    pub CALL_OVERLAYS(()) -> Node;
    pub TOGGLE_SELF_MUTE(());
    pub TOGGLE_SELF_DEAFEN(());
    /// Followed while drawing, like any store.
    pub OWN_AUDIO(()) -> OwnAudio;
    pub VOICE_CONNECTION(()) -> VoiceConnection;
    /// Does the call fill the whole window?
    pub CALL_FULLSCREEN(()) -> bool;
    pub ACTIVE_CALL(Id) -> bool;
    /// Is this person in the call of this conversation?
    pub CALL_PARTICIPANT((Id, Id)) -> bool;
    /// Rings, in a direct conversation or a group.
    pub START_CALL(Id);
    /// `routeMediaElementForSoundCapture`: lets a recording be heard in what is shared; answers what undoes it.
    pub ROUTE_MEDIA_FOR_SOUND_CAPTURE(web_sys::HtmlMediaElement) -> Option<Callback>;
    pub JOIN_VOICE(JoinVoice);
    /// How many are in a voice channel. Followed while drawing.
    pub VOICE_USER_COUNT(VoiceChannel) -> u32;
    /// Below a voice channel in the channel list.
    pub VOICE_PARTICIPANTS(VoiceChannel) -> Node;
    /// Below a closed category: who is in its voice channels.
    pub COLLAPSED_VOICE_PARTICIPANTS((Id, Vec<Id>)) -> Node;
    /// The same below the one channel one is in.
    pub COLLAPSED_VOICE_AVATARS(VoiceChannel) -> Node;
    /// Makes the call small, so that the messages below it show.
    pub SHOW_CHAT_OF_CALL(Id);
    /// Is everything said in this channel encrypted from end to end? Only of the one connected to.
    pub CALL_ENCRYPTED(Id) -> bool;
    /// `VoiceRuntime.noteChannelContentRendered`: messages are on the screen; what a call loads may begin.
    pub CHANNEL_CONTENT_RENDERED(());
    /// Voice and video call in the header of a direct message.
    pub CALL_BUTTONS(Rc<Channel>) -> Node;
    /// What a voice or stage channel needs to know of its call, a hook. Called for every channel of a community.
    pub USE_CHANNEL_CALL(Rc<Channel>) -> ChannelCall;
    /// The same for a direct conversation or a group, with what shows while this computer is not in the call.
    pub USE_DIRECT_CALL(Rc<Channel>) -> DirectCall;
    /// `ChannelCompactCallSurface`
    pub COMPACT_CALL_SURFACE(CompactCallSurface) -> Node;
    /// `VoiceCallView` over the whole page.
    pub VOICE_CALL_VIEW(VoiceCallView) -> Node;
    /// `CompactVoiceCallStreamHeaderInfo`; told when something it opens is open.
    pub CALL_STREAM_INFO((Rc<Channel>, Callback<bool>)) -> Node;
    /// "The call is in its own window"
    pub POPPED_OUT_BAR(Rc<Channel>) -> Node;
    pub VOICE_E2EE_INDICATOR(Rc<Channel>) -> Node;
    pub STAGE_HEADER(Rc<Channel>) -> Node;
    /// `StageView` before joining.
    pub STAGE_PREJOIN(StagePrejoin) -> Node;
    /// The panel of a stage that is open, if any; `true`: its chat in any case.
    pub STAGE_SIDE_PANEL((Rc<Channel>, bool)) -> Node;
    pub OPEN_STAGE_CHAT(Id);
    /// `StageChannels.watchStage`; the answer ends it.
    pub WATCH_STAGE((Id, Id)) -> Option<Callback>;
    /// Joins the call that goes on in this private channel; `None` when there is none, or this person is in it.
    pub JOINABLE_CALL(Id) -> Option<Callback<()>>;
    /// "started the stage" and what else happens on a stage.
    pub STAGE_SYSTEM_MESSAGE(Rc<Message>) -> Node;

    /// `useUserVoiceActivityAggregates`: the calls somebody is in, one for each channel, screen sharing first. Followed
    /// while drawing.
    pub USER_VOICE_ACTIVITIES(Id) -> Vec<VoiceActivity>;
    /// `useVoiceJoinEligibility` with `usePendingVoiceConnection`, a hook.
    pub USE_VOICE_JOIN(VoiceJoinAsked) -> VoiceJoin;

    /// `copyVoiceDiagnostics`
    pub COPY_VOICE_DIAGNOSTICS(());

    // P15 area-sharing
    /// `useStreamPreview`, `useStreamWatchState` and `VoiceStreamWatchCommands` of the screen that is shared, a hook. It is
    /// called also when nothing is shared (`stream_key` is `None`).
    pub USE_STREAM_WATCH(StreamWatchAsked) -> StreamWatch;
    /// `VoiceParticipantMenuItems` in the menus of a person: the last three kinds of `UserMenuItemKind`.
    pub VOICE_PARTICIPANT_MENU_ITEM(UserMenuItem) -> Node;

    // P16 area-relay
    /// What stands on `/login`, with its own card, title bar and background.
    pub START_PAGE(()) -> Node;
    /// Rows above the window that say which community cannot be reached.
    pub RELAY_CONNECTION_BAR(()) -> Node;
    pub RELAY_CONNECTION_ROWS(()) -> usize;
    /// Stands in the middle of a community that shows no channels because Relay is not connected to it.
    pub RELAY_GUILD_NOTICE(Id) -> Option<RelayGuildNotice>;
    /// "Group invitations" under Friends, nothing without any; the props draw the row around it.
    pub RELAY_GROUP_INVITATIONS_ROW(RelayRow) -> Node;
    /// Bars above the composer: a waiting message, the choice about encryption.
    pub RELAY_COMPOSER_NOTICES((Id, Option<Id>)) -> Node;
    /// Beside a message's time, when it was not protected the usual way.
    pub RELAY_PROTECTION_MARK(Rc<Message>) -> Node;
    /// Instead of the text that cannot be decrypted; `true`: inside a line.
    pub RELAY_UNAVAILABLE_BODY((Rc<Message>, bool)) -> Node;
    /// The lock before a community's name, and its size.
    pub RELAY_KIND_MARK((Id, u32)) -> Node;
    /// The same in words; with the space below it in pixels.
    pub RELAY_KIND_NOTICE((Id, u32)) -> Node;
    /// The Sounds part of Voice & video, with the name the menu scrolls to.
    pub RELAY_SOUNDS_SECTION(Str) -> Node;
    /// "Check access", at the end of a channel's permissions.
    pub RELAY_ACCESS_CHECK(Id) -> Node;
    /// A page of a community's settings that only Relay has, by the tab's name (`relay_hosting`, `relay_reports`...).
    pub RELAY_GUILD_SETTINGS_TAB((&'static str, Id)) -> Node;
    /// A dialog that the core drives, by kind: `join`, `invite`, `host_setup`, `handover`, `relay_account`, `sign_in`...
    pub OPEN_RELAY_FLOW((&'static str, serde_json::Map<String, serde_json::Value>));
    /// Compare security codes with one person.
    pub OPEN_RELAY_VERIFY(RelayVerify);
    /// Named whisper groups, with this person's choices first.
    pub OPEN_RELAY_SQUADS(Option<Id>);
    /// "Set up your sound", before the first call; told when it is over, also when it was skipped.
    pub OPEN_RELAY_SOUND_SETUP(Callback<()>);
    /// Once, after the first page is shown.
    pub START_RELAY(());
}

#[derive(Clone)]
pub struct PostMedia {
    pub post: Rc<Channel>,
    pub message: Rc<Message>,
    pub attachments: Vec<wire::Attachment>,
    pub first: Id,
}
#[derive(Clone, PartialEq)]
pub struct MessageResults {
    pub channel: Rc<Channel>,
    pub messages: Vec<Rc<Message>>,
    /// The first messages of the folded groups that are open.
    pub revealed: Vec<Id>,
    pub on_reveal: Callback<(Id, bool)>,
    pub render_message: Callback<Rc<Message>, Node>,
    pub collapsed_class_name: Option<Str>,
    pub message_actions_class_name: Option<Str>,
    pub render_message_actions: Option<Callback<Rc<Message>, Node>>,
}
#[derive(Clone)]
pub struct BarrierShown {
    pub icon: Node,
    pub message: Node,
    pub action: Node,
}
#[derive(Clone, Debug, Default)]
pub struct OutgoingMessage {
    pub content: Str,
    pub has_attachments: bool,
    pub stickers: Vec<wire::MessageSticker>,
    pub favorite_meme_id: Option<Id>,
    pub tts: bool,
    /// Shown until the server has it; not files of the composer.
    pub attachments: Vec<wire::Attachment>,
    /// `sendOptimisticMessage`: from a picker. The text and the files in the field stay there.
    pub beside_the_draft: bool,
}

/// What another part does with a composer inside it.
#[derive(Clone)]
pub struct ChannelTextareaControls {
    pub submit: Callback<()>,
    pub insert_emoji: Callback<Rc<FlatEmoji>>,
    pub upload_files: Callback<()>,
    pub focus: Callback<()>,
}

/// A composer for something that is no channel yet: a post in a forum, a new thread. No replies, no commands and no
/// editing of the last message there.
#[derive(Clone, PartialEq)]
pub struct EmbeddedComposer {
    pub draft_key: ComposerKey,
    /// Answers whether it was taken; the field is emptied then.
    pub on_submit: Callback<OutgoingMessage, bool>,
    pub placeholder: Str,
    pub submit_on_enter: bool,
    /// Only the field and the files.
    pub bare: bool,
    pub controls: Option<Ref<Option<ChannelTextareaControls>>>,
    pub on_value_change: Option<Callback<Str>>,
    pub on_focus: Option<Callback<()>>,
}

#[derive(Clone)]
pub struct EditingMessageInput {
    pub channel: Rc<Channel>,
    pub message: Rc<Message>,
    pub on_cancel: Callback<()>,
    pub on_submit: Callback<Str>,
}
/// The picker beside a text field.
#[derive(Clone)]
pub struct ExpressionPicker {
    pub channel: Id,
    /// No GIFs, media and stickers: `visibleTabs={['emojis']}`.
    pub only_emojis: bool,
    /// The emoji, and whether Shift was held: then the picker stays.
    pub on_emoji_select: Callback<(Rc<FlatEmoji>, bool), bool>,
    pub on_close: Callback<()>,
}
/// `LexicalRichInputHandle`
#[derive(Clone)]
pub struct RichInputHandle {
    pub focus: Callback<()>,
    /// Whether there was room for it.
    pub insert_emoji: Callback<Rc<FlatEmoji>, bool>,
}
#[derive(Clone)]
pub struct CommentInput {
    pub channel: Option<Rc<Channel>>,
    pub disabled: bool,
    pub class_name: Str,
    /// The suggestions stand above this.
    pub autocomplete_anchor: ElementRef,
    pub max_length: i32,
    pub on_exceed_max_length: Callback<()>,
    pub aria_label: Str,
    pub aria_described_by: Option<Str>,
    pub placeholder: Str,
    pub handle: Ref<Option<RichInputHandle>>,
    /// The text as it is sent, without empty quoted lines at its end.
    pub on_change: Callback<Str>,
    pub on_submit: Callback<()>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VoiceChannel {
    pub guild: Id,
    pub channel: Id,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct JoinVoice {
    pub guild: Id,
    pub channel: Id,
    /// Leaves another call without asking.
    pub skip_confirm: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SidebarThreads {
    pub guild: Id,
    pub parent: Id,
    pub collapsed: bool,
}
/// `value` and what the callbacks get is Markdown as it is saved, without empty quote lines at its end.
/// A field with another `key` around it starts again from its `value`.
#[derive(Clone)]
pub struct RichTextField {
    /// `None`: only emojis are suggested.
    pub channel: Option<Rc<Channel>>,
    /// `flags_for` of what the text may hold.
    pub markdown_flags: u32,
    pub disabled: bool,
    /// The suggestions stand above this instead of the field.
    pub anchor: Option<ElementRef>,
    pub value: Str,
    pub placeholder: Str,
    pub max_length: i32,
    pub class_name: Str,
    pub id: Str,
    pub labelled_by: Str,
    pub described_by: Option<Str>,
    pub error_id: Option<Str>,
    pub field: Ref<Option<RichTextFieldHandle>>,
    pub on_change: Callback<Str>,
    /// The text as the field reads it, once it stands there.
    pub on_hydrated: Callback<Str>,
    pub on_exceed_max_length: Callback,
}
#[derive(Clone)]
pub struct RichTextFieldHandle {
    pub focus: Callback,
    /// Whether there was room for it.
    pub insert_emoji: Callback<Rc<FlatEmoji>, bool>,
}
/// `on_select` hears the emoji and whether Shift was held (then the picker stays); `false`: it was not taken.
#[derive(Clone)]
pub struct EmojiPick {
    pub on_select: Callback<(Rc<FlatEmoji>, bool), bool>,
    pub on_close: Callback,
    /// Where it will be used: its community's own emojis come along.
    pub channel: Option<Id>,
    /// Those used as reactions stand first (`usageHistory`).
    pub as_reaction: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Speech {
    pub is_ready: bool,
    pub is_speaking: bool,
}
#[derive(Clone, PartialEq, Debug)]
pub struct SaveFile {
    pub src: Str,
    pub name: Str,
}
#[derive(Clone)]
pub struct GifPick {
    pub title: Str,
    pub on_select: Callback<web_sys::File>,
}
/// My profile as it will be; what is `None` is as it is saved.
#[derive(Clone, PartialEq)]
pub struct ProfilePreview {
    pub user: Rc<User>,
    pub avatar_url: Option<Str>,
    pub banner_url: Option<Str>,
    pub has_cleared_avatar: bool,
    pub has_cleared_banner: bool,
    pub bio: Str,
    pub pronouns: Option<Str>,
    pub accent_color: Option<u32>,
    pub global_name: Option<Str>,
    pub badges: Option<Vec<ProfileBadgeResponse>>,
}


/// A context menu about something; `on_close` closes it.
#[derive(Clone)]
pub struct MenuFor<T> {
    pub about: T,
    pub on_close: view::Callback<()>,
}
/// A file that is to be sent, by its `blob:` address.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalMedia {
    pub src: Str,
    pub width: f64,
    pub height: f64,
    pub filename: Str,
}
#[derive(Clone)]
pub struct UploadManager {
    pub channel: Rc<Channel>,
    pub can_attach_files: bool,
    pub can_send_messages: bool,
}
#[derive(Clone)]
pub struct GroupAvatar {
    pub channel: Rc<Channel>,
    pub size: u32,
}
#[derive(Clone)]
pub struct CustomStatusShown {
    pub user: Id,
    pub class_name: Option<&'static str>,
    pub show_tooltip: bool,
    pub constrained: bool,
    pub animate_on_parent_hover: bool,
}
#[derive(Clone)]
pub struct MessageAttachments {
    pub message: Rc<Message>,
    pub channel: Option<Rc<Channel>>,
    /// `true`: without asking first.
    pub handle_delete: Option<Callback<bool>>,
    pub on_popout_toggle: Option<Callback<bool>>,
    /// Shown somewhere else than in its channel: pins, search, a question before deleting.
    pub is_preview: bool,
    pub suppress_message_actions: bool,
}
#[derive(Clone)]
pub struct MessagePreview {
    pub message: Rc<Message>,
    pub channel: Rc<Channel>,
    pub place: PreviewPlace,
}
#[derive(Clone, Default)]
pub enum PreviewPlace {
    #[default]
    List,
    /// In `ConfirmModal`: no space above, no menu, no double click.
    Question,
    /// In the inbox: without menu and buttons; what the heading for screen readers, "Jump to message from ...", does.
    Inbox(Option<Callback>),
}
#[derive(Clone)]
pub struct MessagesInSettings {
    pub channel: Rc<Channel>,
    pub messages: Rc<[Rc<Message>]>,
    pub username_color: Option<Str>,
}
#[derive(Clone)]
pub struct ChannelItemPreview {
    pub name: Str,
    pub typing_indicator: Node,
    pub class_name: Str,
}
#[derive(Clone)]
pub struct MessageStreamPreview {
    pub channel: Rc<Channel>,
    /// The oldest first.
    pub messages: Rc<[Rc<Message>]>,
    pub oldest_unread_message_id: Option<Id>,
    pub message_row_class_name: Str,
    pub message_actions_class_name: Str,
    pub date_divider_class_name: Str,
    /// Beside each message.
    pub render_message_actions: Callback<Rc<Message>, Node>,
    pub on_heading_activate: Callback<Id>,
}
#[derive(Clone)]
pub struct MessageReactionsShown {
    pub message: Rc<Message>,
    pub is_preview: bool,
    pub on_popout_toggle: Option<Callback<bool>>,
}
#[derive(Clone)]
pub struct MessageUpload {
    pub message: Rc<Message>,
    pub attachment: base::wire::Attachment,
}
#[derive(Clone)]
pub struct MessageMenu {
    pub message: Rc<Message>,
    pub source_channel: Option<Rc<Channel>>,
    /// `true`: without asking first.
    pub on_delete: Option<Callback<bool>>,
    pub on_close: Callback<()>,
    /// The link, emoji or sticker under the mouse.
    pub link_url: Option<Str>,
    /// `inlineMediaItems`: copying and downloading, in a group of their own near the top.
    pub inline_media_items: Option<Node>,
    /// `mediaHandlers`: copying and opening the address, before the submenu; only where there is one.
    pub media_links: Option<Node>,
    /// `inlineStickerOrEmojiItems`: groups of the sticker or emoji.
    pub inline_sticker_items: Option<Node>,
    /// `mediaGroups` with `attachmentExtraContent`: what stands in the submenu "More media actions".
    pub media_submenu: Option<Node>,
    pub hide_reply: bool,
}
/// What the media viewer offers to do with a message (`getMessagePermissions`).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct MessageAbilities {
    pub can_reply: bool,
    pub can_forward: bool,
}
#[derive(Clone)]
pub struct MessageForward {
    pub message: Rc<Message>,
    pub source_channel: Option<Rc<Channel>>,
    /// Only these files and previews of it; both empty: the whole message.
    pub attachment_ids: Vec<Id>,
    pub embed_indices: Vec<usize>,
    /// Told whether the window goes to where it was sent.
    pub on_success: Option<Callback<bool>>,
}
#[derive(Clone)]
pub struct StickerPopout {
    pub sticker: base::wire::MessageSticker,
    pub preview_url: Str,
    pub child: Node,
}
/// A picture, recording or GIF of a message (`useMediaFavorite`).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct MediaFavorite {
    pub channel_id: Option<Id>,
    pub message_id: Option<Id>,
    pub attachment_id: Option<Id>,
    pub embed_index: Option<usize>,
    pub default_name: Str,
    pub default_alt_text: Option<Str>,
    pub content_hash: Option<Str>,
    /// A GIF, known by its address: kept without its bytes.
    pub gif: Option<FavoriteGifMedia>,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct FavoriteGifMedia {
    pub url: Str,
    pub proxy_url: Str,
    pub width: f64,
    pub height: f64,
}
/// Own microphone and speaker as the user area shows them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct OwnAudio {
    pub muted: bool,
    pub deafened: bool,
    pub guild_muted: bool,
    pub guild_deafened: bool,
    pub permission_muted: bool,
    pub mute_reason: Option<MuteReason>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MuteReason {
    Guild,
    PushToTalk,
    Permission,
    SelfMuted,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct VoiceConnection {
    pub connected: bool,
    pub guild: Option<Id>,
    pub channel: Option<Id>,
}

#[derive(Clone)]
pub struct RelayGuildNotice {
    pub title: Str,
    pub body: Str,
    /// Given when a new sign-in opens the community again.
    pub action: Option<Node>,
}
/// Draws a row of the list of direct messages around what it is given, with what a click does.
#[derive(Clone)]
pub struct RelayRow {
    pub item: view::Callback<(view::Callback<()>, Node), Node>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RelayVerify {
    pub user: Id,
    /// Which community, when the person is in several.
    pub guild: Option<Id>,
}
/// Where a link or a mention in a message leads.
#[derive(Clone, PartialEq)]
pub struct OpenChannel {
    pub channel: Id,
    pub message: Option<Id>,
    /// The message and channel the way back leads to.
    pub back: (Option<Id>, Option<Id>),
    /// Opened from a mention: Shift or Ctrl may open a thread beside (`openThreadFromEvent`).
    pub mention: bool,
    pub shift: bool,
}
#[derive(Clone, PartialEq)]
pub struct ChannelGate {
    pub channel: Id,
    pub guild: Option<Id>,
    pub on_confirm: Callback,
}
/// `getInAppLinkAction`
#[derive(Clone, PartialEq)]
pub struct InAppLink {
    pub url: Str,
    pub guild: Option<Id>,
    pub back: (Option<Id>, Option<Id>),
}
#[derive(Clone, PartialEq)]
pub struct ChannelIcon {
    /// `None`: a channel nobody knows, only its kind counts.
    pub channel: Option<Id>,
    /// `ChannelTypes`
    pub kind: u32,
    pub class_name: Str,
    pub data_flx: Str,
    /// `1rem` for the source's `sm`; `None`: as large as its class makes it.
    pub size: Option<Str>,
}
#[derive(Clone)]
pub struct ChannelMenu {
    pub channel: Id,
    pub event: web_sys::MouseEvent,
    /// Told `true` when it opens and `false` when it is gone.
    pub opened: Callback<bool>,
}
/// `ExpressionInfoPopout` around an emoji in a message.
#[derive(Clone)]
pub struct EmojiPopout {
    pub emoji: Option<Str>,
    pub guild: Option<Id>,
    pub name: Str,
    pub label: Str,
    pub preview_url: Option<Str>,
    pub child: Node,
}
#[derive(Clone)]
pub struct EmojiMenu {
    pub emoji: Str,
    pub name: Str,
    pub animated: bool,
    pub guild: Option<Id>,
    pub channel: Option<Id>,
    pub message: Option<Id>,
    pub event: view::MouseEvent,
    /// Stands below the rest; is given what closes the menu.
    pub extra: Option<Callback<Callback, Node>>,
}
#[derive(Clone)]
pub struct StickerMenu {
    pub sticker: Rc<GuildSticker>,
    pub event: view::MouseEvent,
}
/// Somebody of a community, where a list shows them.
#[derive(Clone)]
pub struct MemberShown {
    pub user: Rc<User>,
    pub guild: Id,
    pub channel: Option<Id>,
    pub member: Option<Rc<GuildMember>>,
}
/// `PreloadableUserPopout` without its own context menu and without a backdrop.
#[derive(Clone)]
pub struct MemberPopout {
    pub user: Rc<User>,
    pub guild: Option<Id>,
    pub member: Option<Rc<GuildMember>>,
    pub channel: Id,
    pub child: Node,
}
/// `UserVoiceActivity`
#[derive(Clone, PartialEq)]
pub struct VoiceActivity {
    pub voice_state: Rc<VoiceState>,
    pub connection: Str,
    pub guild: Option<Id>,
    pub channel: Id,
    pub is_streaming: bool,
    pub stream_key: Option<Str>,
    pub participants: Vec<Id>,
    pub participant_users: Vec<Rc<User>>,
}
/// `PreloadableUserPopout` around whatever stands for the person.
#[derive(Clone)]
pub struct UserPopout {
    pub user: Id,
    pub guild: Option<Id>,
    pub channel: Option<Id>,
    pub position: &'static str,
    pub tooltip: Option<Str>,
    pub disable_context_menu: bool,
    pub child: Node,
}
impl UserPopout {
    pub fn new(user: Id, guild: Option<Id>, child: Node) -> Self {
        Self { user, guild, channel: None, position: "right-start", tooltip: None, disable_context_menu: false, child }
    }
}
#[derive(Clone)]
pub enum InviteListPart {
    /// `InviteDateToggle`
    DateToggle { show_created: bool, on_toggle: Callback<bool> },
    /// `InviteListHeader`
    Header { show_channel: bool, show_created: bool },
    /// `InviteListItem`
    Item { invite: Rc<wire::Invite>, show_channel: bool, show_created: bool, on_revoke: Callback<Str> },
}
#[derive(Clone, PartialEq, Debug)]
pub struct InvitableCommunity {
    pub guild: Id,
    pub name: Str,
    /// The channel an invite is made for.
    pub channel: Id,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RelationshipChange {
    SendRequest,
    AcceptRequest,
    /// Takes one's own request back, unasked.
    CancelRequest,
    /// Turns down somebody's request, unasked.
    IgnoreRequest,
    RemoveFriend,
    Block,
    Unblock,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ChangeRelationship {
    pub user: Id,
    pub change: RelationshipChange,
    /// Shift was held: it is not asked (`shouldBypassRelationshipConfirmation`).
    pub bypass_confirm: bool,
}
/// `UserMenuItems`, `RelationshipMenuItems` and `VoiceParticipantMenuItems`, each by its name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UserMenuItemKind {
    UserProfile,
    MentionUser,
    MessageUser,
    StartVoiceCall,
    StartVideoCall,
    RemoveFriend,
    AddNote,
    ChangeFriendNickname,
    InviteToCommunity,
    RelationshipAction,
    BlockUser,
    UnblockUser,
    DebugUser,
    ParticipantVolumeSlider,
    LocalMuteParticipant,
    EntranceSoundListener,
}
#[derive(Clone)]
pub struct UserMenuItem {
    pub kind: UserMenuItemKind,
    pub user: Rc<User>,
    pub guild: Option<Id>,
    pub on_close: view::Callback<()>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PersonActionKind {
    /// Opens the direct conversation; asks first about somebody who is blocked.
    Message,
    ChangeNickname,
    Timeout,
    RemoveTimeout,
    Kick,
    Ban,
}
#[derive(Clone)]
pub struct PersonAction {
    pub kind: PersonActionKind,
    pub user: Rc<User>,
    /// Only `Message` goes without a community.
    pub guild: Option<Id>,
}
#[derive(Clone)]
pub enum ReportAbout {
    User { user: Rc<User>, guild: Option<Id> },
    Guild { guild: Rc<Guild>, invite_code: Option<Str> },
}
#[derive(Clone)]
pub struct ChooseImage {
    /// `guild_icon`, `avatar`, `banner`...: which files are taken (`AssetFormatPolicy`).
    pub policy: &'static str,
    /// `AssetType`: how it is cut.
    pub crop: &'static str,
    pub title: Str,
    pub animated: bool,
    /// The picture as a `data:` address.
    pub on_done: Callback<Str>,
}
#[derive(Clone)]
pub struct RecordDebug {
    pub label: Str,
    pub title: Str,
    pub record: serde_json::Value,
}
/// `ChannelHeader`. What it is told of the search comes from `CHANNEL_SEARCH`.
#[derive(Clone, Default)]
pub struct ChannelHeader {
    pub channel: Option<Rc<Channel>>,
    /// Instead of the channel's name.
    pub left: Node,
    pub voice_call_supplement: Node,
    pub show_members_toggle: bool,
    pub hide_pins: bool,
    pub force_voice_call_style: bool,
    pub member_list_default_hidden: bool,
    /// Told `true` while something of the header is open.
    pub on_chrome_pin: Option<Callback<bool>>,
}
#[derive(Clone, PartialEq)]
pub enum BarrierKind {
    /// Milliseconds that remain.
    AccountTooNew(f64),
    NotMemberLongEnough(f64),
    AccountLimited,
    SendMessageDisabled,
    TimedOut(f64),
    AnnouncementFollow,
    Default,
    SystemDm,
    BlockedUser { user: Id, name: Str },
}
#[derive(Clone)]
pub struct Barrier {
    pub kind: BarrierKind,
    pub channel: Option<Rc<Channel>>,
}
#[derive(Clone)]
pub struct SearchResultMessages {
    pub channel: Rc<Channel>,
    pub messages: Rc<Vec<Rc<Message>>>,
    /// Around a message on its own.
    pub draw: Option<view::Callback<(Rc<Message>, Node), Node>>,
    /// Around a message in a folded group: with its place there, and whether it is the first of its writer.
    pub wrap: Option<view::Callback<(Rc<Message>, usize, bool, Node), Node>>,
    /// The buttons of a message in a folded group.
    pub actions: Option<view::Callback<Rc<Message>, Node>>,
    pub group_class_name: Option<Str>,
    pub actions_class_name: Option<Str>,
}
#[derive(Clone)]
pub struct MessageSearchBar {
    pub channel: Rc<Channel>,
    pub high_contrast: bool,
    /// The bar puts here what gives it the focus.
    pub focus: Ref<Option<Callback>>,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ChannelSearch {
    pub query: Str,
    pub is_active: bool,
}
#[derive(Clone)]
pub struct VoiceJoinAsked {
    pub guild: Option<Id>,
    pub channel: Id,
    /// Once this computer is in the call that `join` asked for.
    pub on_connected: Callback,
}
#[derive(Clone, Default)]
pub struct VoiceJoin {
    pub can_join: bool,
    pub is_pending: bool,
    pub join: Option<Callback>,
}
#[derive(Clone)]
pub struct StreamWatchAsked {
    pub activity: VoiceActivity,
    /// Once the call is there and shows the screen.
    pub on_connected: Callback,
}
#[derive(Clone, Default)]
pub struct StreamWatch {
    pub preview_url: Option<Str>,
    pub is_preview_loading: bool,
    pub is_watching: bool,
    /// The call is being joined, or the start is on its way.
    pub is_pending_join: bool,
    pub is_submitting: bool,
    pub can_watch: bool,
    pub watch: Option<Callback>,
}
/// The call of a voice or stage channel as its page sees it.
#[derive(Clone, PartialEq, Default)]
pub struct ChannelCall {
    /// This computer is in it.
    pub connected: bool,
    /// It has its own window, and this person may read here.
    pub popped_out: bool,
    /// It fills the page; counts the wishes for full screen.
    pub fullscreen: Option<u32>,
    pub joining: bool,
    /// The call hides the chat, as chosen last.
    pub expanded: bool,
    pub commands: Option<ChannelCallCommands>,
}
#[derive(Clone, PartialEq)]
pub struct ChannelCallCommands {
    pub join: Callback,
    pub open_fullscreen: Callback,
    pub close_fullscreen: Callback,
    pub set_expanded: Callback<bool>,
}
/// `useCallHeaderState` and the surfaces of `DMChannelView`.
#[derive(Clone, Default)]
pub struct DirectCall {
    /// There is a call, and its controls are not hidden.
    pub ongoing: bool,
    pub call: ChannelCall,
    /// The bar with `CallParticipantsRow` and `CallControls`, that can be made higher, for who is not in the call.
    pub banner: Node,
    /// `CallParticipantsRow`, of the class it is given in the small call view.
    pub participants: Node,
}
#[derive(Clone)]
pub struct ProfileBadges {
    pub badges: Rc<[base::wire::ProfileBadgeResponse]>,
    pub max_visible: usize,
    pub is_modal: bool,
}
#[derive(Clone)]
pub struct CompactCallSurface {
    pub channel: Rc<Channel>,
    pub expanded: bool,
    pub unread_count: u32,
    /// Otherwise a placeholder without control bar, `fallback` filling it, audio only.
    pub live: bool,
    pub fallback: Node,
    pub reserve_header_chrome: bool,
    pub on_toggle_expanded: Callback,
    pub on_fullscreen: Option<Callback>,
}
#[derive(Clone)]
pub struct VoiceCallView {
    pub channel: Rc<Channel>,
    pub fullscreen_request: u32,
    pub on_close: Callback,
}
#[derive(Clone)]
pub struct StagePrejoin {
    pub channel: Rc<Channel>,
    pub on_join: Callback,
    pub submitting: bool,
}
#[derive(Clone)]
pub struct MessageActionBar {
    pub message: Rc<Message>,
    pub channel: Rc<Channel>,
    pub is_active: bool,
    /// `true`: without asking.
    pub handle_delete: Callback<bool>,
    pub on_popout_toggle: Callback<bool>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct MessagePermissions {
    pub can_send_messages: bool,
    pub can_edit_message: bool,
}
#[derive(Clone)]
pub struct AuthorPopout {
    pub user: Rc<User>,
    pub webhook: Option<Id>,
    pub guild: Option<Id>,
    pub channel: Option<Id>,
    pub message: Option<Rc<Message>>,
    /// Told `true` when it opens and `false` when it closes.
    pub on_toggle: Option<Callback<bool>>,
    pub child: Node,
}
