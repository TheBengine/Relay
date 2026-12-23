// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/CssSpecificity.ts

//! The three numbers that say which of two selectors wins.

pub type Specificity = [u32; 3];

fn add(one: Specificity, other: Specificity) -> Specificity {
    [one[0] + other[0], one[1] + other[1], one[2] + other[2]]
}

/// Where the bracket that opens at `open` closes; brackets in quotes do not count.
fn closing(selector: &[char], open: usize, brackets: (char, char)) -> usize {
    let (mut depth, mut quote, mut at) = (0, None, open);
    while at < selector.len() {
        let c = selector[at];
        match quote {
            Some(_) if c == '\\' => at += 1,
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == brackets.0 => depth += 1,
            None if c == brackets.1 => {
                depth -= 1;
                if depth == 0 {
                    return at;
                }
            }
            None => {}
        }
        at += 1;
    }
    selector.len().saturating_sub(1)
}

fn split_selector_list(selector: &[char]) -> Vec<&[char]> {
    let (mut parts, mut depth, mut quote, mut start, mut at) = (Vec::new(), 0, None, 0, 0);
    while at < selector.len() {
        let c = selector[at];
        match (quote, c) {
            (Some(_), '\\') => at += 1,
            (Some(open), _) if c == open => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            (None, ',') if depth == 0 => {
                parts.push(&selector[start..at]);
                start = at + 1;
            }
            _ => {}
        }
        at += 1;
    }
    parts.push(&selector[start..]);
    parts
}

fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '\\') || c >= '\u{a0}'
}
fn name_end(selector: &[char], start: usize) -> usize {
    let mut at = start;
    while at < selector.len() && is_name(selector[at]) {
        at += if selector[at] == '\\' { 2 } else { 1 };
    }
    at.min(selector.len())
}

fn max_of_list(list: &[char]) -> Specificity {
    split_selector_list(list).into_iter().map(complex).max().unwrap_or_default()
}
/// What stands after ` of `.
fn after_of(argument: &[char]) -> Option<&[char]> {
    let found = argument.windows(4).position(|part| part[0].is_whitespace() && part[1..3] == ['o', 'f'] && part[3].is_whitespace())?;
    Some(&argument[found + 4..])
}

fn complex(selector: &[char]) -> Specificity {
    let mut total = [0, 0, 0];
    let mut at = 0;
    while at < selector.len() {
        match selector[at] {
            '#' => {
                total = add(total, [1, 0, 0]);
                at = name_end(selector, at + 1);
            }
            '.' => {
                total = add(total, [0, 1, 0]);
                at = name_end(selector, at + 1);
            }
            '[' => {
                total = add(total, [0, 1, 0]);
                at = closing(selector, at, ('[', ']')) + 1;
            }
            ':' => {
                let is_element = selector.get(at + 1) == Some(&':');
                let start = at + if is_element { 2 } else { 1 };
                at = name_end(selector, start);
                let name: String = selector[start.min(at)..at].iter().collect::<String>().to_lowercase();
                let mut argument = None;
                if selector.get(at) == Some(&'(') {
                    let close = closing(selector, at, ('(', ')'));
                    argument = Some(&selector[(at + 1).min(close)..close]);
                    at = close + 1;
                }
                let own = match (&*name, argument) {
                    _ if is_element => [0, 0, 1],
                    ("before" | "after" | "first-line" | "first-letter", _) => [0, 0, 1],
                    ("where", _) => [0, 0, 0],
                    ("is" | "not" | "has" | "matches" | "-webkit-any" | "-moz-any", Some(argument)) => max_of_list(argument),
                    ("nth-child" | "nth-last-child", Some(argument)) => {
                        add([0, 1, 0], after_of(argument).map(max_of_list).unwrap_or_default())
                    }
                    _ => [0, 1, 0],
                };
                total = add(total, own);
            }
            c if is_name(c) => {
                total = add(total, [0, 0, 1]);
                at = name_end(selector, at);
            }
            _ => at += 1,
        }
    }
    total
}

/// Of a list, that of the part that has the most.
pub fn selector_specificity(selector: &str) -> Specificity {
    max_of_list(&selector.chars().collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::selector_specificity as of;

    #[test]
    fn as_the_browser_counts() {
        assert_eq!(of("#a .b > c"), [1, 1, 1]);
        assert_eq!(of("a, .b, #c"), [1, 0, 0]);
        assert_eq!(of("a:is(.b, #c)::before"), [1, 0, 2]);
        assert_eq!(of(":where(#a) *"), [0, 0, 0]);
        assert_eq!(of("li:nth-child(2 of .a, b)"), [0, 2, 1]);
        assert_eq!(of("[data-flx=\"a.b]#c\"]:hover"), [0, 2, 0]);
        assert_eq!(of(""), [0, 0, 0]);
    }
}
