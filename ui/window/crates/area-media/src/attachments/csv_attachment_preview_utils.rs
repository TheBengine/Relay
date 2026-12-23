// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/attachments/CsvAttachmentPreviewUtils.ts

use crate::messaging::attachment_preview_utils::{extension_of, normalized_type};
use base::wire::Attachment;
use markdown_ast::{Node as Ast, TableAlignment};

const MAX_COLUMNS: usize = 50;
const MAX_CELLS: usize = 5000;
const MAX_CELL_LENGTH: usize = 1000;
const TRUNCATED_CELL_SUFFIX: &str = "...";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CsvPreview {
    pub rows: Vec<Vec<String>>,
    pub row_count: usize,
    pub column_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CsvPreviewLayout {
    pub hidden_column_count: usize,
    pub hidden_row_count: usize,
    pub visible_column_count: usize,
    pub visible_row_count: usize,
}

pub fn is_csv_attachment(attachment: &Attachment) -> bool {
    extension_of(&attachment.filename) == "csv" || matches!(normalized_type(attachment).as_str(), "text/csv" | "application/csv")
}

#[derive(Default)]
struct Reading {
    preview: CsvPreview,
    stored_cells: usize,
    row: Vec<String>,
    row_columns: usize,
    cell: String,
    cell_length: usize,
}

impl Reading {
    fn is_storing(&self) -> bool {
        self.stored_cells < MAX_CELLS && self.row_columns < MAX_COLUMNS
    }
    fn append(&mut self, character: char) {
        if self.cell_length < MAX_CELL_LENGTH && self.is_storing() {
            self.cell.push(character);
        }
        self.cell_length += character.len_utf16();
    }
    fn push_cell(&mut self) {
        let mut cell = std::mem::take(&mut self.cell);
        if self.is_storing() {
            if self.cell_length > MAX_CELL_LENGTH {
                cell.push_str(TRUNCATED_CELL_SUFFIX);
            }
            self.row.push(cell);
        }
        self.row_columns += 1;
        self.cell_length = 0;
    }
    fn push_row(&mut self) {
        self.push_cell();
        let row = std::mem::take(&mut self.row);
        if self.stored_cells < MAX_CELLS {
            self.stored_cells += row.len();
            self.preview.rows.push(row);
        }
        self.preview.row_count += 1;
        self.preview.column_count = self.preview.column_count.max(self.row_columns);
        self.row_columns = 0;
    }
}

pub fn parse_csv_preview(content: &str) -> CsvPreview {
    let mut reading = Reading::default();
    let mut in_quotes = false;
    let mut characters = content.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '"' if in_quotes && characters.peek() == Some(&'"') => {
                characters.next();
                reading.append('"');
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => reading.push_cell(),
            '\n' | '\r' if !in_quotes => {
                reading.push_row();
                if character == '\r' && characters.peek() == Some(&'\n') {
                    characters.next();
                }
            }
            _ => reading.append(character),
        }
    }
    if reading.cell_length > 0 || reading.row_columns > 0 {
        reading.push_row();
    }
    reading.preview
}

/// `max_rows`: `usize::MAX` for no limit.
pub fn get_csv_preview_layout(preview: &CsvPreview, max_rows: usize) -> CsvPreviewLayout {
    let visible_column_count = preview.column_count.clamp(1, MAX_COLUMNS);
    let visible_row_count = preview.rows.len().min(max_rows).min(MAX_CELLS / visible_column_count);
    CsvPreviewLayout {
        hidden_column_count: preview.column_count.saturating_sub(visible_column_count),
        hidden_row_count: preview.row_count.saturating_sub(visible_row_count),
        visible_column_count,
        visible_row_count,
    }
}

fn build_table_row(cells: &[&str], column_count: usize) -> Ast {
    let cell = |at: usize| Ast::TableCell {
        children: vec![Ast::Text { content: cells.get(at).copied().unwrap_or_default().to_owned() }],
    };
    Ast::TableRow { cells: (0..column_count).map(cell).collect() }
}

pub fn build_csv_table_node(
    preview: &CsvPreview,
    layout: CsvPreviewLayout,
    hidden_columns_label: Option<&str>,
    hidden_rows_label: Option<&str>,
) -> Ast {
    let visible = layout.visible_column_count;
    let column_count = visible + usize::from(hidden_columns_label.is_some());
    let cells_of = |row: &Vec<String>| row.iter().take(visible).map(|cell| cell.to_owned()).collect::<Vec<_>>();
    let mut shown = preview.rows.iter().take(layout.visible_row_count).map(cells_of);
    let mut header = shown.next().unwrap_or_default();
    if let Some(label) = hidden_columns_label {
        header.resize(visible, String::new());
        header.push(label.to_owned());
    }
    let row = |cells: &Vec<String>| build_table_row(&cells.iter().map(String::as_str).collect::<Vec<_>>(), column_count);
    let mut rows = shown.map(|cells| row(&cells)).collect::<Vec<_>>();
    rows.extend(hidden_rows_label.map(|label| build_table_row(&[label], column_count)));
    Ast::Table { header: Box::new(row(&header)), alignments: vec![TableAlignment::None; column_count], rows }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_quotes_and_line_ends() {
        let preview = parse_csv_preview("a,\"b,\"\"x\"\"\",c\r\n1,\"two\nlines\"\n\n,,");
        assert_eq!(
            preview.rows,
            [vec!["a", "b,\"x\"", "c"], vec!["1", "two\nlines"], vec![""], vec!["", "", ""]].map(|row| row.into_iter().map(str::to_owned).collect::<Vec<_>>())
        );
        assert_eq!((preview.row_count, preview.column_count), (4, 3));
        assert_eq!(parse_csv_preview("").row_count, 0);
    }

    #[test]
    fn limits() {
        let wide = parse_csv_preview(&format!("{}\n{}", ["x"; 60].join(","), "y".repeat(1001)));
        assert_eq!(wide.rows[0].len(), 50);
        assert!(wide.rows[1][0].ends_with("y..."));
        let layout = get_csv_preview_layout(&wide, 1);
        assert_eq!((layout.hidden_column_count, layout.hidden_row_count), (10, 1));
        let Ast::Table { header, rows, .. } = build_csv_table_node(&wide, layout, Some("more"), Some("rest")) else { panic!() };
        let Ast::TableRow { cells } = *header else { panic!() };
        assert_eq!((cells.len(), rows.len()), (51, 1));
        let long = parse_csv_preview(&"a,b\n".repeat(3000));
        assert_eq!((long.rows.len(), long.row_count), (2500, 3000));
    }
}
