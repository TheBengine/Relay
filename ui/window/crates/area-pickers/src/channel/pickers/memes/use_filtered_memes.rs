// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/memes/useFilteredMemes.ts

use super::media_format::{is_of_content_type, ContentType};
use state::expressions::favorite_meme::FavoriteMeme;
use state::memes_picker;
use std::cmp::Reverse;
use std::rc::Rc;

/// How well a text answers the search (`matchSorter` down to CONTAINS); more is better.
fn rank(text: &str, search: &str) -> Option<u8> {
    if text == search {
        return Some(7);
    }
    let (text, search) = (text.to_lowercase(), search.to_lowercase());
    if text == search {
        return Some(6);
    }
    if text.starts_with(&search) {
        return Some(5);
    }
    if text.contains(&format!(" {search}")) {
        return Some(4);
    }
    text.contains(&search).then_some(3)
}

/// The best rank, and in which of name, description, file name and tags; then the text itself decides.
fn best_match<'a>(meme: &'a FavoriteMeme, search: &str) -> Option<(Reverse<u8>, usize, &'a str)> {
    let texts = [Some(&meme.name), meme.alt_text.value(), Some(&meme.filename)];
    let texts = texts.into_iter().enumerate().filter_map(|(at, text)| Some((at, text?)));
    let tags = meme.tags.iter().enumerate().map(|(at, tag)| (at + 3, tag));
    let ranked = texts.chain(tags).filter_map(|(at, text)| Some((Reverse(rank(text, search)?), at, &**text)));
    ranked.min_by_key(|(rank, at, _)| (*rank, *at))
}

pub fn filter_memes(memes: &[Rc<FavoriteMeme>], filter: ContentType, search_term: &str) -> Vec<Rc<FavoriteMeme>> {
    let mut found: Vec<_> = memes.iter().filter(|meme| is_of_content_type(meme, filter)).cloned().collect();
    if search_term.is_empty() {
        return found;
    }
    found.retain(|meme| best_match(meme, search_term).is_some());
    found.sort_by(|a, b| {
        let (Some(a), Some(b)) = (best_match(a, search_term), best_match(b, search_term)) else {
            return std::cmp::Ordering::Equal;
        };
        (a.0, a.1).cmp(&(b.0, b.1)).then_with(|| base::time::compare(a.2, b.2, "", "{}"))
    });
    found.sort_by(|a, b| {
        let rank = |meme| memes_picker().get_usage_rank_for_meme(meme);
        rank(b).total_cmp(&rank(a))
    });
    found
}

#[test]
fn ranks() {
    let ranks = ["cat", "Cat", "catnip", "big cat", "concat", "dog"].map(|text| rank(text, "cat"));
    assert_eq!(ranks, [Some(7), Some(6), Some(5), Some(4), Some(3), None]);
}
