// SPDX-License-Identifier: AGPL-3.0-or-later

//! The answers of the source to made up accounts, see `tests-emoji/run.mjs`; without its file there is nothing to do.

use super::emoji::EmojiUsageHistory;
use super::emoji_picker::{EmojiPickerStore, SYNC_SOURCES};
use super::emoji_types::FlatEmoji;
use super::usage_frecency::*;
use super::usage_sync::*;
use crate::{emoji, emoji_picker, Channel};
use base::{wire, Id, Str};
use host::synced::preferences::{EmojiPickerState, UsageStat};
use serde_json::{json, Map, Value};
use std::rc::Rc;

fn numbers(value: &Value) -> Vec<i64> {
    value.as_array().unwrap().iter().map(|value| value.as_i64().unwrap()).collect()
}
fn texts(value: &Value) -> Vec<Str> {
    serde_json::from_value(value.clone()).unwrap()
}
fn pairs(value: &Value) -> impl Iterator<Item = (Str, &Value)> {
    let pairs = value.as_array().unwrap().iter();
    pairs.map(|pair| (pair[0].as_str().unwrap().to_string().into(), &pair[1]))
}
fn read_usage(value: &Value) -> WireUsage {
    let stat = |of: &Value| UsageStat {
        count: of[0].as_u64().unwrap() as u32,
        last_used_ms: of[1].as_i64().unwrap(),
        recent_uses_ms: numbers(&of[2]),
        ..Default::default()
    };
    pairs(value).map(|(key, of)| (key, stat(of))).collect()
}
fn message(of: &Value) -> EmojiPickerState {
    EmojiPickerState {
        usage: read_usage(&of["usage"]),
        reaction_usage: read_usage(&of["reactionUsage"]),
        favorite_emoji_ids: texts(&of["favorites"]),
        collapsed_category_ids: texts(&of["collapsed"]),
        ..Default::default()
    }
}
fn said(of: &EmojiPickerState) -> Value {
    let usage = |usage: &WireUsage| {
        let stat = |stat: &UsageStat| json!([stat.count, stat.last_used_ms, stat.score as i64, stat.recent_uses_ms]);
        Value::Object(usage.iter().map(|(key, of)| (key.to_string(), stat(of))).collect::<Map<_, _>>())
    };
    json!([usage(&of.usage), usage(&of.reaction_usage), of.favorite_emoji_ids, of.collapsed_category_ids])
}
fn pick(emoji: &Rc<FlatEmoji>) -> Value {
    json!([emoji.name, emoji.unique_name, emoji.id])
}
fn picked(emojis: &[Rc<FlatEmoji>]) -> Value {
    emojis.iter().map(pick).collect()
}

fn sync(given: &Value) -> Value {
    let store: &'static EmojiPickerStore = Box::leak(Box::default());
    store.pending_emoji_uses.set(serde_json::from_value(given["uses"].clone()).unwrap());
    store.pending_reaction_uses.set(serde_json::from_value(given["reactions"].clone()).unwrap());
    let (local, incoming) = (message(&given["local"]), message(&given["incoming"]));
    let hooks = UsageSyncHooks { store, sources: &SYNC_SOURCES, lists: super::emoji_picker::copy_lists };
    let mut answer = vec![
        said(&hooks.rebase(&incoming, &incoming)),
        said(&hooks.rebase(&incoming, &local)),
        said(&hooks.merge_settled(&local, &incoming)),
    ];
    store.apply_message(&incoming);
    answer.push(said(&store.to_message()));
    hooks.on_pushed(&incoming);
    let pending = |of: &PendingUses| of.0.iter().map(|used| json!([used.key, used.at])).collect::<Value>();
    answer.push(json!([pending(&store.pending_emoji_uses.get()), pending(&store.pending_reaction_uses.get())]));
    answer.into()
}

fn rank(given: &Value) -> Value {
    let entry = |of: &Value| UsageEntry { count: of[0].as_u64().unwrap() as u32, recent_uses: numbers(&of[2]) };
    let usage = pairs(&given["usage"]).map(|(key, of)| (key, entry(of))).collect();
    let formula = if given["formula"] == "general" { UsageRankFormula::General } else { UsageRankFormula::Reaction };
    let ranking = rank_usage_map(&usage, given["now"].as_i64().unwrap(), 1, formula, normalize_plain_usage_key);
    let sorted = |of: &std::collections::HashMap<Str, f64>| {
        let mut all: Vec<_> = of.iter().map(|(key, value)| (key.clone(), *value as i64)).collect();
        all.sort_by(|a, b| ui::utils::compare_strings::compare_strings(&a.0, &b.0));
        json!(all)
    };
    json!([ranking.ranked_keys, sorted(&ranking.score_by_identity), sorted(&ranking.rank_by_identity)])
}

fn store(given: &Value) -> Value {
    let guilds: Vec<wire::GuildReady> = serde_json::from_value(given["guilds"].clone()).unwrap();
    crate::guild_list().set_for_test(
        guilds.iter().map(|guild| crate::Guild::new(&wire::Guild { id: guild.id, ..Default::default() })),
    );
    emoji().handle_gateway_ready(&guilds);
    emoji_picker().apply_message(&message(&given["picker"]));
    emoji().set_skin_tone(given["skin"].as_str().unwrap());
    let here = given["here"].as_str().and_then(Id::parse);
    let channel = here.map(|guild_id| {
        Channel::new(&wire::Channel { id: Id(5), guild_id: wire::Field::Is(guild_id), ..Default::default() })
    });
    let channel = channel.as_ref();
    let queries = texts(&given["queries"]);
    let all = emoji().get_all_emojis(channel);
    let each = |run: &dyn Fn(&str) -> Value| queries.iter().map(|query| run(query)).collect::<Value>();
    let markdown = all.iter().step_by(97).map(|of| emoji().get_emoji_markdown(of));
    let shortcode = |name: &Str| emoji().find_custom_emoji_for_shortcode(channel, name, None).and_then(|of| of.id);
    json!([
        picked(&all[all.len().saturating_sub(60)..]),
        all.len(),
        each(&|query| picked(&emoji().search(channel, query, 0, EmojiUsageHistory::General, None))),
        each(&|query| picked(&emoji().search(channel, query, 7, EmojiUsageHistory::Reaction, None))),
        here.map_or(json!([]), |id| each(&|query| picked(&emoji().search_for_role_icon(id, query)))),
        picked(&emoji().get_quick_reaction_emojis(channel, 9)),
        picked(&emoji_picker().get_frecent_emojis(&all, None, None)),
        picked(&emoji_picker().get_favorite_emojis(&all)),
        markdown.collect::<Vec<_>>(),
        texts(&given["shortcodes"]).iter().map(shortcode).collect::<Vec<_>>(),
    ])
}

/// Where they first differ.
fn difference(at: String, got: &Value, wanted: &Value) -> Option<String> {
    match (got, wanted) {
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            a.iter().zip(b).enumerate().find_map(|(index, (a, b))| difference(format!("{at}/{index}"), a, b))
        }
        (Value::Object(a), Value::Object(b)) if a.keys().eq(b.keys()) => {
            a.iter().find_map(|(key, value)| difference(format!("{at}/{key}"), value, &b[key]))
        }
        _ => (got != wanted).then(|| format!("{at}\n got    {got}\n wanted {wanted}")),
    }
}

#[test]
fn compared() {
    let Ok(path) = std::env::var("EMOJI_CASES") else { return };
    let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let (mut wrong, mut asked) = (0, 0);
    for (index, case) in cases.iter().enumerate() {
        let kind = case["kind"].as_str().unwrap();
        let answer = match kind {
            "sync" => sync(&case["given"]),
            "rank" => rank(&case["given"]),
            _ => store(&case["given"]),
        };
        asked += 1;
        if let Some(difference) = difference(format!("{index} {kind}"), &answer, &case["wanted"]) {
            wrong += 1;
            if wrong <= 4 {
                println!("{}", difference.chars().take(1500).collect::<String>());
            }
        }
    }
    println!("{asked} cases, {wrong} answered differently");
    assert_eq!(wrong, 0);
}
