// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/composerOffsets.ts

//! Markdown signs put around the selection, or taken away again.

use super::blockquote_lines::{blockquote_content_range, BlockquoteLine};
use super::code_block_wrap::{plan_code_block_wrap, CodeBlockWrapPlan};
use super::composer_offsets::{
    build_display_layout, replace_composer_text, select_composer_offset, select_composer_range,
    ComposerSelectionOffsets, DisplayLayout,
};
use super::markdown_spans::SourceRange;
use crate::core::wide::Wide;

#[derive(Clone, Copy, PartialEq)]
enum WrapClass {
    Inside,
    Flank,
    None,
}

const ASTERISK: u16 = b'*' as u16;

fn asterisks<'a>(units: impl Iterator<Item = &'a u16>) -> usize {
    units.take_while(|unit| **unit == ASTERISK).count()
}

fn asterisk_run_contains_format(run_length: usize, marker_length: usize) -> bool {
    if marker_length == 1 { run_length % 2 == 1 } else { run_length >= 2 }
}

fn classify_wrap(display: &Wide, SourceRange { start, end }: SourceRange, prefix: &str, suffix: &str) -> WrapClass {
    let (before, selected, after) = (display.head(start), display.slice(start, end), display.tail(end));
    if prefix == suffix && (prefix == "*" || prefix == "**") {
        let both = |a: usize, b: usize| {
            asterisk_run_contains_format(a, prefix.len()) && asterisk_run_contains_format(b, prefix.len())
        };
        // Counted to the end of the whole text, not of the selection.
        let leading = asterisks(display.tail(start).units().iter());
        let trailing = asterisks(display.head(end).units().iter().rev());
        if both(leading, trailing) && selected.units().len() >= leading + trailing {
            return WrapClass::Inside;
        }
        let flanked = both(asterisks(before.units().iter().rev()), asterisks(after.units().iter()));
        return if flanked { WrapClass::Flank } else { WrapClass::None };
    }
    let is_long_enough = selected.units().len() >= prefix.len() + suffix.len();
    if is_long_enough && selected.starts_with(prefix) && selected.ends_with(suffix) {
        WrapClass::Inside
    } else if before.ends_with(prefix) && after.starts_with(suffix) {
        WrapClass::Flank
    } else {
        WrapClass::None
    }
}

fn code_block_plan_for(
    layout: &DisplayLayout,
    lines: &[BlockquoteLine],
    range: SourceRange,
    prefix: &str,
    suffix: &str,
) -> Option<CodeBlockWrapPlan> {
    let is_quoted = lines.iter().any(|line| line.start < range.end && range.start < line.end);
    if prefix != "`" || suffix != "`" || is_quoted {
        return None;
    }
    let plan = plan_code_block_wrap(&layout.scan_text(), range.start, range.end)?;
    let flanked = !plan.wrapped && classify_wrap(&layout.text, range, prefix, suffix) == WrapClass::Flank;
    (!flanked).then_some(plan)
}

pub struct SelectionWrappers {
    pub offsets: Option<ComposerSelectionOffsets>,
    pub wrapped: Vec<bool>,
}

/// Which of the signs stand around the selection.
pub fn query_composer_selection_wrappers(queries: &[(&str, &str)]) -> SelectionWrappers {
    let layout = build_display_layout();
    let offsets = layout.selection();
    let lines = layout.blockquote_lines();
    let range = offsets.map(|offsets| blockquote_content_range(&lines, offsets.anchor, offsets.focus));
    let Some(range) = range.filter(|range| range.start != range.end) else {
        return SelectionWrappers { offsets, wrapped: vec![false; queries.len()] };
    };
    let is_wrapped = |(prefix, suffix): &(&str, &str)| match code_block_plan_for(&layout, &lines, range, prefix, suffix)
    {
        Some(plan) => plan.wrapped,
        None => classify_wrap(&layout.text, range, prefix, suffix) != WrapClass::None,
    };
    SelectionWrappers { offsets, wrapped: queries.iter().map(is_wrapped).collect() }
}

pub fn wrap_composer_selection(prefix: &str, suffix: &str) {
    let layout = build_display_layout();
    let Some(offsets) = layout.selection() else { return };
    let lines = layout.blockquote_lines();
    let range = blockquote_content_range(&lines, offsets.anchor, offsets.focus);
    let SourceRange { start, end } = range;
    let restore = |start: i32, end: i32| match offsets.anchor > offsets.focus {
        true => select_composer_range(end, start),
        false => select_composer_range(start, end),
    };
    if let Some(plan) = code_block_plan_for(&layout, &lines, range, prefix, suffix) {
        replace_composer_text(plan.closing.start, plan.closing.end, plan.closing.text);
        replace_composer_text(plan.opening.start, plan.opening.end, plan.opening.text);
        restore(plan.selection_start, plan.selection_end);
        return;
    }
    let (before, after) = (prefix.len() as i32, suffix.len() as i32);
    match classify_wrap(&layout.text, range, prefix, suffix) {
        WrapClass::Inside => {
            replace_composer_text(end - after, end, "");
            replace_composer_text(start, start + before, "");
            restore(start, end - before - after);
        }
        WrapClass::Flank => {
            replace_composer_text(end, end + after, "");
            replace_composer_text(start - before, start, "");
            restore(start - before, end - before);
        }
        WrapClass::None => {
            let selected = layout.text.slice(start, end);
            if prefix == "`" && suffix == "`" && selected.has("\n") {
                return;
            }
            replace_composer_text(end, end, suffix);
            replace_composer_text(start, start, prefix);
            if selected.is_empty() {
                select_composer_offset(start + before);
            } else {
                restore(start + before, end + before);
            }
        }
    }
}
