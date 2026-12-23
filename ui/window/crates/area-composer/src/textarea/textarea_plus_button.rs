// SPDX-License-Identifier: AGPL-3.0-or-later
// From the part of LexicalChannelTextareaContent.tsx around the button that opens the menu

use super::slash_command_icon::SlashCommandIcon;
use super::textarea_button::TextareaButton;
use base::tr;
use css::TextareaInput as styles;
use icons::{PlusIcon, Weight};
use shared::use_context_menu_hover_state::use_context_menu_hover_state;
use ui::commands::context_menu_commands;
use ui::state::context_menu::{context_menu, ContextMenuConfig, MenuAlign};
use view::prelude::*;

const PLUS_MENU_DOUBLE_CLICK_MS: f64 = 500.0;

#[component]
pub fn TextareaPlusButton(
    disabled: bool,
    /// A slash command is being written: the button takes it away.
    has_slash_command: bool,
    on_clear_slash_command: Callback,
    /// Also what a second, quick press does.
    on_upload_file: Callback,
    menu: Callback<(), Node>,
) -> Node {
    let button = use_ref(|| None::<HtmlElement>);
    let menu_opened_at = use_ref(|| 0.0f64);
    let backdrop_press_handled_at = use_ref(|| 0.0f64);
    let press = use_ref(|| (false, 0.0f64));
    let is_menu_open = use_context_menu_hover_state(button, true);
    let is_open_now = move || {
        let target = rx::untracked(|| context_menu().current()).and_then(|menu| menu.target);
        target.is_some() && target == button.get()
    };
    let close_from_repeat_press = use_latest(move |(at, opened_at): (f64, f64)| {
        context_menu_commands::close();
        if opened_at > 0.0 && (0.0..=PLUS_MENU_DOUBLE_CLICK_MS).contains(&(at - opened_at)) {
            on_upload_file.call(());
        }
    });
    let on_backdrop = use_latest(with!((close_from_repeat_press) move |event: MouseEvent| {
        let Some(button) = button.get().filter(|_| !disabled) else { return false };
        let rect = button.get_bounding_client_rect();
        let (x, y) = (f64::from(event.client_x()), f64::from(event.client_y()));
        if x < rect.left() || x > rect.right() || y < rect.top() || y > rect.bottom() {
            return false;
        }
        let at = event.time_stamp();
        backdrop_press_handled_at.set(at);
        close_from_repeat_press.call((at, menu_opened_at.get()));
        true
    }));
    let on_mouse_down = move |event: MouseEvent| {
        if !has_slash_command {
            let was_open = is_open_now();
            press.set((was_open, menu_opened_at.get()));
            if was_open {
                event.stop_propagation();
            }
        }
    };
    let on_click = move |event: MouseEvent| {
        if has_slash_command {
            on_clear_slash_command.call(());
            return;
        }
        event.prevent_default();
        event.stop_propagation();
        let Some(element) = button.get().filter(|_| !disabled) else { return };
        let at = event.time_stamp();
        let handled_at = backdrop_press_handled_at.get();
        if handled_at > 0.0 && (at - handled_at).abs() < 250.0 {
            backdrop_press_handled_at.set(0.0);
            return;
        }
        let (was_open, opened_at) = press.get();
        press.set((false, 0.0));
        if was_open || is_open_now() {
            let opened_at = if opened_at > 0.0 { opened_at } else { menu_opened_at.get() };
            close_from_repeat_press.call((at, opened_at));
            return;
        }
        let rect = element.get_bounding_client_rect();
        let window = dom::window();
        let point = (rect.left() + window.scroll_x().unwrap_or(0.0), rect.top() + window.scroll_y().unwrap_or(0.0));
        menu_opened_at.set(at);
        backdrop_press_handled_at.set(0.0);
        let config = ContextMenuConfig {
            align: Some(MenuAlign::BottomLeft),
            on_close: Some(Callback::new(move |(): ()| menu_opened_at.set(0.0))),
            on_backdrop_mouse_down: Some(on_backdrop.clone()),
            ..Default::default()
        };
        context_menu_commands::open_for_element(&element, with!((menu) move || menu.call(())), Some(point), config);
    };
    jsx! {
        <TextareaButton
            icon_weight={Weight::Bold}
            icon={if has_slash_command { SlashCommandIcon::ICON } else { PlusIcon::ICON }}
            label={if has_slash_command { tr!("Clear command") } else { tr!("Open menu") }}
            disabled={disabled}
            aria-hidden={disabled.then_some("true")}
            onMouseDown={on_mouse_down}
            onClick={on_click}
            force_hover={!has_slash_command && is_menu_open}
            class_name={is_menu_open.then(|| Str::from(styles::plusButtonAboveBackdrop))}
            button_ref={button}
            data-flx="channel.lexical-channel-textarea-content.plus-button-above-backdrop.clear-slash-command"
        />
    }
}
