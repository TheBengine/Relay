# Changes to Fluxer's own files for Relay-only screens

Each change is one small edit marked `// relay-patch: <reason>` in Fluxer's
file, so a Fluxer update can be merged by reapplying this list. The Relay
code they point to lives in `ui/fluxer/relay/`.

| Fluxer file (fluxer_app/src/...) | Change | Why |
|---|---|---|
| `features/user/components/settings_utils/section_registry/SectionRegistryTypes.ts` | Add the `RELAY_USER_TABS` types (`relay_encryption`, `relay_connections`, `relay_storage`, `relay_updates`, `relay_help`) to `UserSettingsTabType` | New user-settings tabs |
| `features/user/components/settings_utils/SettingsConstants.tsx` | Spread `RELAY_USER_TABS` into `ALL_TABS_DESCRIPTORS`, each after its `after` tab | Tab list and icons |
| `features/user/components/settings_utils/SettingsSectionRegistry.ts` | Register the Relay section ids (`relay-e2ee-people`, `relay-e2ee-devices`, `relay-e2ee-backup`, ...) | Settings search and deep links (`RelayScreens.openEncryption`) |
| `features/user/components/settings_utils/DesktopSettingsTabs.ts` | `voice_video: RELAY_REPLACED_USER_TABS.voice_video`; add the `RELAY_USER_TABS` components | Relay's audio runs in Rust |
| `features/user/components/modals/tabs/AccountSecurityTab.tsx`, `PrivacySafetyTab.tsx`, `AdvancedSettingsTab.tsx` | Render `RELAY_USER_TAB_ADDITIONS[tab]` at the end | Relay account, This PC, desktop/about panels |
| `features/user/components/settings_utils/GuildSettingsConstants.ts` | Add `RELAY_GUILD_TABS` types to `GuildSettingsTabType` and descriptors (`adminOnly` → `Permissions.ADMINISTRATOR`) | Hosting, Hosts, Backups, File limits, Chat features, Discord sharing (agreed with the server admin thread: this thread edits the file first) |
| `features/user/components/settings_utils/GuildSettingsTabComponents.ts` | Map the Relay guild tab types to their components | Same |
| Channel permissions tab (server admin thread's patch) | Render `<AccessCheckSection channelId=... />` at the end | R51 |
| Notifications tab, sound section | Hide Fluxer's browser sounds; render `SoundsSection` | R36: Relay plays sounds natively |
| "Add a Server" modal | "Join a community" opens `RelayScreens.openFlow('join')`; "Create my own" opens `openFlow('host_setup')` | R39, R41 |
| Deep-link handler | `relay://` links open `openFlow('join', {link})` | R40 |
| Sign-in screen | "Use a reset or recovery code" opens `openFlow('password_reset')`; the Relay account start page opens `openFlow('relay_account')` | R54, R56 (screens agreed with the friends/DMs thread) |
| `tsconfig.json`, `rspack.config` | Alias `@relay/*` to `../relay/*` and resolve its bare imports from `fluxer_app/node_modules`; add `ui/fluxer/relay` to the lingui catalogue paths | Build |

Hooks other areas call (no Fluxer file change): `RelayScreens.openEncryption`,
`openVerify` (messaging and profile card), `openSoundSetup` and `openSquads`
(voice), `openFlow`.
