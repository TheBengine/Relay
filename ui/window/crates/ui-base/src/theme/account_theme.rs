// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/state/AccountTheme.ts

use crate::utils::json;
use host::storage::{app, keys};
use view::prelude::*;

/// `ThemeTypes`
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub enum ThemeType {
    #[default]
    Dark,
    DarkLegacy,
    Coal,
    Light,
    /// Dark or light, as the computer is set.
    System,
}

impl ThemeType {
    pub const ALL: [Self; 5] = [Self::Dark, Self::DarkLegacy, Self::Coal, Self::Light, Self::System];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::DarkLegacy => "dark_legacy",
            Self::Coal => "coal",
            Self::Light => "light",
            Self::System => "system",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|theme| theme.as_str() == name)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct AccountThemeSnapshot {
    pub sync_across_devices: bool,
    pub local_theme: ThemeType,
    pub server_theme: ThemeType,
}

impl Default for AccountThemeSnapshot {
    fn default() -> Self {
        Self { sync_across_devices: true, local_theme: ThemeType::Dark, server_theme: ThemeType::Dark }
    }
}

impl AccountThemeSnapshot {
    pub fn parse(raw: &str) -> Option<Self> {
        let value = json::parse(raw).filter(json::is_record)?;
        let theme = |name| json::text_field(&value, name).and_then(|name| ThemeType::from_name(&name)).unwrap_or_default();
        Some(Self {
            sync_across_devices: json::bool_field(&value, "syncAcrossDevices").unwrap_or(true),
            local_theme: theme("localTheme"),
            server_theme: theme("serverTheme"),
        })
    }
    pub fn text(&self) -> String {
        format!(
            r#"{{"syncAcrossDevices":{},"localTheme":"{}","serverTheme":"{}"}}"#,
            self.sync_across_devices,
            self.local_theme.as_str(),
            self.server_theme.as_str()
        )
    }
}

fn stored() -> AccountThemeSnapshot {
    app().get(keys::ACCOUNT_THEME).and_then(|raw| AccountThemeSnapshot::parse(&raw)).unwrap_or_default()
}

rx::store! {
    /// The theme the account chose, for all its devices or for this one.
    pub fn account_theme() -> AccountTheme = AccountTheme(Obs::new(stored()));
}

pub struct AccountTheme(Obs<AccountThemeSnapshot>);

impl AccountTheme {
    pub fn sync_across_devices(&self) -> bool {
        self.0.get().sync_across_devices
    }
    pub fn local_theme(&self) -> ThemeType {
        self.0.get().local_theme
    }
    pub fn server_theme(&self) -> ThemeType {
        self.0.get().server_theme
    }
    pub fn theme_preference(&self) -> ThemeType {
        let own = self.0.get();
        if own.sync_across_devices { own.server_theme } else { own.local_theme }
    }

    pub fn load(&self) {
        self.0.set(stored());
    }
    pub fn set_theme(&self, theme: ThemeType) {
        self.change(|own| {
            if own.sync_across_devices {
                own.server_theme = theme;
            } else {
                own.local_theme = theme;
            }
        });
    }
    pub fn set_sync_across_devices(&self, sync: bool) {
        if sync == self.0.get_untracked().sync_across_devices {
            return;
        }
        self.change(|own| {
            if !sync {
                own.local_theme = own.server_theme;
            }
            own.sync_across_devices = sync;
        });
    }
    /// For the owner of the account's settings: what the server says. A name it does not know counts as dark.
    pub fn update_server_theme(&self, theme: Option<&str>) {
        let theme = theme.and_then(ThemeType::from_name).unwrap_or_default();
        self.change(|own| own.server_theme = theme);
    }

    fn change(&self, change: impl FnOnce(&mut AccountThemeSnapshot)) {
        let mut own = self.0.get_untracked();
        change(&mut own);
        self.0.set(own);
        app().set(keys::ACCOUNT_THEME, own.text());
    }
}
