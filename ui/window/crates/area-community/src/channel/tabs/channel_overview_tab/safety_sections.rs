// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/channel_tabs/channel_overview_tab/
// AgeRestrictionSection.tsx and ContentWarningSection.tsx
//
// Relay shows them for forums alone, so what they say about categories is left out.

use super::shared::FormInputs;
use base::constants::guild_constants::{content_warning_level, CONTENT_WARNING_TEXT_MAX_LENGTH};
use base::tr;
use css::SafetySettings as styles;
use state::messaging::content_warning_utils::{
    get_default_content_warning_text, get_effective_channel_content_warning, resolve_effective_channel_mature_content, EffectiveSource,
};
use state::{channels, guilds, Channel};
use std::rc::Rc;
use ui::components::form::{FormHandle, Rules, Switch, Textarea};
use ui::field;
use ui::radio_group::{RadioGroup, RadioOption};
use view::prelude::*;

fn category_name(channel: &Channel) -> Str {
    channel.parent_id.and_then(|parent| channels().get_channel(parent)?.name.clone()).unwrap_or_default()
}

#[component]
pub fn AgeRestrictionSection(form: FormHandle<FormInputs>, channel: Rc<Channel>) -> Node {
    let guild = channel.guild_id.and_then(|id| guilds().get_guild(id));
    let without_own = Channel { nsfw_override: None, ..(*channel).clone() };
    let inherited = resolve_effective_channel_mature_content(&without_own, guild.as_deref());
    let from_category = inherited.source == EffectiveSource::Parent;
    let community_is_18 = guild.is_some_and(|guild| guild.nsfw);
    let control = form.control(field!(nsfw_override), Rules::new());
    let name = category_name(&channel);
    let inherit = if from_category { tr!("Same as the {name} category", name = &name) } else { tr!("Same as the community") };
    let inherit_description = match (from_category, inherited.value) {
        (true, true) => tr!("18+ right now. Changes when the category changes."),
        (true, false) if community_is_18 => {
            tr!("Not 18+ right now. Changes when the category changes. Members under 18 can't open any channel in an 18+ community.")
        }
        (true, false) => tr!("Not 18+ right now. Changes when the category changes."),
        (false, true) => tr!("18+ right now. Changes when the community setting changes."),
        (false, false) => tr!("Not 18+ right now. Changes when the community setting changes."),
    };
    let off_description = match community_is_18 {
        true => tr!("Adults open it without the 18+ notice. Members under 18 can't open any channel in an 18+ community."),
        false => tr!("Members of any age can open it."),
    };
    let value = control.value.map_or("inherit", |is_18| if is_18 { "on" } else { "off" });
    let label = tr!("Who can open this channel");
    jsx! {
        <section className={styles::section} data-flx="channel.channel-tabs.channel-overview-tab.age-restriction-section">
            <div className={styles::header} data-flx="channel.channel-tabs.channel-overview-tab.age-restriction-section.header">
                <h3 className={styles::heading} data-flx="channel.channel-tabs.channel-overview-tab.age-restriction-section.heading">
                    {tr!("Age restriction")}
                </h3>
                <div className={styles::label} data-flx="channel.channel-tabs.channel-overview-tab.age-restriction-section.label">{&label}</div>
            </div>
            <RadioGroup value={value} aria-label={&label}
                onChange={move |choice: Str| control.on_change.call((choice != "inherit").then_some(choice == "on"))}
                options={vec![
                    RadioOption::new("inherit", inherit).desc(inherit_description),
                    RadioOption::new("on", tr!("18+"))
                        .desc(tr!("Members see an 18+ notice before they open it. Members under 18 can't open it.")),
                    RadioOption::new("off", tr!("Not 18+")).desc(off_description),
                ]}
                data-flx="channel.channel-tabs.channel-overview-tab.age-restriction-section.radio-group.change" />
        </section>
    }
}

#[component]
pub fn ContentWarningSection(form: FormHandle<FormInputs>, channel: Rc<Channel>) -> Node {
    let guild = channel.guild_id.and_then(|id| guilds().get_guild(id));
    let without_own =
        Channel { content_warning_level: content_warning_level::INHERIT, content_warning_text: None, ..(*channel).clone() };
    let inherited = get_effective_channel_content_warning(&without_own, guild.as_deref());
    let level = form.control(field!(content_warning_level), Rules::new());
    let text = form.control(field!(content_warning_text), Rules::new());
    let has_inherited = inherited.level == content_warning_level::CONTENT_WARNING;
    let own_text = Str::from(text.value.clone());
    let has_own = level.value == content_warning_level::CONTENT_WARNING;
    let default_text = get_default_content_warning_text();
    let name = category_name(&channel);
    let (source, remove) = match inherited.source {
        EffectiveSource::Parent => (
            tr!("Members see the {name} category's warning.", name = &name),
            tr!("To remove it, turn it off in the {name} category.", name = &name),
        ),
        _ => (tr!("Members see the community's warning."), tr!("To remove it, turn it off in the community settings.")),
    };
    let own_label = if has_inherited { tr!("Use different text in this channel") } else { tr!("Show a content warning") };
    jsx! {
        <section className={styles::section} data-flx="channel.channel-tabs.channel-overview-tab.content-warning-section">
            <div className={styles::header} data-flx="channel.channel-tabs.channel-overview-tab.content-warning-section.header">
                <h3 className={styles::heading} data-flx="channel.channel-tabs.channel-overview-tab.content-warning-section.heading">
                    {tr!("Content warning")}
                </h3>
                <p className={styles::hint} data-flx="channel.channel-tabs.channel-overview-tab.content-warning-section.hint">
                    {tr!("A notice members see once before they open a channel. Anyone can continue, including members under 18.")}
                </p>
            </div>
            {(has_inherited && !has_own).then(|| jsx! {
                <div className={styles::inherited} data-flx="channel.channel-tabs.channel-overview-tab.content-warning-section.inherited">
                    <div className={styles::label} data-flx="channel.channel-tabs.channel-overview-tab.content-warning-section.inherited-source">
                        {source}
                    </div>
                    <p className={styles::quote} data-flx="channel.channel-tabs.channel-overview-tab.content-warning-section.inherited-text">
                        {inherited.text.clone().unwrap_or_else(|| default_text.clone())}
                    </p>
                    <p className={styles::hint} data-flx="channel.channel-tabs.channel-overview-tab.content-warning-section.inherited-remove">
                        {remove}
                    </p>
                </div>
            })}
            <Switch label={own_label} value={has_own}
                onChange={move |on: bool| {
                    level.on_change.call(if on { content_warning_level::CONTENT_WARNING } else { content_warning_level::INHERIT });
                }}
                data-flx="channel.channel-tabs.channel-overview-tab.content-warning-section.switch.change" />
            {has_own.then(|| jsx! {
                <Textarea label={tr!("Warning text")} placeholder={default_text.clone()} value={own_text}
                    onChange={move |e: AnyEvent| text.on_change.call(e.value())} maxLength={CONTENT_WARNING_TEXT_MAX_LENGTH}
                    minRows={2.0} maxRows={4.0} showCharacterCount
                    data-flx="channel.channel-tabs.channel-overview-tab.content-warning-section.textarea.change" />
            })}
        </section>
    }
}
