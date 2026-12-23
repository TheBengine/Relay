// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/markdown/MarkdownParseCache.ts

use base::text::utf16_len;
use markdown_ast::{flags_for, Lru, MarkdownContext, Node};
use std::cell::RefCell;
use std::rc::Rc;

const CAPACITY: usize = 2048;
const MAX_CHARACTERS: usize = 2_000_000;
/// What the key has besides the text: the number of the context and a zero.
const KEY_EXTRA: usize = 2;

type Key = (MarkdownContext, Rc<str>);

#[derive(Default)]
struct ParseCache {
    parsed: Lru<Key, Rc<Vec<Node>>>,
    characters: usize,
}

thread_local! {
    static CACHE: RefCell<ParseCache> = RefCell::default();
}

fn weight(content: &str) -> usize {
    utf16_len(content) + KEY_EXTRA
}

impl ParseCache {
    fn keep(&mut self, key: Key, nodes: Rc<Vec<Node>>) {
        let weight_of_new = weight(&key.1);
        if weight_of_new > MAX_CHARACTERS {
            return;
        }
        while self.parsed.len() >= CAPACITY || self.characters + weight_of_new > MAX_CHARACTERS {
            let Some(((_, oldest), _)) = self.parsed.pop_oldest() else { break };
            self.characters -= weight(&oldest);
        }
        self.parsed.set(key, nodes);
        self.characters += weight_of_new;
    }
}

pub fn parse_markdown_content(content: &str, context: MarkdownContext) -> Rc<Vec<Node>> {
    let key: Key = (context, content.into());
    if let Some(nodes) = CACHE.with(|cache| cache.borrow_mut().parsed.get(&key).cloned()) {
        return nodes;
    }
    let nodes = Rc::new(markdown_ast::parse(content, flags_for(context)));
    CACHE.with(|cache| cache.borrow_mut().keep(key, nodes.clone()));
    nodes
}

/// When the person signs out.
pub fn clear() {
    CACHE.with(|cache| *cache.borrow_mut() = ParseCache::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_within_its_limits() {
        clear();
        let first = parse_markdown_content("**a**", MarkdownContext::StandardWithJumbo);
        assert!(Rc::ptr_eq(&first, &parse_markdown_content("**a**", MarkdownContext::StandardWithJumbo)));
        assert!(!Rc::ptr_eq(&first, &parse_markdown_content("**a**", MarkdownContext::RestrictedInlineReply)));
        for n in 0..CAPACITY {
            parse_markdown_content(&format!("{n}"), MarkdownContext::StandardWithJumbo);
        }
        CACHE.with(|cache| {
            let cache = cache.borrow();
            assert_eq!(cache.parsed.len(), CAPACITY);
            assert_eq!(cache.characters, (0..CAPACITY).map(|n| format!("{n}").len() + KEY_EXTRA).sum::<usize>());
        });
        clear();
    }
}
