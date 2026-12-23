// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::dialogs::page;
use crate::{log, Scene};
use base::Str;
use icons::CrownIcon;
use ui::checkbox::Checkbox;
use ui::commands::modal_commands;
use ui::components::form::Switch;
use ui::dialogs::alerts::*;
use ui::dialogs::shared::*;
use ui::dialogs::{ConfirmModal, ModalSize};
use ui::utils::work;
use ui::ButtonVariant;
use view::prelude::*;

pub const SCENES: &[Scene] = &[
    ("questions/confirm", confirm),
    ("questions/alerts", alerts),
    ("questions/slate", slate),
    ("questions/copy-link", copy_link),
    ("questions/tab-layout", tab_layout),
];

fn push(window: fn() -> Node) -> Box<dyn Fn()> {
    Box::new(move || modal_commands::push(window))
}
fn primary(on: bool) -> ui::utils::Work {
    log(format!("primary {on}"));
    work(async {})
}
fn secondary(on: bool) {
    log(format!("secondary {on}"));
}

fn confirm() -> Node {
    page(vec![
        ("says", push(|| jsx! { <ConfirmModal title="Only so you know" description="Nothing to choose." /> })),
        ("asks", push(|| jsx! { <ConfirmModal title="Delete it?" description={jsx! { <b>"For good."</b> }} primaryText="Delete" primaryVariant={ButtonVariant::Danger} onPrimary={primary} /> })),
        ("slow", push(|| {
            let slow = |on: bool| {
                log(format!("primary {on}"));
                work(async { view::sleep(700).await; log("done") })
            };
            jsx! { <ConfirmModal title="Slow" description="x" primaryText="Do it" onPrimary={slow} onSecondary={secondary} secondaryText="No" /> }
        })),
        ("stays", push(|| jsx! { <ConfirmModal title="Stays" description="x" primaryText="Do it" size={ModalSize::Medium} disableAutoDismiss hideSecondary onPrimary={|_: bool| { log("primary"); work(async {}) }} showShiftBypassConfirmationTip /> })),
        ("tick", push(|| jsx! {
            <ConfirmModal title="Tick" description="x" primaryText="Do it" onPrimary={primary} onSecondary={secondary}
                checkboxContent={|(checked, on_change): (bool, Callback<bool>)| jsx! { <Checkbox checked={checked} onChange={on_change}>"Messages too"</Checkbox> }} />
        })),
        ("toggle", push(|| jsx! {
            <ConfirmModal title="Switch" description="x" primaryText="Do it" onPrimary={primary}
                toggleSwitchContent={|(value, on_change): (bool, Callback<bool>)| jsx! { <Switch label="Messages too" value={value} onChange={on_change} /> }} />
        })),
        ("second", push(|| jsx! { <ConfirmModal title="Only the second" description="x" onSecondary={secondary} /> })),
        ("opens", push(|| {
            let next = |_: bool| {
                modal_commands::push(|| jsx! { <ConfirmModal title="Next" description="y" /> });
                work(async {})
            };
            jsx! { <ConfirmModal title="Opens" description="x" primaryText="Next" onPrimary={next} /> }
        })),
    ])
}

fn all(codes: &'static [&'static str], show: fn(Option<&str>)) -> Box<dyn Fn()> {
    Box::new(move || codes.iter().for_each(|code| show(Some(code))))
}
fn so_long(duration: Option<Str>) -> Str {
    format!("So long: {}", duration.as_deref().unwrap_or("undefined")).into()
}
fn alerts() -> Node {
    const DELETE: &[&str] = &["MISSING_PERMISSIONS", "UNKNOWN_CHANNEL", "RATE_LIMITED", "X"];
    const DM: &[&str] = &["NEW_CONVERSATIONS_LIMITED", "CANNOT_SEND_MESSAGES_TO_USER", "COMMUNITY_MEMBER_DMS_DISABLED", "UNKNOWN_USER", "RATE_LIMITED", "MAX_GROUP_DM_RECIPIENTS", "MAX_GROUP_DMS", "X"];
    page(vec![
        ("generic", Box::new(|| show_generic_error_modal(None, "Failed to save"))),
        ("titled", Box::new(|| show_generic_error_modal(Some("Titled".into()), jsx! { <i>"Slanted"</i> }))),
        ("deferred", Box::new(|| show_generic_error_modal_later(Some("Later".into()), "x"))),
        ("paused", push(|| jsx! { <FeatureTemporarilyDisabledModal /> })),
        ("limited", push(|| jsx! { <RateLimitedConfirmModal title="Too fast" /> })),
        ("seconds", push(|| jsx! { <RateLimitedConfirmModal title="Too fast" retryAfter={0.2} /> })),
        ("minutes", push(|| jsx! { <RateLimitedConfirmModal title="Too fast" retryAfter={120.0} onRetry={|| log("retry")} /> })),
        ("both", push(|| jsx! { <RateLimitedConfirmModal title="Too fast" retryAfter={180.5} describe={so_long} /> })),
        ("unknown", push(|| jsx! { <RateLimitedConfirmModal title="Too fast" onRetry={|| log("retry")} describe={so_long} /> })),
        ("channel", all(DELETE, |code| show_channel_delete_failed_modal(code, DeleteSubject::Channel))),
        ("category", all(DELETE, |code| show_channel_delete_failed_modal(code, DeleteSubject::Category))),
        ("emoji", all(&["MISSING_PERMISSIONS", "MISSING_ACCESS", "MAX_EMOJIS", "UNKNOWN_STICKER", "X"], |code| show_expression_clone_failed_modal(code, ExpressionKind::Emoji, "Garden"))),
        ("sticker", all(&["MAX_STICKERS", "UNKNOWN_EMOJI", "X"], |code| show_expression_clone_failed_modal(code, ExpressionKind::Sticker, "Garden"))),
        ("voice", all(&["MISSING_PERMISSIONS", "USER_NOT_IN_VOICE", "UNKNOWN_MEMBER", "X"], |code| show_voice_member_moderation_failed_modal(code, "Fallback"))),
        ("dm", all(DM, |code| show_dm_action_error_modal(code, None))),
        ("dm-said", Box::new(|| {
            show_dm_action_error_modal(Some("COMMUNITY_MEMBER_DMS_DISABLED"), Some("Said by the server".into()));
            show_dm_action_error_modal(Some("UNKNOWN_USER"), Some("Not shown".into()));
        })),
    ])
}

fn slate() -> Node {
    let actions = vec![
        StatusAction::new("Again", || log("again")),
        StatusAction { variant: ButtonVariant::Danger, fit_content: false, ..StatusAction::new("Wide", || log("wide")) },
        StatusAction { submitting: true, ..StatusAction::new("Busy", || log("busy")) },
    ];
    jsx! { <>
        <StatusSlate icon={CrownIcon::ICON} title="Nothing here" description="There is nothing to see." />
        <StatusSlate icon={CrownIcon::ICON} title="It failed" description={jsx! { <i>"Try"</i> }} iconClassName="mine" iconStyle={style! { "color" => "gold" }} actions={actions} />
        <div style={style! { "height" => px(200) }}><StatusSlate icon={CrownIcon::ICON} title="High" description="x" fullHeight /></div>
    </> }
}

type Copied = std::pin::Pin<Box<dyn std::future::Future<Output = bool>>>;
fn copies(says: &'static str, works: bool) -> impl Fn() -> Copied {
    move || {
        log(says);
        Box::pin(async move { works })
    }
}
fn copy_link() -> Node {
    let link = use_state(|| Str::from("https://relay.example/abc"));
    let value = link.get();
    jsx! { <>
        <button type="button" id="empty" onClick={move || link.set(Str::EMPTY)}>"empty"</button>
        <CopyLinkSection label="Link" value={&value} onCopy={copies("copy", true)} onClick={|| log("input")}><p>"Below"</p></CopyLinkSection>
        <CopyLinkSection label={jsx! { <b>"Fails"</b> }} value={&value} placeholder="None yet" onCopy={copies("fail", false)} />
        <CopyLinkSection label="Off" value={&value} copyDisabled onCopy={copies("", true)} />
        <CopyLinkSection label="Own" value={&value} rightElement={jsx! { <i>"own"</i> }} onCopy={copies("", true)} aria-label="Own link" />
        <CopyLinkSection label="Bare" value={&value} />
    </> }
}

fn tab_layout() -> Node {
    jsx! {
        <SettingsTabContainer className="a">
            <SettingsTabContent className="b">
                <SettingsTabSection id="one" title="One" description="About one" actions={jsx! { <button type="button">"Do"</button> }} className="c">"Content"</SettingsTabSection>
                <SettingsTabSection title="Two">"Content"</SettingsTabSection>
                <SettingsTabSection description="Three">"Content"</SettingsTabSection>
                <SettingsTabSection actions={jsx! { <b>"x"</b> }}>"Content"</SettingsTabSection>
                <SettingsTabSection>"Content"</SettingsTabSection>
            </SettingsTabContent>
        </SettingsTabContainer>
    }
}
