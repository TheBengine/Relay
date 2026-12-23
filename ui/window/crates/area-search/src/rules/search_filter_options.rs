// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/utils/SearchUtils.ts (the filters) and
// fluxer_app/src/features/channel/components/message_search_bar/MessageSearchBarUtils.ts (which are offered)

use base::{tr, Str};
use state::user::locale_utils::get_formatting_locale;

const EXAMPLE_DOMAIN: &str = "example.com";

#[derive(Clone, Debug, PartialEq)]
pub struct SearchValueOption {
    pub value: &'static str,
    pub description: Option<Str>,
    pub is_default: bool,
}

/// `syntax` is also what is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchFilterOption {
    pub key: &'static str,
    pub syntax: &'static str,
    pub description: Str,
    pub values: Vec<SearchValueOption>,
    /// Something must be written behind it.
    pub requires_value: bool,
    /// Outside a community not while personal information is hidden.
    pub is_channel: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub struct SearchFilterEligibility {
    pub is_in_guild_channel: bool,
    pub hide_personal_information: bool,
}
impl SearchFilterEligibility {
    pub fn allows(self, option: &SearchFilterOption) -> bool {
        !option.is_channel || self.is_in_guild_channel || !self.hide_personal_information
    }
}

fn written(key: &'static str, syntax: &'static str, description: Str) -> SearchFilterOption {
    let is_channel = matches!(key, "in" | "-in");
    SearchFilterOption { key, syntax, description, values: Vec::new(), requires_value: true, is_channel }
}

fn chosen(key: &'static str, syntax: &'static str, description: Str, values: Vec<SearchValueOption>) -> SearchFilterOption {
    SearchFilterOption { key, syntax, description, values, requires_value: true, is_channel: false }
}

/// Values that say themselves what they are; the default one by its name.
fn plain_values(values: &[&'static str], default: &str) -> Vec<SearchValueOption> {
    values.iter().map(|value| SearchValueOption { value, description: None, is_default: *value == default }).collect()
}

fn any_of(values: &[&str]) -> Str {
    let values = values.iter().map(|value| (*value).to_owned()).collect();
    base::time::list(values, &get_formatting_locale(), r#"{"type":"disjunction"}"#).into()
}

pub fn get_search_filter_options() -> Vec<SearchFilterOption> {
    let contents: Vec<SearchValueOption> = [
        ("image", tr!("an uploaded image file")),
        ("video", tr!("an uploaded video file")),
        ("link", tr!("a URL typed in the message text")),
        ("file", tr!("any uploaded attachment")),
        ("embed", tr!("a rich embed or link preview (not an uploaded file)")),
        ("sound", tr!("an uploaded audio file")),
        ("poll", tr!("a poll")),
        ("sticker", tr!("a sticker")),
        ("forward", tr!("a forwarded message")),
    ]
    .into_iter()
    .map(|(value, description)| SearchValueOption { value, description: Some(description), is_default: false })
    .collect();
    let content_names = any_of(&contents.iter().map(|one| one.value).collect::<Vec<_>>());
    let date = tr!("a date or date range");
    vec![
        written("from", "from:", tr!("a user")),
        written("-from", "-from:", tr!("exclude a user")),
        written("mentions", "mentions:", tr!("a user")),
        written("-mentions", "-mentions:", tr!("exclude a user")),
        chosen("has", "has:", content_names.clone(), contents.clone()),
        chosen("-has", "-has:", tr!("exclude {values}", values = content_names), contents),
        written("before", "before:", date.clone()),
        written("on", "on:", date.clone()),
        written("during", "during:", date.clone()),
        written("after", "after:", date),
        written("in", "in:", tr!("a channel")),
        written("-in", "-in:", tr!("exclude a channel")),
        chosen("pinned", "pinned:", any_of(&["true", "false"]), plain_values(&["true", "false"], "")),
        chosen(
            "authorType",
            "author-type:",
            any_of(&["user", "bot", "webhook"]),
            plain_values(&["user", "bot", "webhook"], ""),
        ),
        written("link", "link:", tr!("a hostname, e.g. {exampleDomain}", exampleDomain = EXAMPLE_DOMAIN)),
        written("-link", "-link:", tr!("exclude a hostname, e.g. {exampleDomain}", exampleDomain = EXAMPLE_DOMAIN)),
        written("filename", "filename:", tr!("part of an attachment filename")),
        written("-filename", "-filename:", tr!("exclude part of an attachment filename")),
        written("ext", "ext:", tr!("a file extension, e.g. png")),
        written("-ext", "-ext:", tr!("exclude a file extension, e.g. png")),
        chosen(
            "sort",
            "sort:",
            any_of(&["timestamp", "relevance"]),
            plain_values(&["timestamp", "relevance"], "timestamp"),
        ),
        chosen("order", "order:", any_of(&["asc", "desc"]), plain_values(&["desc", "asc"], "desc")),
    ]
}

const INLINE_FILTER_KEYS: [&str; 4] = ["from", "in", "has", "mentions"];

/// The few filters that are offered first.
pub fn order_inline_filter_options(options: &[SearchFilterOption], allowed: SearchFilterEligibility) -> Vec<SearchFilterOption> {
    let find = |key: &&str| options.iter().find(|option| option.key == *key && allowed.allows(option)).cloned();
    INLINE_FILTER_KEYS.iter().filter_map(find).collect()
}

/// `buildHistoryFilterRows`: those, and then the others that do not exclude.
pub fn build_history_filter_rows(options: &[SearchFilterOption], allowed: SearchFilterEligibility) -> Vec<SearchFilterOption> {
    let mut rows = order_inline_filter_options(options, allowed);
    let others = options.iter().filter(|option| {
        !option.key.starts_with('-') && allowed.allows(option) && !INLINE_FILTER_KEYS.contains(&option.key)
    });
    rows.extend(others.cloned());
    rows
}
