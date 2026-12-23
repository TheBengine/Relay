// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/UnicodeEmojis.ts and EmojiCodepointUtils.ts

//! The emojis of Unicode: their names, their skins, and finding them in text.
//! The table is read when somebody first asks. Places in texts are byte offsets.

// The table has thousands of names and is read during the start; the hashes of `std` took most of that time.
use rustc_hash::FxHashMap as HashMap;
use std::cell::Cell;
use std::rc::Rc;

const TABLE: &str = include_str!("table.txt");
pub const SKIN_TONE_SURROGATES: [&str; 5] = ["🏻", "🏼", "🏽", "🏾", "🏿"];
pub const SPRITES_BASE_PER_ROW: usize = 42;
pub const SPRITES_SKIN_TONE_PER_ROW: usize = 10;

const EYE_IN_SPEECH_BUBBLE_FULLY_QUALIFIED: &str = "\u{1F441}\u{FE0F}\u{200D}\u{1F5E8}\u{FE0F}";
const EYE_IN_SPEECH_BUBBLE: &str = "\u{1F441}\u{200D}\u{1F5E8}";
const HAIR_COMPONENT_NAMES: [(&str, &str); 4] =
    [("\u{1F9B0}", "red_hair"), ("\u{1F9B1}", "curly_hair"), ("\u{1F9B3}", "white_hair"), ("\u{1F9B2}", "bald")];

#[derive(Clone, Debug, PartialEq)]
pub struct UnicodeEmoji {
    pub unique_name: &'static str,
    /// `unique_name`, or the name of the skin.
    pub name: Rc<str>,
    pub names: Rc<[&'static str]>,
    pub display_name: Rc<str>,
    pub keywords: Rc<[&'static str]>,
    pub surrogates: &'static str,
    pub has_skin_tones: bool,
    pub index: usize,
    pub skin_tone_index: Option<usize>,
}

impl UnicodeEmoji {
    /// `:smile: :smiling_face:`.
    pub fn all_names(&self) -> String {
        format!(":{}:", self.names.join(": :"))
    }
}

/// One emoji found in a text. `name` is empty for a flag that does not exist.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmojiMatch {
    pub start: usize,
    pub end: usize,
    pub name: Option<&'static str>,
}

#[derive(Default)]
pub struct UnicodeEmojis {
    categories: Vec<(&'static str, Vec<Rc<UnicodeEmoji>>)>,
    all: Vec<Rc<UnicodeEmoji>>,
    category_of: HashMap<&'static str, &'static str>,
    by_name: HashMap<Rc<str>, Rc<UnicodeEmoji>>,
    /// Without the names that are only somebody's keyword.
    by_shortcode: HashMap<Rc<str>, Rc<UnicodeEmoji>>,
    surrogate_by_name: HashMap<Rc<str>, &'static str>,
    name_by_surrogate: HashMap<Rc<str>, &'static str>,
    name_by_canonical: HashMap<Rc<str>, &'static str>,
    display_by_canonical: HashMap<Rc<str>, Rc<str>>,
    shortcuts: Vec<(&'static str, &'static str)>,
    skin_tone_sprites: usize,
    /// How long, in bytes, an emoji starting with this character can be; the longest first.
    lengths: HashMap<char, Vec<usize>>,
    default_skin_tone: Cell<&'static str>,
}

pub fn unicode_emojis() -> &'static UnicodeEmojis {
    thread_local! {
        static EMOJIS: &'static UnicodeEmojis = Box::leak(Box::new(UnicodeEmojis::read()));
    }
    EMOJIS.with(|emojis| *emojis)
}

fn canonical(surrogate: &str) -> Rc<str> {
    surrogate.replace('\u{FE0F}', "").into()
}

/// `1f44b-1f3fb`: how the picture files are called.
pub fn to_code_points(emoji: &str) -> String {
    let plain = emoji.replace('\u{FE0F}', "");
    let keeps = emoji.contains('\u{200D}') && plain != EYE_IN_SPEECH_BUBBLE;
    let shown = if keeps { emoji } else { &plain };
    shown.chars().map(|c| format!("{:x}", c as u32)).collect::<Vec<_>>().join("-")
}

/// The table is part of the program, so its texts live as long.
fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn list(text: &'static str) -> Rc<[&'static str]> {
    text.split(',').filter(|part| !part.is_empty()).collect()
}

fn is_regional_indicator(c: char) -> bool {
    ('\u{1F1E6}'..='\u{1F1FF}').contains(&c)
}

impl UnicodeEmojis {
    fn read() -> Self {
        let mut this = Self::default();
        let mut lines = TABLE.lines().peekable();
        let mut category = "";
        while let Some(line) = lines.next() {
            if let Some(name) = line.strip_prefix('#').filter(|name| !name.contains('\t')) {
                category = name;
                this.categories.push((name, Vec::new()));
                continue;
            }
            let mut fields = line.split('\t');
            let mut field = || fields.next().unwrap_or_default();
            if let Some(shortcut) = line.strip_prefix('!') {
                if let Some((shortcut, name)) = shortcut.split_once('\t') {
                    this.shortcuts.push((shortcut, name));
                }
                continue;
            }
            let (names, display, surrogates, keywords) = (list(field()), field(), field(), list(field()));
            let mut skins = Vec::new();
            while let Some(skin) = lines.next_if(|line| line.starts_with('>')) {
                let mut fields = skin[1..].split('\t');
                let mut field = || fields.next().unwrap_or_default();
                let (names, shown, surrogates) = (list(field()), field(), field());
                let shown: Rc<str> =
                    if shown.starts_with(": ") { format!("{display}{shown}").into() } else { shown.into() };
                skins.push((names, shown, surrogates));
            }
            this.add(category, names, display, surrogates, keywords, &skins);
        }
        for (index, tone) in SKIN_TONE_SURROGATES.into_iter().enumerate() {
            let name = leak(format!("skin-tone-{}", index + 1));
            this.surrogate_by_name.insert(name.into(), tone);
            this.name_surrogate(tone, name);
        }
        for (hair, name) in HAIR_COMPONENT_NAMES {
            this.name_surrogate(hair, name);
        }
        let keycaps = this.name_by_surrogate.keys().filter(|key| key.contains('\u{20E3}')).map(|key| canonical(key));
        let aliases: Vec<Rc<str>> = keycaps.chain([EYE_IN_SPEECH_BUBBLE_FULLY_QUALIFIED.into()]).collect();
        for alias in aliases {
            if let Some(name) = this.name_by_canonical.get(&canonical(&alias)) {
                this.name_by_surrogate.insert(alias, name);
            }
        }
        this.add_keywords();
        for surrogate in this.name_by_surrogate.keys() {
            if let Some(first) = surrogate.chars().next() {
                let lengths = this.lengths.entry(first).or_default();
                if !lengths.contains(&surrogate.len()) {
                    lengths.push(surrogate.len());
                }
            }
        }
        for lengths in this.lengths.values_mut() {
            lengths.sort_unstable_by(|a, b| b.cmp(a));
        }
        this
    }

    fn name_surrogate(&mut self, surrogate: &'static str, name: &'static str) {
        self.name_by_surrogate.insert(surrogate.into(), name);
        self.name_by_canonical.insert(canonical(surrogate), name);
    }

    fn name_emoji(&mut self, name: &str, emoji: &Rc<UnicodeEmoji>) {
        let name: Rc<str> = name.into();
        self.by_name.insert(name.clone(), emoji.clone());
        self.by_shortcode.insert(name.clone(), emoji.clone());
        self.surrogate_by_name.insert(name, emoji.surrogates);
    }

    fn add(
        &mut self,
        category: &'static str,
        names: Rc<[&'static str]>,
        display: &'static str,
        surrogates: &'static str,
        keywords: Rc<[&'static str]>,
        skins: &[(Rc<[&'static str]>, Rc<str>, &'static str)],
    ) {
        let unique = names.first().copied().unwrap_or_default();
        let has_skin_tones = !skins.is_empty();
        let skin_tone_index = has_skin_tones.then_some(self.skin_tone_sprites);
        self.skin_tone_sprites += usize::from(has_skin_tones);
        let emoji = Rc::new(UnicodeEmoji {
            unique_name: unique,
            name: unique.into(),
            names: names.clone(),
            display_name: display.into(),
            keywords,
            surrogates,
            has_skin_tones,
            index: self.all.len(),
            skin_tone_index,
        });
        self.name_surrogate(surrogates, unique);
        self.display_by_canonical.insert(canonical(surrogates), emoji.display_name.clone());
        for name in names.iter() {
            self.name_emoji(name, &emoji);
        }
        let skin_of = |name: &str, display_name: &Rc<str>, surrogates| {
            let (name, display_name) = (name.into(), display_name.clone());
            Rc::new(UnicodeEmoji { name, display_name, surrogates, ..(*emoji).clone() })
        };
        for (tone, (_, shown, surrogates)) in skins.iter().take(SKIN_TONE_SURROGATES.len()).enumerate() {
            for name in names.iter() {
                let name = leak(format!("{name}::skin-tone-{}", tone + 1));
                self.name_emoji(name, &skin_of(name, shown, surrogates));
                self.name_surrogate(surrogates, name);
            }
        }
        for (index, (names, shown, surrogates)) in skins.iter().enumerate() {
            self.display_by_canonical.insert(canonical(surrogates), shown.clone());
            for name in names.iter() {
                self.name_emoji(name, &skin_of(name, shown, surrogates));
            }
            if index >= SKIN_TONE_SURROGATES.len() {
                self.name_surrogate(surrogates, names.first().copied().unwrap_or_default());
            }
        }
        self.category_of.insert(unique, category);
        if let Some((_, emojis)) = self.categories.last_mut() {
            emojis.push(emoji.clone());
        }
        self.all.push(emoji);
    }

    /// A keyword that only one emoji has names that emoji too.
    fn add_keywords(&mut self) {
        let mut owners: HashMap<&'static str, Option<Rc<UnicodeEmoji>>> = HashMap::default();
        for emoji in &self.all {
            for keyword in emoji.keywords.iter() {
                owners.entry(keyword).and_modify(|owner| *owner = None).or_insert_with(|| Some(emoji.clone()));
            }
        }
        for (keyword, owner) in owners {
            let Some(owner) = owner else { continue };
            if !self.by_name.contains_key(keyword) {
                self.surrogate_by_name.insert(keyword.into(), owner.surrogates);
                self.by_name.insert(keyword.into(), owner);
            }
        }
    }

    pub fn default_skin_tone(&self) -> &'static str {
        self.default_skin_tone.get()
    }

    /// One of [`SKIN_TONE_SURROGATES`], or nothing.
    pub fn set_default_skin_tone(&self, tone: &str) {
        self.default_skin_tone.set(SKIN_TONE_SURROGATES.into_iter().find(|known| *known == tone).unwrap_or_default());
    }

    pub fn categories(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.categories.iter().map(|(name, _)| *name)
    }

    pub fn by_category(&self, category: &str) -> Option<&[Rc<UnicodeEmoji>]> {
        self.categories.iter().find(|(name, _)| *name == category).map(|(_, emojis)| emojis.as_slice())
    }

    pub fn all(&self) -> &[Rc<UnicodeEmoji>] {
        &self.all
    }

    pub fn category_of(&self, emoji: &UnicodeEmoji) -> Option<&'static str> {
        self.category_of.get(emoji.unique_name).copied()
    }

    pub fn category_label(category: &str) -> &str {
        match category {
            "people" => "People",
            "nature" => "Nature",
            "food" => "Food & drink",
            "activity" => "Activities",
            "travel" => "Travel & places",
            "objects" => "Objects",
            "symbols" => "Symbols",
            "flags" => "Flags",
            other => other,
        }
    }

    pub fn base_sprite_count(&self) -> usize {
        self.all.len()
    }

    pub fn skin_tone_sprite_count(&self) -> usize {
        self.skin_tone_sprites
    }

    /// Also by a keyword that no other emoji has.
    pub fn find_by_name(&self, name: &str) -> Option<&Rc<UnicodeEmoji>> {
        self.by_name.get(name)
    }

    pub fn find_by_shortcode_name(&self, name: &str) -> Option<&Rc<UnicodeEmoji>> {
        self.by_shortcode.get(name)
    }

    pub fn find_with_skin_tone(&self, base_name: &str, tone: &str) -> Option<&Rc<UnicodeEmoji>> {
        let tone = self.name_by_surrogate.get(tone)?;
        self.by_name.get(format!("{base_name}::{tone}").as_str())
    }

    pub fn surrogate_for_name(&self, name: &str) -> Option<&'static str> {
        self.surrogate_by_name.get(name).copied()
    }

    /// `:smile:`, `smile` or the emoji itself.
    pub fn normalize_name_to_surrogate(&self, name: &str) -> String {
        let trimmed = name.trim();
        let inner = trimmed.strip_prefix(':').and_then(|rest| rest.strip_suffix(':')).filter(|rest| !rest.is_empty());
        let name = inner.unwrap_or(trimmed);
        if !name.bytes().any(|b| b.is_ascii_graphic()) {
            return trimmed.to_owned();
        }
        self.surrogate_for_name(name).unwrap_or(trimmed).to_owned()
    }

    pub fn surrogate_name(&self, surrogate: &str) -> Option<&'static str> {
        match self.name_by_canonical.get(surrogate) {
            Some(name) => Some(name),
            None => self.name_by_canonical.get(&canonical(surrogate)).copied(),
        }
    }

    pub fn display_name(&self, surrogate: &str) -> Option<Rc<str>> {
        self.display_by_canonical.get(&canonical(surrogate)).cloned()
    }

    /// `:)` to `slight_smile`.
    pub fn shortcut_name(&self, shortcut: &str) -> Option<&'static str> {
        self.shortcuts.iter().find(|(known, _)| *known == shortcut).map(|(_, name)| *name)
    }

    /// The emoticon a text begins with: the first in the table's order, not the longest.
    pub fn emoticon_prefix(&self, text: &str) -> Option<&'static str> {
        self.shortcuts.iter().map(|(shortcut, _)| *shortcut).find(|shortcut| text.starts_with(shortcut))
    }

    /// A shortcode at the very start becomes its emoji.
    pub fn shortcode_text_to_surrogates(&self, text: &str) -> String {
        match shortcode_prefix(text).and_then(|name| Some((name, self.surrogate_for_name(name)?))) {
            Some((name, surrogate)) => format!("{surrogate}{}", &text[name.len() + 2..]),
            None => text.to_owned(),
        }
    }

    pub fn surrogate_text_to_shortcodes(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut done = 0;
        self.scan(text, 0, |start, end| {
            out.push_str(&text[done..start]);
            match self.name_by_surrogate.get(&text[start..end]) {
                Some(name) => out.extend([":", name, ":"]),
                None => out.push_str(&text[start..end]),
            }
            done = end;
        });
        out.push_str(&text[done..]);
        out
    }

    /// Whether `at` stands between the two halves of a flag.
    pub fn is_inside_regional_indicator_pair(text: &str, at: usize) -> bool {
        if !text.get(at..).and_then(|rest| rest.chars().next()).is_some_and(is_regional_indicator) {
            return false;
        }
        text[..at].chars().rev().take_while(|c| is_regional_indicator(*c)).count() % 2 == 1
    }

    /// Every emoji in `text` from `from` on, in order.
    pub fn match_surrogates(&self, text: &str, from: usize) -> Vec<EmojiMatch> {
        let found = |start: usize, end: usize| EmojiMatch { start, end, name: self.surrogate_name(&text[start..end]) };
        const HALF: usize = '\u{1F1E6}'.len_utf8();
        let mut matches = Vec::new();
        let mut from = from;
        if Self::is_inside_regional_indicator_pair(text, from) {
            matches.push(found(from, from + HALF));
            from += HALF;
        }
        self.scan(text, from, |start, end| {
            let emoji = found(start, end);
            let is_pair = end - start == 2 * HALF && text[start..end].chars().all(is_regional_indicator);
            if emoji.name.is_none() && is_pair {
                matches.extend([found(start, start + HALF), found(start + HALF, end)]);
            } else {
                matches.push(emoji);
            }
        });
        matches
    }

    /// The longest emoji at each place; two flag letters always belong together.
    fn scan(&self, text: &str, from: usize, mut found: impl FnMut(usize, usize)) {
        if text.is_ascii() {
            return;
        }
        let mut at = from;
        while let Some(first) = text.get(at..).and_then(|rest| rest.chars().next()) {
            let rest = &text[at..];
            let next = rest[first.len_utf8()..].chars().next();
            if first.is_ascii() && !matches!(next, Some('\u{FE0F}' | '\u{20E3}')) {
                at += 1;
                continue;
            }
            let length = if is_regional_indicator(first) && next.is_some_and(is_regional_indicator) {
                Some(2 * first.len_utf8())
            } else {
                let lengths = self.lengths.get(&first).map_or(&[][..], Vec::as_slice);
                lengths.iter().copied().find(|length| {
                    rest.get(..*length).is_some_and(|candidate| self.name_by_surrogate.contains_key(candidate))
                })
            };
            match length {
                Some(length) => {
                    found(at, at + length);
                    at += length;
                }
                None => at += first.len_utf8(),
            }
        }
    }
}

fn is_js_space(c: char) -> bool {
    c == '\u{FEFF}' || (c.is_whitespace() && c != '\u{85}')
}

/// `EMOJI_SHORTCODE_RE`: the name of the shortcode that `text` begins with.
/// What follows it does not matter.
pub fn shortcode_prefix(text: &str) -> Option<&str> {
    let rest = text.strip_prefix(':')?;
    let end = rest.find(|c: char| c == ':' || is_js_space(c)).filter(|end| *end > 0 && rest[*end..].starts_with(':'))?;
    let tone = rest[end..].strip_prefix("::skin-tone-").map_or(&[][..], str::as_bytes);
    if tone.len() >= 2 && tone[0].is_ascii_digit() && tone[1] == b':' {
        return Some(&rest[..end + "::skin-tone-1".len()]);
    }
    Some(&rest[..end])
}

#[cfg(test)]
mod tests;
