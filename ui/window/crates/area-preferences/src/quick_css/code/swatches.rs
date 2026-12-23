// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/CssColorSwatches.ts

//! A small square before each colour, which opens the colour picker.

use super::lines::Swatch;
use super::page::SWATCH_FROM;
use super::tree::{Kind, Tree};
use super::view::Editor;
use super::super::variable_info::{current_variable_value, is_color_variable, supports_color};
use std::cell::RefCell;
use std::collections::HashMap;
use view::prelude::*;

enum Found {
    Color(Swatch),
    /// And nothing in it is one either.
    None,
    LookInside,
}

fn is_named_color(value: &str) -> bool {
    thread_local!(static KNOWN: RefCell<HashMap<String, bool>> = RefCell::default());
    let key = value.to_lowercase();
    if matches!(&*key, "inherit" | "initial" | "unset" | "revert" | "revert-layer" | "currentcolor") {
        return false;
    }
    KNOWN.with_borrow_mut(|known| *known.entry(key.clone()).or_insert_with(|| supports_color(&key)))
}

fn color_at(text: &str, tree: &Tree, index: usize, variables: &mut HashMap<String, String>) -> Found {
    let node = tree.nodes[index];
    let value = tree.text(index, text);
    let is = |color: String, variable| Found::Color(Swatch { from: node.from, to: node.to, color, variable });
    match node.kind {
        Kind::ColorLiteral if supports_color(value) => is(value.to_owned(), None),
        Kind::Comment | Kind::StringLiteral | Kind::ColorLiteral => Found::None,
        Kind::ValueName => {
            let around = tree.up(index).map(|index| tree.kind(index)).find(|kind| matches!(kind, Kind::Declaration | Kind::Block));
            if around == Some(Kind::Declaration) && is_named_color(value) { is(value.to_owned(), None) } else { Found::None }
        }
        Kind::CallExpression => {
            let Some(callee) = tree.child(index, Kind::Callee) else { return Found::LookInside };
            match &*tree.text(callee, text).to_lowercase() {
                "rgb" | "rgba" | "hsl" | "hsla" | "hwb" | "lab" | "lch" | "oklab" | "oklch" => {
                    if supports_color(value) { is(value.to_owned(), None) } else { Found::None }
                }
                "var" => {
                    let name = tree.child(index, Kind::ArgList).and_then(|list| tree.child(list, Kind::VariableName));
                    let name = name.map(|name| tree.text(name, text)).filter(|name| is_color_variable(name));
                    let Some(name) = name else { return Found::LookInside };
                    let color = variables.entry(name.to_owned()).or_insert_with(|| current_variable_value(name)).clone();
                    if color.is_empty() { Found::None } else { is(color, Some(name.to_owned())) }
                }
                _ => Found::LookInside,
            }
        }
        _ => Found::LookInside,
    }
}

pub fn swatches(text: &str, tree: &Tree) -> Vec<Swatch> {
    let mut found = Vec::new();
    let mut variables = HashMap::new();
    let mut skipped = 0;
    for (index, node) in tree.nodes.iter().enumerate().skip(1) {
        if node.from < skipped {
            continue;
        }
        match color_at(text, tree, index, &mut variables) {
            Found::LookInside => {}
            Found::None => skipped = node.to,
            Found::Color(swatch) => {
                skipped = node.to;
                found.push(swatch);
            }
        }
    }
    found
}

impl Editor {
    pub(super) fn open_swatch(&self, button: HtmlElement) {
        let at = button.get_attribute(SWATCH_FROM).and_then(|at| at.parse().ok());
        let Some(from) = at.map(|at| super::buffer::byte_at(&self.buffer.borrow().text, at)) else { return };
        let swatch = self.swatches.borrow().iter().find(|swatch| swatch.from == from).cloned();
        match swatch {
            Some(Swatch { variable: Some(name), .. }) => (self.hooks.open_variable)(&name),
            Some(swatch) => (self.hooks.pick_color)(swatch.from..swatch.to, button),
            None => {}
        }
    }
    pub(super) fn open_color_at_cursor(&self) -> bool {
        let head = self.selection().main().head;
        let swatch = self.swatches.borrow().iter().find(|swatch| swatch.from <= head && head <= swatch.to).cloned();
        let Some(swatch) = swatch else { return false };
        let units = super::buffer::utf16(&self.buffer.borrow().text[..swatch.from]);
        let button = self.content().query_selector(&format!("[{SWATCH_FROM}=\"{units}\"]")).ok().flatten();
        button.map(|button| self.open_swatch(button.unchecked_into())).is_some()
    }
}
