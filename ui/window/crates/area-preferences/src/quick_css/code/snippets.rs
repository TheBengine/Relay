// SPDX-License-Identifier: AGPL-3.0-or-later
// From @codemirror/autocomplete (MIT, Marijn Haverbeke and others)

//! Pieces of CSS with places to fill in: `#{name}`.

use std::ops::Range;

/// The text as it goes in, and its places.
pub fn instantiate(template: &str, base_indent: &str, unit: &str) -> (String, Vec<Range<usize>>) {
    let (mut text, mut fields) = (String::new(), Vec::new());
    for (index, line) in template.split('\n').enumerate() {
        let mut rest = line;
        if index > 0 {
            text.push('\n');
            text += base_indent;
            rest = line.trim_start_matches('\t');
            text += &unit.repeat(line.len() - rest.len());
        }
        while let Some((before, after)) = rest.split_once("#{") {
            let (name, after) = after.split_once('}').unwrap_or((after, ""));
            text += before;
            fields.push(text.len()..text.len() + name.len());
            text += name;
            rest = after;
        }
        text += rest;
    }
    (text, fields)
}

#[cfg(test)]
mod tests {
    use super::instantiate;

    #[test]
    fn places_are_kept() {
        let (text, fields) = instantiate("@media (max-width: #{600px}) {\n\t#{}\n}", "  ", "    ");
        assert_eq!(text, "@media (max-width: 600px) {\n      \n  }");
        assert_eq!(&text[fields[0].clone()], "600px");
        assert_eq!(fields[1], 34..34);
    }
}
