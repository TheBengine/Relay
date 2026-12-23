// SPDX-License-Identifier: AGPL-3.0-or-later
// After prettier's own printer (MIT, James Long and others)

//! Text with places where a line may break, laid out to a width.

pub enum Doc {
    Text(String),
    /// A space, or a new line when its group does not fit.
    Line,
    /// Nothing, or a new line when its group does not fit.
    SoftLine,
    HardLine,
    All(Vec<Doc>),
    Indent(Box<Doc>),
    Group(Box<Doc>),
    /// What to show, a separator, what to show, ..: a separator breaks only before what does not fit.
    Fill(Vec<Doc>),
}

pub fn text(text: impl Into<String>) -> Doc {
    Doc::Text(text.into())
}
pub fn indent(doc: Doc) -> Doc {
    Doc::Indent(Box::new(doc))
}
pub fn group(doc: Doc) -> Doc {
    Doc::Group(Box::new(doc))
}

const WIDTH: isize = 80;

pub struct Printer {
    pub out: String,
    pub unit: String,
    pub tab_width: usize,
    column: usize,
}

type Work<'a> = (usize, bool, &'a Doc);

impl Printer {
    pub fn new(unit: String, tab_width: usize) -> Self {
        Self { out: String::new(), unit, tab_width, column: 0 }
    }
    pub fn new_line(&mut self, depth: usize) {
        self.out.truncate(self.out.trim_end_matches([' ', '\t']).len());
        self.out.push('\n');
        self.out += &self.unit.repeat(depth);
        self.column = depth * self.tab_width;
    }
    pub fn write(&mut self, text: &str) {
        self.out += text;
        let last = text.rsplit('\n').next().unwrap_or_default().chars().count();
        self.column = if text.contains('\n') { last } else { self.column + last };
    }

    pub fn print(&mut self, depth: usize, doc: &Doc) {
        self.print_before(depth, true, doc, &[]);
    }
    /// `rest` comes after it, the last first.
    fn print_before(&mut self, depth: usize, breaks: bool, doc: &Doc, rest: &[Work]) {
        let mut work: Vec<Work> = vec![(depth, breaks, doc)];
        while let Some((depth, breaks, doc)) = work.pop() {
            match doc {
                Doc::Text(text) => self.write(text),
                Doc::Line if !breaks => self.write(" "),
                Doc::SoftLine if !breaks => {}
                Doc::Line | Doc::SoftLine | Doc::HardLine => self.new_line(depth),
                Doc::All(docs) => work.extend(docs.iter().rev().map(|doc| (depth, breaks, doc))),
                Doc::Indent(doc) => work.push((depth + 1, breaks, doc)),
                Doc::Group(doc) => {
                    let breaks = has_hard_line(doc) || (breaks && !self.fits(depth, doc, &[rest, &work].concat(), false));
                    work.push((depth, breaks, doc));
                }
                Doc::Fill(docs) if !breaks => {
                    work.extend(docs.iter().rev().map(|doc| (depth, false, doc)));
                }
                Doc::Fill(docs) => self.fill(depth, docs, &[rest, &work].concat()),
            }
        }
    }
    fn fill(&mut self, depth: usize, docs: &[Doc], rest: &[Work]) {
        for (at, doc) in docs.iter().enumerate().step_by(2) {
            let fits = self.fits(depth, doc, &[], true);
            let next = docs.get(at + 2);
            let both_fit = next.is_some_and(|next| {
                let start = self.column;
                self.column += 1 + flat_width(doc);
                let fits = fits && self.fits(depth, next, &[], true);
                self.column = start;
                fits
            });
            let line = [(depth, true, &Doc::Line)];
            self.print_before(depth, !fits, doc, if next.is_none() { rest } else { &line });
            if next.is_some() {
                if both_fit { self.write(" ") } else { self.new_line(depth) }
            }
        }
    }
    /// Whether it fits on what is left of the line, with what follows up to the next place to break.
    fn fits(&self, depth: usize, doc: &Doc, rest: &[Work], alone: bool) -> bool {
        let mut left = WIDTH - self.column as isize;
        let mut work: Vec<Work> = vec![(depth, false, doc)];
        let mut rest = rest.iter().rev();
        while left >= 0 {
            let Some((depth, breaks, doc)) = work.pop().or_else(|| if alone { None } else { rest.next().copied() }) else { return true };
            match doc {
                Doc::Text(text) => left -= text.chars().count() as isize,
                Doc::HardLine => return true,
                Doc::Line | Doc::SoftLine if breaks => return true,
                Doc::Line => left -= 1,
                Doc::SoftLine => {}
                Doc::All(docs) | Doc::Fill(docs) => work.extend(docs.iter().rev().map(|doc| (depth, breaks, doc))),
                Doc::Indent(doc) => work.push((depth, breaks, doc)),
                Doc::Group(doc) => work.push((depth, breaks || has_hard_line(doc), doc)),
            }
        }
        false
    }
}

fn flat_width(doc: &Doc) -> usize {
    match doc {
        Doc::Text(text) => text.chars().count(),
        Doc::Line => 1,
        Doc::SoftLine | Doc::HardLine => 0,
        Doc::All(docs) | Doc::Fill(docs) => docs.iter().map(flat_width).sum(),
        Doc::Indent(doc) | Doc::Group(doc) => flat_width(doc),
    }
}
fn has_hard_line(doc: &Doc) -> bool {
    match doc {
        Doc::HardLine => true,
        Doc::Text(_) | Doc::Line | Doc::SoftLine => false,
        Doc::All(docs) | Doc::Fill(docs) => docs.iter().any(has_hard_line),
        Doc::Indent(doc) | Doc::Group(doc) => has_hard_line(doc),
    }
}
