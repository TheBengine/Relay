// SPDX-License-Identifier: AGPL-3.0-or-later

//! No file that somebody sends may stop the window of those who see it.

use super::csv_attachment_preview_utils::{get_csv_preview_layout, parse_csv_preview};
use super::textual_attachment_preview_utils::{get_line_count, lines_of};
use crate::messaging::names::split_filename;
use base::random_text::survives;

#[test]
fn any_file() {
    const PIECES: &[&str] = &[",", ";", "\"", "\"\"", "\r", "\n", "\r\n", "a,b", "\"a,b\"", ".", ".tar.gz", "|", "`"];
    survives(4_000, PIECES, 16, |text, random| {
        let preview = parse_csv_preview(text);
        get_csv_preview_layout(&preview, random.below(4));
        lines_of(text);
        get_line_count(Some(text));
        split_filename(text);
    });
}
