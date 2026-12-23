// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/ContextMenuIcons.tsx

//! One icon for each thing a menu can do, so that the same action looks the same everywhere.
//!
//! `CreateThreadIcon` and `CrosspostIcon` are signs of channels and stay with `ChannelIcon`.

use css::DirectionalIcons as directional;
use icons::{Icon, IconRef, Weight};
use ui_base::theme::rem_from_px;
use view::prelude::*;
use Weight::{Bold, Fill, Regular};

/// What an icon takes from who uses it.
const FIXED: u8 = 0;
const WEIGHT: u8 = 1;
const CLASS: u8 = 2;
/// It points somewhere, so it is turned around where text runs from the right.
const MIRRORED: u8 = 4;

macro_rules! menu_icons {
    ($($name:ident = $icon:ident, $weight:expr, $takes:expr, $flx:literal;)*) => {$(
        #[component]
        pub fn $name(#[default(16)] size: u32, weight: Option<Weight>, class_name: Option<Str>) -> Node {
            let weight = weight.filter(|_| ($takes) & WEIGHT != 0).or($weight);
            let class_name = class_name.filter(|_| ($takes) & CLASS != 0);
            let class_name = if ($takes) & MIRRORED != 0 { Some(cx![directional::mirrored, class_name]) } else { class_name };
            draw(icons::$icon::ICON, size, weight, class_name, concat!("ui.action-menu.context-menu-icons.", $flx))
        }
    )*};
}

fn draw(icon: IconRef, size: u32, weight: Option<Weight>, class_name: Option<Str>, flx: &'static str) -> Node {
    jsx! { <Icon icon={icon} size={rem_from_px(size)} weight={weight} className={class_name} data-flx={flx} /> }
}

menu_icons! {
    ReplyIcon = ArrowBendUpLeftIcon, Some(Fill), MIRRORED, "reply-icon.arrow-bend-up-left-icon";
    ForwardIcon = ArrowBendUpRightIcon, Some(Fill), MIRRORED, "forward-icon.arrow-bend-up-right-icon";
    EditIcon = PencilIcon, Some(Fill), WEIGHT, "edit-icon.pencil-icon";
    DeleteIcon = TrashIcon, Some(Fill), FIXED, "delete-icon.trash-icon";
    PinIcon = PushPinIcon, Some(Fill), FIXED, "pin-icon.push-pin-icon";
    AddReactionIcon = SmileyIcon, Some(Fill), FIXED, "add-reaction-icon.smiley-icon";
    RemoveAllReactionsIcon = XIcon, Some(Bold), FIXED, "remove-all-reactions-icon.x-icon";
    CopyTextIcon = ClipboardTextIcon, Some(Fill), FIXED, "copy-text-icon.clipboard-text-icon";
    CopyLinkIcon = LinkIcon, Some(Bold), FIXED, "copy-link-icon.link-icon";
    CopyIdIcon = SnowflakeIcon, Some(Regular), FIXED, "copy-id-icon.snowflake-icon";
    CopyIcon = CopySimpleIcon, Some(Fill), FIXED, "copy-icon.copy-simple-icon";
    OpenLinkIcon = ArrowSquareOutIcon, Some(Regular), FIXED, "open-link-icon.arrow-square-out-icon";
    RetryIcon = ArrowsClockwiseIcon, Some(Fill), FIXED, "retry-icon.arrows-clockwise-icon";
    SuppressEmbedsIcon = LinkBreakIcon, Some(Bold), FIXED, "suppress-embeds-icon.link-break-icon";
    MarkAsReadIcon = EyeIcon, Some(Fill), FIXED, "mark-as-read-icon.eye-icon";
    MarkAsUnreadIcon = EnvelopeOpenIcon, Some(Fill), FIXED, "mark-as-unread-icon.envelope-open-icon";
    MuteIcon = BellSlashIcon, Some(Fill), FIXED, "mute-icon.bell-slash-icon";
    NotificationSettingsIcon = BellIcon, Some(Fill), FIXED, "notification-settings-icon.bell-icon";
    InviteIcon = UserPlusIcon, Some(Fill), FIXED, "invite-icon.user-plus-icon";
    CreateChannelIcon = PlusCircleIcon, Some(Fill), FIXED, "create-channel-icon.plus-circle-icon";
    CreateCategoryIcon = FolderPlusIcon, Some(Fill), FIXED, "create-category-icon.folder-plus-icon";
    SettingsIcon = GearIcon, Some(Fill), FIXED, "settings-icon.gear-icon";
    PrivacySettingsIcon = ShieldIcon, Some(Fill), FIXED, "privacy-settings-icon.shield-icon";
    LeaveIcon = SignOutIcon, Some(Fill), FIXED, "leave-icon.sign-out-icon";
    EditProfileIcon = UserCircleIcon, Some(Fill), FIXED, "edit-profile-icon.user-circle-icon";
    VoiceCallIcon = PhoneIcon, Some(Fill), FIXED, "voice-call-icon.phone-icon";
    VideoCallIcon = VideoCameraIcon, Some(Fill), FIXED, "video-call-icon.video-camera-icon";
    SendFriendRequestIcon = UserPlusIcon, Some(Fill), WEIGHT, "send-friend-request-icon.user-plus-icon";
    AcceptFriendRequestIcon = CheckCircleIcon, Some(Fill), FIXED, "accept-friend-request-icon.check-circle-icon";
    RemoveFriendIcon = UserMinusIcon, Some(Fill), WEIGHT, "remove-friend-icon.user-minus-icon";
    IgnoreFriendRequestIcon = XIcon, Some(Bold), WEIGHT, "ignore-friend-request-icon.x-icon";
    CancelFriendRequestIcon = ClockCounterClockwiseIcon, Some(Fill), WEIGHT, "cancel-friend-request-icon.clock-counter-clockwise-icon";
    BlockUserIcon = ProhibitIcon, Some(Fill), WEIGHT, "block-user-icon.prohibit-icon";
    AddNoteIcon = NotePencilIcon, Some(Fill), FIXED, "add-note-icon.note-pencil-icon";
    DebugIcon = BugBeetleIcon, Some(Fill), FIXED, "debug-icon.bug-beetle-icon";
    EndPollIcon = ChartBarHorizontalIcon, Some(Fill), FIXED, "end-poll-icon.chart-bar-horizontal-icon";
    EditMessageIcon = PencilSimpleIcon, Some(Fill), FIXED, "edit-message-icon.pencil-simple-icon";
    CopyMessageTextIcon = CopyIcon, Some(Fill), FIXED, "copy-message-text-icon.phosphor-copy-icon";
    DebugMessageIcon = BugIcon, Some(Fill), FIXED, "debug-message-icon.bug-icon";
    SpeakMessageIcon = SpeakerHighIcon, Some(Fill), FIXED, "speak-message-icon.speaker-high-icon";
    StopSpeakingIcon = StopCircleIcon, Some(Fill), FIXED, "stop-speaking-icon.stop-circle-icon";
    MoreIcon = DotsThreeIcon, Some(Bold), FIXED, "more-icon.dots-three-icon";
    ViewReactionsIcon = SmileyIcon, Some(Fill), FIXED, "view-reactions-icon.smiley-icon";
    ReportMessageIcon = FlagIcon, Some(Fill), FIXED, "report-message-icon.flag-icon";
    EditSimpleIcon = PencilSimpleIcon, Some(Fill), FIXED, "edit-simple-icon.pencil-simple-icon";
    ExpandIcon = CaretDownIcon, Some(Bold), FIXED, "expand-icon.caret-down-icon";
    CollapseIcon = CaretUpIcon, Some(Bold), FIXED, "collapse-icon.caret-up-icon";
    TransferOwnershipIcon = CrownIcon, Some(Fill), FIXED, "transfer-ownership-icon.crown-icon";
    RemoveFromGroupIcon = UserMinusIcon, Some(Fill), FIXED, "remove-from-group-icon.user-minus-icon";
    CloseDMIcon = XIcon, Some(Bold), FIXED, "close-dm-icon.x-icon";
    ChangeNicknameIcon = PencilSimpleIcon, Some(Fill), FIXED, "change-nickname-icon.pencil-simple-icon";
    CreateIcon = PlusIcon, Some(Bold), FIXED, "create-icon.plus-icon";
    HideIcon = EyeSlashIcon, Some(Fill), FIXED, "hide-icon.eye-slash-icon";
    ViewDetailsIcon = EyeIcon, Some(Bold), FIXED, "view-details-icon.eye-icon";
    RevokeBanIcon = ProhibitIcon, Some(Bold), FIXED, "revoke-ban-icon.prohibit-icon";
    RemoveFromFavoritesIcon = StarIcon, Some(Fill), FIXED, "remove-from-favorites-icon.star-icon";
    OpenInCommunityIcon = ArrowSquareOutIcon, Some(Fill), FIXED, "open-in-community-icon.arrow-square-out-icon";
    PopOutIcon = ArrowSquareOutIcon, Some(Fill), FIXED, "pop-out-icon.arrow-square-out-icon";
    CheckIcon = CheckIcon, Some(Bold), WEIGHT | CLASS, "check-icon.phosphor-check-icon";
    PreviousIcon = ArrowLeftIcon, Some(Fill), CLASS | MIRRORED, "previous-icon.arrow-left-icon";
    NextIcon = ArrowRightIcon, Some(Fill), CLASS | MIRRORED, "next-icon.arrow-right-icon";
    ExpandChevronIcon = CaretDownIcon, Some(Bold), WEIGHT | CLASS, "expand-chevron-icon.caret-down-icon";
    CollapseChevronIcon = CaretUpIcon, Some(Bold), WEIGHT | CLASS, "collapse-chevron-icon.caret-up-icon";
    ChevronRightIcon = CaretRightIcon, Some(Bold), WEIGHT | CLASS | MIRRORED, "chevron-right-icon.caret-right-icon";
    LoadingIcon = CircleNotchIcon, None, CLASS, "loading-icon.circle-notch-icon";
    FilterIcon = FunnelIcon, Some(Bold), WEIGHT | CLASS, "filter-icon.funnel-icon";
    SearchIcon = MagnifyingGlassIcon, Some(Bold), WEIGHT | CLASS, "search-icon.magnifying-glass-icon";
    TranslateIcon = TranslateIcon, Some(Bold), WEIGHT | CLASS, "translate-icon.phosphor-translate-icon";
    SortIcon = SortAscendingIcon, Some(Bold), WEIGHT | CLASS, "sort-icon.sort-ascending-icon";
    UserFilterIcon = UserIcon, Some(Bold), WEIGHT | CLASS, "user-filter-icon.user-icon";
    CloseIcon = XIcon, Some(Bold), WEIGHT | CLASS, "close-icon.x-icon";
    CameraOnIcon = CameraIcon, Some(Fill), CLASS, "camera-on-icon.camera-icon";
    CameraOffIcon = CameraSlashIcon, Some(Fill), CLASS, "camera-off-icon.camera-slash-icon";
    MicrophoneOnIcon = MicrophoneIcon, Some(Fill), CLASS, "microphone-on-icon.microphone-icon";
    MicrophoneOffIcon = MicrophoneSlashIcon, Some(Fill), CLASS, "microphone-off-icon.microphone-slash-icon";
    DisconnectCallIcon = PhoneXIcon, Some(Fill), CLASS, "disconnect-call-icon.phone-x-icon";
    DeafenIcon = SpeakerSlashIcon, Some(Fill), CLASS, "deafen-icon.speaker-slash-icon";
    UndeafenIcon = SpeakerHighIcon, Some(Fill), CLASS, "undeafen-icon.speaker-high-icon";
    NewGroupIcon = ChatCircleIcon, Some(Fill), CLASS, "new-group-icon.chat-circle-icon";
    OwnerCrownIcon = CrownIcon, Some(Fill), CLASS, "owner-crown-icon.crown-icon";
    MoreOptionsVerticalIcon = DotsThreeVerticalIcon, Some(Bold), WEIGHT | CLASS, "more-options-vertical-icon.dots-three-vertical-icon";
    InvitesIcon = TicketIcon, Some(Fill), CLASS, "invites-icon.ticket-icon";
    MembersIcon = UsersIcon, Some(Fill), CLASS, "members-icon.users-icon";
    GridViewIcon = GridFourIcon, Some(Fill), CLASS, "grid-view-icon.grid-four-icon";
    VideoSettingsIcon = VideoIcon, Some(Fill), CLASS, "video-settings-icon.video-icon";
    InputDeviceIcon = MicrophoneIcon, Some(Fill), CLASS, "input-device-icon.microphone-icon";
    OutputDeviceIcon = SpeakerHighIcon, Some(Fill), CLASS, "output-device-icon.speaker-high-icon";
    MentionUserIcon = AtIcon, Some(Bold), FIXED, "mention-user-icon.at-icon";
    ViewProfileIcon = UserIcon, Some(Fill), FIXED, "view-profile-icon.user-icon";
    GroupInvitesIcon = TicketIcon, Some(Fill), FIXED, "group-invites-icon.ticket-icon";
    EditGroupIcon = NotePencilIcon, Some(Fill), FIXED, "edit-group-icon.note-pencil-icon";
    InviteToCommunityIcon = UsersIcon, Some(Fill), FIXED, "invite-to-community-icon.users-icon";
    MessageUserIcon = ChatCircleIcon, Some(Fill), FIXED, "message-user-icon.chat-circle-icon";
    RingIcon = PhoneIcon, Some(Fill), FIXED, "ring-icon.phone-icon";
    StopRingingIcon = PhoneXIcon, Some(Fill), FIXED, "stop-ringing-icon.phone-x-icon";
    KickMemberIcon = BootIcon, Some(Fill), FIXED, "kick-member-icon.boot-icon";
    BanMemberIcon = GavelIcon, Some(Fill), FIXED, "ban-member-icon.gavel-icon";
    TimeoutIcon = ClockIcon, Some(Fill), FIXED, "timeout-icon.clock-icon";
    TurnOffCameraIcon = VideoCameraSlashIcon, Some(Fill), FIXED, "turn-off-camera-icon.video-camera-slash-icon";
    TurnOffStreamIcon = MonitorPlayIcon, Some(Bold), FIXED, "turn-off-stream-icon.monitor-play-icon";
    ChangeStreamIcon = MonitorArrowUpIcon, Some(Bold), FIXED, "change-stream-icon.monitor-arrow-up-icon";
    DisconnectIcon = PhoneXIcon, Some(Fill), FIXED, "disconnect-icon.phone-x-icon";
    SelfMuteIcon = MicrophoneSlashIcon, Some(Fill), FIXED, "self-mute-icon.microphone-slash-icon";
    SelfDeafenIcon = SpeakerSlashIcon, Some(Fill), FIXED, "self-deafen-icon.speaker-slash-icon";
    FocusIcon = EyeIcon, Some(Fill), FIXED, "focus-icon.eye-icon";
    UnfocusIcon = EyeSlashIcon, Some(Fill), FIXED, "unfocus-icon.eye-slash-icon";
    SendInviteToCommunityIcon = PaperPlaneRightIcon, Some(Fill), FIXED, "send-invite-to-community-icon.paper-plane-right-icon";
    LocalMuteIcon = SpeakerSlashIcon, Some(Fill), CLASS, "local-mute-icon.speaker-slash-icon";
    LocalDisableVideoIcon = VideoCameraSlashIcon, Some(Fill), CLASS, "local-disable-video-icon.video-camera-slash-icon";
    GuildMuteIcon = MicrophoneSlashIcon, Some(Fill), CLASS, "guild-mute-icon.microphone-slash-icon";
    GuildDeafenIcon = SpeakerSlashIcon, Some(Fill), CLASS, "guild-deafen-icon.speaker-slash-icon";
    BulkTurnOffCameraIcon = VideoIcon, Some(Fill), CLASS, "bulk-turn-off-camera-icon.video-icon";
    DebugChannelIcon = BugBeetleIcon, Some(Fill), CLASS, "debug-channel-icon.bug-beetle-icon";
    CopyMediaIcon = CopySimpleIcon, Some(Fill), CLASS, "copy-media-icon.copy-simple-icon";
    DownloadMediaIcon = DownloadSimpleIcon, Some(Fill), CLASS, "download-media-icon.download-simple-icon";
    OpenMediaLinkIcon = ArrowSquareOutIcon, Some(Regular), CLASS, "open-media-link-icon.arrow-square-out-icon";
}

#[component]
pub fn BookmarkIcon(#[default(16)] size: u32, filled: bool) -> Node {
    let weight = if filled { Fill } else { Regular };
    let flx = "ui.action-menu.context-menu-icons.bookmark-icon.bookmark-simple-icon";
    draw(icons::BookmarkSimpleIcon::ICON, size, Some(weight), None, flx)
}

#[component]
pub fn FavoriteIcon(#[default(16)] size: u32, filled: bool) -> Node {
    let weight = if filled { Fill } else { Regular };
    draw(icons::StarIcon::ICON, size, Some(weight), None, "ui.action-menu.context-menu-icons.favorite-icon.star-icon")
}

#[component]
pub fn CollapseCategoryIcon(#[default(16)] size: u32, collapsed: bool) -> Node {
    let is_rtl = dom::document().document_element().and_then(|root| root.get_attribute("dir")).as_deref() == Some("rtl");
    let turned = collapsed.then_some(if is_rtl { "rotate(90deg)" } else { "rotate(-90deg)" });
    jsx! {
        <icons::CaretDownIcon size={rem_from_px(size)} weight="bold" style={style! { "transform" => turned }}
            data-flx="ui.action-menu.context-menu-icons.collapse-category-icon.caret-down-icon" />
    }
}
