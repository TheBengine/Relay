// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/fonts/ScriptFontLoader.ts

//! The fonts for Chinese, Japanese and Korean are large, so the page only asks for their style files when
//! a text needs them. (Those for Arabic, Hebrew, Thai and the like are in the window's one style file already.)

use super::use_theme_css_variables::head;
use std::cell::RefCell;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Script {
    NonLatin,
    Jp,
    Sc,
    Tc,
    Kr,
}

impl Script {
    /// The file of the present window with the font "Fluxer Sans JP" and so on. The names
    /// change with the pinned client; `run/look.mjs` (`fonts`) says when.
    const fn file(self) -> &'static str {
        match self {
            Self::NonLatin => "/assets/523c53f22b5e4503.css",
            Self::Jp => "/assets/6ae1020494ac24d5.css",
            Self::Sc => "/assets/96a06aa98a274c66.css",
            Self::Tc => "/assets/40e3666f2d52bfe5.css",
            Self::Kr => "/assets/d956ee918b712bdc.css",
        }
    }
}

thread_local! {
    static REQUESTED: RefCell<Vec<Script>> = const { RefCell::new(Vec::new()) };
}

fn request(script: Script) {
    let new = REQUESTED.with_borrow_mut(|requested| {
        let new = !requested.contains(&script);
        if new {
            requested.push(script);
        }
        new
    });
    if !new {
        return;
    }
    let Ok(link) = dom::document().create_element("link") else { return };
    for (name, value) in [("rel", "stylesheet"), ("crossorigin", "anonymous"), ("href", script.file())] {
        let _ = link.set_attribute(name, value);
    }
    if let Some(head) = head() {
        let _ = head.append_child(&link);
    }
}

/// The faces for `non-latin` (Arabic, Hebrew, Thai and others), `sc`, `tc`, `jp` or `kr`, each once.
/// For whoever finds the script of a text itself.
pub fn load_script_faces(name: &str) {
    match name {
        "non-latin" => request(Script::NonLatin),
        "sc" => request(Script::Sc),
        "tc" => request(Script::Tc),
        "jp" => request(Script::Jp),
        "kr" => request(Script::Kr),
        _ => {}
    }
}

