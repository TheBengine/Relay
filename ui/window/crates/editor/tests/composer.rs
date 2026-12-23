// SPDX-License-Identifier: AGPL-3.0-or-later

//! The composer's logic against the answers of the TypeScript, which `composer_fixture.mjs` wrote down.

use editor::composer::autocomplete_trigger_policy::*;
use editor::composer::blockquote_lines::*;
use editor::composer::code_block_indent::*;
use editor::composer::code_block_wrap::*;
use editor::composer::command_option::*;
use editor::composer::composer_insert_payload::ComposerInsertPayload;
use editor::composer::composer_typeahead_trigger::*;
use editor::composer::guild_navigation_mentions::*;
use editor::composer::markdown_spans::*;
use editor::composer::reaction_shorthand_utils::*;
use editor::composer::silent_message_prefix::*;
use editor::composer::slash_command_options::*;
use editor::composer::slash_command_utils::*;
use editor::composer::slash_slot_autocomplete_query::*;
use editor::composer::slash_slot_persistence::*;
use editor::composer::slash_slot_validation::*;
use editor::composer::special_mentions::*;
use editor::composer::textarea_segment_manager::*;
use editor::composer::typed_emoji_match::*;
use editor::core::wide::Wide;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::rc::Rc;

const FLAGS: u32 = DEFAULT_COMPOSER_MARKDOWN_FLAGS;

/// The arguments of a call.
struct Args<'a>(&'a [Value]);

fn wide(value: &Value) -> Wide {
    match value.get("units") {
        Some(units) => units.as_array().unwrap().iter().map(|unit| unit.as_u64().unwrap() as u16).collect(),
        None => value.as_str().unwrap().into(),
    }
}

fn string(value: &Value) -> Rc<str> {
    value.as_str().unwrap().into()
}

fn offset(value: &Value) -> i32 {
    value.as_i64().unwrap() as i32
}

fn field(value: &Value, name: &str) -> i32 {
    offset(&value[name])
}

fn list<T>(value: &Value, read: impl Fn(&Value) -> T) -> Vec<T> {
    value.as_array().unwrap().iter().map(read).collect()
}

fn choice(value: &Value) -> CommandChoice {
    CommandChoice { name: string(&value["name"]), value: string(&value["value"]) }
}

fn option(value: &Value) -> CommandOption {
    CommandOption {
        name: string(&value["name"]),
        description: string(&value["description"]),
        kind: SlashSlotType::parse(value["type"].as_str().unwrap()).unwrap(),
        required: value["required"].as_bool().unwrap(),
        allow_empty: value.get("allowEmpty").and_then(Value::as_bool),
        choices: value.get("choices").map(|choices| list(choices, choice).into()),
    }
}

fn segment(value: &Value) -> MentionSegment {
    MentionSegment {
        kind: MentionSegmentType::parse(value["type"].as_str().unwrap()).unwrap(),
        id: string(&value["id"]),
        display_text: wide(&value["displayText"]),
        actual_text: wide(&value["actualText"]),
        start: field(value, "start"),
        end: field(value, "end"),
    }
}

fn quote_line(value: &Value) -> BlockquoteLine {
    let (start, end) = (field(value, "start"), field(value, "end"));
    BlockquoteLine { start, content_start: field(value, "contentStart"), end }
}

fn range(value: &Value) -> SourceRange {
    SourceRange { start: field(value, "start"), end: field(value, "end") }
}

fn slot_state(value: &Value) -> PersistedSlashSlotState {
    PersistedSlashSlotState {
        option_name: string(&value["optionName"]),
        option_type: SlashSlotType::parse(value["optionType"].as_str().unwrap()).unwrap(),
        required: value["required"].as_bool().unwrap(),
        description: string(&value["description"]),
        choices: list(&value["choices"], choice).into(),
        validity: SlashSlotValidity::parse(value["validity"].as_str().unwrap()).unwrap(),
        validation_error: value["validationError"].as_str().map(|e| SlashSlotValidationError::parse(e).unwrap()),
        touched: value["touched"].as_bool().unwrap(),
        allow_empty: value.get("allowEmpty").and_then(Value::as_bool),
    }
}

impl Args<'_> {
    fn wide(&self, at: usize) -> Wide {
        wide(&self.0[at])
    }
    fn int(&self, at: usize) -> i32 {
        offset(&self.0[at])
    }
    fn flags(&self, at: usize) -> u32 {
        self.0[at].as_u64().unwrap() as u32
    }
    fn is(&self, at: usize) -> bool {
        self.0[at].as_bool().unwrap()
    }
    fn lines(&self, at: usize) -> Vec<BlockquoteLine> {
        list(&self.0[at], quote_line)
    }
}

fn show_wide(text: &Wide) -> Value {
    match String::from_utf16(text.units()) {
        Ok(text) => text.into(),
        Err(_) => json!({ "units": text.units() }),
    }
}

fn show_range(start: i32, end: i32) -> Value {
    json!({ "start": start, "end": end })
}

fn show_span(span: &MarkdownSpan) -> Value {
    json!({ "start": span.start, "end": span.end, "role": span.role.as_str(), "format": span.format })
}

fn show_segment(segment: &MentionSegment) -> Value {
    json!({
        "type": segment.kind.as_str(), "id": &*segment.id, "start": segment.start, "end": segment.end,
        "displayText": show_wide(&segment.display_text), "actualText": show_wide(&segment.actual_text),
    })
}

fn show_edit(start: i32, end: i32, text: &Wide) -> Value {
    json!({ "start": start, "end": end, "text": show_wide(text) })
}

fn show_quote_edit(edit: Option<BlockquoteEdit>) -> Value {
    let show = |edit: BlockquoteEdit| {
        json!({ "start": edit.start, "end": edit.end, "text": show_wide(&edit.text), "caret": edit.caret })
    };
    edit.map_or(Value::Null, show)
}

fn show_emoji(found: &TypedEmojiMatch) -> Value {
    json!({ "start": found.start, "end": found.end, "name": show_wide(&found.name) })
}

fn show_slot_state(state: Option<PersistedSlashSlotState>) -> Value {
    let Some(state) = state else { return Value::Null };
    let mut shown = json!({
        "version": 1, "optionName": &*state.option_name, "optionType": state.option_type, "required": state.required,
        "description": &*state.description, "choices": state.choices, "validity": state.validity.as_str(),
        "validationError": state.validation_error.map(|error| error.as_str()), "touched": state.touched,
    });
    if let Some(allow_empty) = state.allow_empty {
        shown["version"] = 2.into();
        shown["allowEmpty"] = allow_empty.into();
    }
    shown
}

fn show_payload(payload: ComposerInsertPayload) -> Value {
    let ComposerInsertPayload::Mention { mention_type, id, display, wire } = payload else { panic!("not a mention") };
    json!({
        "kind": "mention", "mentionType": mention_type.as_str(), "id": &*id,
        "display": show_wide(&display), "wire": show_wide(&wire),
    })
}

fn show_list<T>(items: &[T], show: impl Fn(&T) -> Value) -> Value {
    items.iter().map(show).collect()
}

fn trigger(value: &Value) -> TriggerType {
    TriggerType::parse(value.as_str().unwrap()).unwrap()
}

fn wire_kind(value: &Value) -> ComposerWireKind {
    match value.as_str().unwrap() {
        "user" => ComposerWireKind::User,
        "role" => ComposerWireKind::Role,
        _ => ComposerWireKind::Channel,
    }
}

fn answer(name: &str, a: &Args) -> Value {
    markdown_answer(name, a).or_else(|| quote_answer(name, a)).or_else(|| slash_answer(name, a)).unwrap_or_else(|| {
        let text = a.0.first().filter(|text| text.is_string() || text.get("units").is_some());
        other_answer(name, a, &text.map(wide).unwrap_or_default())
    })
}

fn markdown_answer(name: &str, a: &Args) -> Option<Value> {
    let spans = |flags| compute_markdown_highlight_spans(&a.wide(0), flags);
    let show_body = |body: &CodeBlockBody| show_range(body.start, body.end);
    Some(match name {
        "analyzeComposerMarkdown" => {
            let analysis = analyze_composer_markdown(&a.wide(0), a.flags(1));
            let mut escapes: Vec<i32> = analysis.escapes.iter().copied().collect();
            escapes.sort();
            json!({
                "spans": show_list(&analysis.spans, |s| json!([s.start, s.end, s.role.as_str(), s.format])),
                "codeBlocks": show_list(&analysis.code_blocks, |b| json!({
                    "start": b.start, "bodyStart": b.body_start, "contentStart": b.content_start,
                    "contentEnd": b.content_end, "end": b.end,
                })),
                "links": show_list(&analysis.links, |r| show_range(r.start, r.end)),
                "tokens": show_list(&analysis.tokens, |t| json!([t.start, t.end, t.node.tag_name()])),
                "textRanges": show_list(&analysis.text_ranges, |r| show_range(r.start, r.end)),
                "escapes": escapes,
            })
        }
        "markSilentMessagePrefix" => {
            show_list(&mark_silent_message_prefix(&spans(FLAGS), &a.wide(0)), show_span)
        }
        "splitSpansByLine" => {
            let lines = split_spans_by_line(&spans(FLAGS), &list(&a.0[1], wide));
            show_list(&lines, |line| show_list(line, show_span))
        }
        "isCoveredByCode" => is_covered_by_code(&spans(FLAGS), a.int(1), a.int(2)).into(),
        "isInsideMarkdownCode" => is_inside_markdown_code(&a.wide(0), a.int(1), a.int(2), a.flags(3)).into(),
        "longestBacktickRun" => longest_backtick_run(&a.wide(0)).into(),
        "closeOpenCodeFence" => show_wide(&close_open_code_fence(&a.wide(0))),
        "findCodeBlockBodies" => show_list(&find_code_block_bodies(&a.wide(0), a.flags(1)), show_body),
        "isOffsetInsideCodeBlock" => is_offset_inside_code_block(&a.wide(0), a.int(1)).into(),
        "hasVisibleContent" => has_visible_content(&a.wide(0)).into(),
        "analyzeCodeIndent" => match analyze_code_indent(&a.wide(0), a.int(1), a.int(2), a.is(3)) {
            None => Value::Null,
            Some(plan) => json!({
                "edits": show_list(&plan.edits, |edit| show_edit(edit.start, edit.end, &edit.text)),
                "selectionStart": plan.selection_start, "selectionEnd": plan.selection_end,
            }),
        },
        "planCodeBlockWrap" => match plan_code_block_wrap(&a.wide(0), a.int(1), a.int(2)) {
            None => Value::Null,
            Some(plan) => json!({
                "wrapped": plan.wrapped, "selectionStart": plan.selection_start, "selectionEnd": plan.selection_end,
                "opening": show_edit(plan.opening.start, plan.opening.end, &plan.opening.text),
                "closing": show_edit(plan.closing.start, plan.closing.end, &plan.closing.text),
            }),
        },
        "findTypedEmojiShortcodes" => {
            let typed = read_typed_emoji_source(&a.wide(0), a.flags(1));
            show_list(&find_typed_emoji_shortcodes(&typed), show_emoji)
        }
        "findTypedEmojiShortcode" => {
            let typed = read_typed_emoji_source(&a.wide(0), a.flags(1));
            find_typed_emoji_shortcode(&typed, a.int(2)).as_ref().map_or(Value::Null, show_emoji)
        }
        _ => return None,
    })
}

fn quote_answer(name: &str, a: &Args) -> Option<Value> {
    Some(match name {
        "findBlockquoteMarkers" => {
            let (text, flags) = (a.wide(0), a.flags(1));
            let spans = compute_markdown_highlight_spans(&text, flags);
            let found = find_blockquote_markers(&text, &spans, flags, a.0[2].as_i64().map(|most| most as i32));
            let multiline =
                found.multiline.map(|m| json!({ "line": m.line, "indent": m.indent, "splits": m.splits }));
            json!({ "markerEnds": found.marker_ends, "multiline": multiline })
        }
        "planBlockquoteLineBreak" => {
            show_quote_edit(plan_blockquote_line_break(&a.wide(0), &a.lines(1), a.int(2), a.flags(3)))
        }
        "planBlockquoteBackspace" => {
            show_quote_edit(plan_blockquote_backspace(&a.wide(0), &a.lines(1), a.int(2), a.flags(3)))
        }
        "planBlockquoteForwardDelete" => {
            show_quote_edit(plan_blockquote_forward_delete(&a.wide(0), &a.lines(1), a.int(2), a.flags(3)))
        }
        "planBlockquoteContentStartDelete" => {
            let unit = BlockquoteDeleteUnit::parse(a.0[4].as_str().unwrap()).unwrap();
            let atoms = list(&a.0[2], range);
            show_quote_edit(plan_blockquote_content_start_delete(&a.wide(0), &a.lines(1), &atoms, a.int(3), unit))
        }
        "isInsideBlockquoteContent" => is_inside_blockquote_content(&a.lines(0), a.int(1)).into(),
        "planBlockquotePaste" => {
            let (display, segments) = (wide(&a.0[4]["display"]), list(&a.0[4]["segments"], segment));
            let pasted = PastedText { display, segments };
            let plan = plan_blockquote_paste(&a.wide(0), &a.lines(1), a.int(2), a.int(3), &pasted, a.flags(5));
            json!({ "display": show_wide(&plan.display), "segments": show_list(&plan.segments, show_segment) })
        }
        "planBlockquoteDropCaret" => json!(plan_blockquote_drop_caret(a.int(0), a.int(1), a.int(2))),
        "resolveBlockquoteSelection" => {
            let selection = resolve_blockquote_selection(&a.lines(0), a.int(1), a.int(2));
            json!({ "anchor": selection.anchor, "focus": selection.focus })
        }
        "blockquoteContentRange" => {
            let range = blockquote_content_range(&a.lines(0), a.int(1), a.int(2));
            show_range(range.start, range.end)
        }
        "planBlockquoteMove" => json!(plan_blockquote_move(&a.lines(0), a.int(1), a.is(2))),
        "planBlockquoteLineDown" => json!(plan_blockquote_line_down(&a.lines(0), a.int(1), a.int(2))),
        "dropTrailingEmptyBlockquoteLines" => {
            show_wide(&drop_trailing_empty_blockquote_lines(&a.wide(0), a.flags(1)))
        }
        _ => return None,
    })
}

fn slash_answer(name: &str, a: &Args) -> Option<Value> {
    Some(match name {
        "validateSlot" => {
            let resolve = |query: &Wide| {
                let known = [("bob", "7"), ("mods", "8"), ("room", "9")];
                known.iter().find(|(name, _)| query == name).map(|(_, id)| Rc::from(*id))
            };
            let resolver: Option<SlashSlotResolver> = if a.is(2) { Some(&resolve) } else { None };
            let choices = a.0[4].as_array().map(|_| list(&a.0[4], choice));
            let resolvers = SlashSlotResolvers {
                resolve_user: resolver,
                resolve_channel: resolver,
                resolve_role: resolver,
                required: a.is(3),
                choices: choices.as_deref(),
            };
            let kind = SlashSlotType::parse(a.0[0].as_str().unwrap()).unwrap();
            let result = validate_slot(kind, &a.wide(1), &resolvers);
            let mut shown = json!({ "valid": result.valid });
            if let Some(wire) = &result.resolved_wire {
                shown["resolvedWire"] = show_wide(wire);
            }
            if let Some(error) = result.error {
                shown["error"] = error.as_str().into();
            }
            shown
        }
        "parseComposerWireToken" => match parse_composer_wire_token(&a.wide(0)) {
            None => Value::Null,
            Some(ComposerWireToken::Emoji { id, animated }) => {
                json!({ "kind": "emoji", "id": &*id, "animated": animated })
            }
            Some(ComposerWireToken::Mention { kind, id }) => {
                let kinds = [("user", ComposerWireKind::User), ("role", ComposerWireKind::Role)];
                let kind = kinds.iter().find(|(_, known)| *known == kind).map_or("channel", |(name, _)| name);
                json!({ "kind": kind, "id": &*id })
            }
        },
        "parseComposerWireId" => json!(parse_composer_wire_id(&a.wide(0), wire_kind(&a.0[1])).as_deref()),
        "normalizeSlotAutocompleteQuery" => {
            show_wide(&normalize_slot_autocomplete_query(&SlashSlotAutocompleteContext {
                command_name: None,
                option_name: string(&a.0[0]["optionName"]),
                option_type: SlashSlotType::parse(a.0[0]["optionType"].as_str().unwrap()).unwrap(),
                choices: Rc::from([]),
                query: wide(&a.0[0]["query"]),
            }))
        }
        "partitionSlashCommandOptions" => {
            let parts = partition_slash_command_options(&list(&a.0[0], option));
            json!([parts.required, parts.optional])
        }
        "computeAbsentOptionalOptions" => {
            json!(compute_absent_optional_options(&list(&a.0[0], option), &list(&a.0[1], string)))
        }
        "createSlashCommandStateSegmentId" => {
            json!(create_slash_command_state_segment_id(a.0[0].as_str().unwrap(), &list(&a.0[1], option)))
        }
        "parsePersistedSlashCommandOptions" => json!(parse_persisted_slash_command_options(&a.0[0])),
        "parseSlashCommandStateSegment" => match parse_slash_command_state_segment(&segment(&a.0[0])) {
            None => Value::Null,
            Some(state) => {
                json!({ "version": 1, "commandName": &*state.command_name, "optionalOptions": state.optional_options })
            }
        },
        "createSlashSlotStateSegmentId" => create_slash_slot_state_segment_id(&slot_state(&a.0[0])).into(),
        "parseSlashSlotStateSegmentId" => {
            show_slot_state(parse_slash_slot_state_segment_id(a.0[0].as_str().unwrap()))
        }
        "isSlashSlotStateSegmentId" => is_slash_slot_state_segment_id(a.0[0].as_str().unwrap()).into(),
        "parseSlashSlotStateSegment" => show_slot_state(parse_slash_slot_state_segment(&segment(&a.0[0]))),
        _ => return None,
    })
}

fn other_answer(name: &str, a: &Args, text: &Wide) -> Value {
    match name {
        "hasOpenCodeBefore" => has_open_code_before(text, a.int(1)).into(),
        "findTypedSpecialMentions" => {
            let mentions = find_typed_special_mentions(text, a.0[1].as_i64().map(|caret| caret as i32));
            show_list(&mentions, |m| json!({ "start": m.start, "end": m.end, "kind": m.kind.as_str() }))
        }
        "isSpecialMentionKind" => SpecialMentionKind::parse(a.0[0].as_str().unwrap()).is_some().into(),
        "createSpecialMentionPayload" => {
            show_payload(create_special_mention_payload(SpecialMentionKind::parse(a.0[0].as_str().unwrap()).unwrap()))
        }
        "createRolesNavigationPayload" => show_payload(create_roles_navigation_payload(text.clone())),
        "areSpecialMentionsAllowed" => {
            let channel = a.0[0].as_object().map(|channel| SpecialMentionChannel {
                in_guild: channel["inGuild"].as_bool().unwrap(),
                is_group_dm: channel["isGroupDm"].as_bool().unwrap(),
            });
            let triggers = a.0[2].as_array().map(|_| list(&a.0[2], trigger));
            are_special_mentions_allowed(channel, a.0[1].as_bool(), triggers.as_deref(), a.is(3)).into()
        }
        "isAutocompleteTriggerAllowed" => {
            let triggers = a.0[1].as_array().map(|_| list(&a.0[1], trigger));
            is_autocomplete_trigger_allowed(trigger(&a.0[0]), triggers.as_deref()).into()
        }
        "buildComposerMenuMatch" => match build_composer_menu_match(text, &a.wide(1)) {
            None => Value::Null,
            Some(found) => json!({
                "leadOffset": found.lead_offset, "matchingString": show_wide(&found.matching_string),
                "replaceableString": show_wide(&found.replaceable_string),
            }),
        },
        "detectAutocompleteTrigger" => match detect_autocomplete_trigger(text) {
            None => Value::Null,
            Some(found) => json!({
                "type": found.trigger_type.as_str(), "index": found.index,
                "match": show_list(&found.groups, show_wide), "matchedText": show_wide(&found.matched_text),
            }),
        },
        "isEmojiReactionShorthand" => is_emoji_reaction_shorthand(text).into(),
        "isReactionShorthandText" => is_reaction_shorthand_text(text).into(),
        "isReactionShorthandPrefix" => is_reaction_shorthand_prefix(text, &a.wide(1)).into(),
        "parseSilentMessagePrefix" => match parse_silent_message_prefix(text) {
            None => Value::Null,
            Some(p) => json!({ "tokenStart": p.token_start, "tokenEnd": p.token_end, "end": p.end }),
        },
        "TextareaSegmentManager" => {
            let mut manager = TextareaSegmentManager::default();
            manager.set_segments(list(&a.0[1], segment));
            let actual = manager.display_to_actual(text);
            let updated =
                show_list(manager.update_segments_for_text_change(a.int(2), a.int(3), a.int(4)), show_segment);
            let kind = MentionSegmentType::User;
            let new_text = manager.insert_segment(text, a.int(2), &"@bob".into(), &"<@1>".into(), kind, "1".into());
            json!([show_wide(&actual), updated, show_wide(&new_text), show_list(manager.segments(), show_segment)])
        }
        _ => panic!("{name} is not known here"),
    }
}

fn cases() -> String {
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/composer_fixture.jsonl");
    std::fs::read_to_string(std::env::var("COMPOSER_CASES").unwrap_or(fixture.into())).unwrap()
}

#[test]
fn answers_as_the_typescript_does() {
    let mut wrong: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let cases = cases();
    for line in cases.lines() {
        let case: Value = serde_json::from_str(line).unwrap();
        let name = case[0].as_str().unwrap();
        let found = answer(name, &Args(case[1].as_array().unwrap()));
        if found != case[2] {
            let first = || (0, format!("{}\n  expected {}\n  found    {found}", case[1], case[2]));
            wrong.entry(name.into()).or_insert_with(first).0 += 1;
        }
    }
    let report: String = wrong.iter().map(|(name, (count, first))| format!("{name}: {count} wrong\n{first}\n")).collect();
    assert!(wrong.is_empty(), "of {} calls:\n{report}", cases.lines().count());
}

/// Offsets that lie anywhere, texts that end anywhere: an answer, never a panic.
#[test]
fn takes_any_offset() {
    let cases = cases();
    let texts = cases.lines().filter(|line| line.starts_with("[\"analyzeComposerMarkdown\"")).take(40);
    for line in texts {
        let case: Value = serde_json::from_str(line).unwrap();
        let text = wide(&case[1][0]);
        let offsets = [i32::MIN, -1, 0, 1, text.len() / 2, text.len(), text.len() + 1, i32::MAX];
        for (from, to) in offsets.iter().flat_map(|from| offsets.iter().map(move |to| (*from, *to))) {
            let line = BlockquoteLine { start: from, content_start: to, end: from };
            let lines = [line, BlockquoteLine { end: to, ..line }, BlockquoteLine { end: i32::MAX, ..line }];
            for caret in [from, to] {
                plan_blockquote_line_break(&text, &lines, caret, FLAGS);
                plan_blockquote_backspace(&text, &lines, caret, FLAGS);
                plan_blockquote_forward_delete(&text, &lines, caret, FLAGS);
                for unit in [BlockquoteDeleteUnit::Character, BlockquoteDeleteUnit::Word, BlockquoteDeleteUnit::Line] {
                    plan_blockquote_content_start_delete(&text, &lines, &[], caret, unit);
                }
                plan_blockquote_move(&lines, caret, true);
                plan_blockquote_move(&lines, caret, false);
                plan_blockquote_line_down(&lines, caret, text.len());
            }
            plan_blockquote_drop_caret(from, to, 1);
            resolve_blockquote_selection(&lines, from, to);
            blockquote_content_range(&lines, from, to);
            let segment = MentionSegment {
                kind: MentionSegmentType::User,
                id: "1".into(),
                display_text: "@b".into(),
                actual_text: "<@1>".into(),
                start: from,
                end: to.min(from.saturating_add(99)),
            };
            let pasted = PastedText { display: text.clone(), segments: vec![segment.clone()] };
            plan_blockquote_paste(&text, &lines, from, to, &pasted, FLAGS);
            analyze_code_indent(&text, from, to, true);
            analyze_code_indent(&text, from, to, false);
            plan_code_block_wrap(&text, from, to.min(text.len() + 9));
            is_inside_markdown_code(&text, from, to, FLAGS);
            find_typed_emoji_shortcode(&read_typed_emoji_source(&text, FLAGS), from);
            let mut manager = TextareaSegmentManager::default();
            manager.set_segments(vec![segment]);
            manager.display_to_actual(&text);
            manager.update_segments_for_text_change(from, to, 3);
            manager.insert_segment(&text, from, &text, &text, MentionSegmentType::Emoji, "2".into());
        }
    }
}
