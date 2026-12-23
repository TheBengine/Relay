// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/ComposerAtomicTokenNode.ts and ComposerAtomicPresentation.tsx

use super::composer_custom_emoji_node::ComposerCustomEmojiNode;
use super::composer_mention_node::ComposerMentionNode;
use super::composer_standard_emoji_node::ComposerStandardEmojiNode;
use crate::core::node::Key;
use crate::core::wide::Wide;
use css::ComposerInline as styles;
use view::prelude::*;

/// What mentions and emoji have in common.
#[derive(Clone, Debug)]
pub struct Token {
    pub display: Wide,
    /// Shown as it is sent, as in code.
    pub literal: bool,
    pub spoiler: bool,
}
impl Token {
    pub fn new(display: Wide) -> Self {
        Self { display, literal: false, spoiler: false }
    }
}

pub fn token(node: Key) -> Option<Token> {
    let mention = node.with(|it: &ComposerMentionNode| it.token.clone());
    let custom = || node.with(|it: &ComposerCustomEmojiNode| it.token.clone());
    let standard = || node.with(|it: &ComposerStandardEmojiNode| it.token.clone());
    mention.or_else(custom).or_else(standard)
}

pub fn change_token(node: Key, f: impl FnOnce(&mut Token)) {
    if node.is::<ComposerMentionNode>() {
        node.change(|it: &mut ComposerMentionNode| f(&mut it.token));
    } else if node.is::<ComposerCustomEmojiNode>() {
        node.change(|it: &mut ComposerCustomEmojiNode| f(&mut it.token));
    } else if node.is::<ComposerStandardEmojiNode>() {
        node.change(|it: &mut ComposerStandardEmojiNode| f(&mut it.token));
    }
}

#[component]
pub fn ComposerAtomicPresentation(spoiler: bool, children: Node) -> Node {
    if !spoiler {
        return children;
    }
    jsx! {
        <span className={styles::spoiler} data-flx="lexical.composer.nodes.composer-atomic-presentation.spoiler">
            {children}
        </span>
    }
}
