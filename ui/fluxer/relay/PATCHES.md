# Changes to Fluxer's own files for Relay-only screens

Fluxer's source is not kept in this repository. `scripts/build-web-ui.sh`
fetches it at the commit in `ui/fluxer/UPSTREAM.md`, applies the patches in
`ui/fluxer-patches/` and copies this folder to `fluxer_app/src/relay`, so
Fluxer files import it as `@app/relay/...`. Each changed place is marked
`relay-patch: <reason>`.

Done, in `ui/fluxer-patches/relay_only/001-settings-tabs.patch`: the first six
rows below (settings tab types, tab list, tab components, the extra sections
in Account, Privacy and Advanced). Also done: `002-group-invitations.patch`
(the invitations row in the DM list) and `003-add-community.patch` (the
"Add a Server" row below; the template import button is hidden, agreed with
the server admin thread), `004-guild-tabs.patch` (the two server settings
rows below) and `005-hide-recovery-kit.patch` (the Recovery kit row below).
The other rows are still to be written as patches.

| Fluxer file (fluxer_app/src/...) | Change | Why |
|---|---|---|
| `features/user/components/settings_utils/section_registry/SectionRegistryTypes.ts` | Add the `RELAY_USER_TABS` types (`relay_encryption`, `relay_connections`, `relay_storage`, `relay_updates`, `relay_help`) to `UserSettingsTabType` | New user-settings tabs |
| `features/user/components/settings_utils/SettingsConstants.tsx` | Spread `RELAY_USER_TABS` into `ALL_TABS_DESCRIPTORS`, each after its `after` tab | Tab list and icons |
| `features/user/components/settings_utils/SettingsSectionRegistry.ts` | Register the Relay section ids (`relay-e2ee-people`, `relay-e2ee-devices`, `relay-e2ee-backup`, ...) | Settings search and deep links (`RelayScreens.openEncryption`) |
| `features/user/components/settings_utils/DesktopSettingsTabs.ts` | `voice_video: RELAY_REPLACED_USER_TABS.voice_video`; add the `RELAY_USER_TABS` components | Relay's audio runs in Rust |
| `features/user/components/modals/tabs/AccountSecurityTab.tsx`, `PrivacySafetyTab.tsx`, `AdvancedSettingsTab.tsx` | Render `RELAY_USER_TAB_ADDITIONS[tab]` at the end | Relay account, This PC, desktop/about panels |
| `features/user/components/settings_utils/GuildSettingsConstants.ts` | Add `RELAY_GUILD_TABS` types to `GuildSettingsTabType` and descriptors (`adminOnly` → `Permissions.ADMINISTRATOR`) | Hosting, Hosts, Backups, File limits, Chat features, Discord sharing (agreed with the server admin thread: this thread edits the file first; done, 004) |
| `features/user/components/settings_utils/GuildSettingsTabComponents.ts` | Map the Relay guild tab types to their components | Same |
| `features/user/components/modals/tabs/account_security_tab/AccountTab.tsx` | Hide Fluxer's "Recovery kit" row (`showsRecoveryKit = false`) | Relay's community recovery code is in the account panel and needs confirm-it's-you; agreed with the friends/DMs thread, who leave `/users/@me/recovery-kit` unanswered (done, 005) |
| `features/channel/components/modals/channel_tabs/ChannelPermissionsTab.tsx` | Render `<AccessCheckSection channelId=... />` below the permission editor | R51 (done, 006; the server admin thread adds its own patch to this file on top) |
| `features/user/components/modals/tabs/NotificationsTab.tsx` | In Relay's window render Relay's `SoundsSection` instead of Fluxer's sound section | R36 (done, 008) |
| `features/ui/state/Sound.ts` | In Relay's window a due sound goes to `RelaySounds` (`sounds.play`/`sounds.stop`) instead of Fluxer's files; Fluxer's own checks still decide when | R36: Relay plays sounds natively (done, 007; the voice thread's patch on `SoundUtils.ts` silences the call sounds it plays from call events) |
| "Add a Server" modal (`features/guild/components/modals/add_guild_modal/LandingView.tsx`) | "Join community" opens `RelayScreens.openFlow('join')`; "Create community" opens `openFlow('host_setup')`; template import hidden | R39, R41 (done, 003) |
| `app/AppBootstrap.tsx` | After the first screen is shown, start `RelayStartup` (takes screens Relay asks for, `screens.take`) | R40: a `relay://` link opens the join flow with the link filled in (done, 009; Rust side `relay_only::open_invitation`, called by the window's startup) |
| `features/auth/components/pages/LoginPage.tsx` | `RelayAccountStart` shows every way in at once: browser login, registration, saved server logins, and without an account an invitation (`join`), a server on this PC (`host_setup`) and signing in to a server. Account entry opens Friends once available. | 010 |
| `features/user/components/settings_utils/SettingsConstants.tsx`, `SettingsSearchIndex.ts` | Fluxer tabs in `RELAY_HIDDEN_USER_TABS` are hidden in the sidebar and in settings search: "Connections" (`linked_accounts`, Fluxer cloud account links; Relay's own connections are the Network tab) | Done, 011 (applies after 001) |
| `features/ui/action_menu/items/ChannelMenuData.tsx` | Channel menu "Copy invitation to this channel" opens `RelayScreens.openFlow('invite', {guild_id, channel_id})`; the link (version 6, `ch`) opens that channel after joining | Done, 012 |
| `features/app/components/layout/UserArea.tsx` | `RelayRouteSign` above the person's name: direct, through iroh's relay or through Relay's station, and the round trip | Done, 017; words from Rust (`connection_path::sign`) |
| (build script) | Run `lingui extract --locale en-US` before `codegen`, so the Relay screens' English text is in the source catalogue (asked of the foundation) | Build |

Hooks other areas call (no Fluxer file change): `RelayScreens.openEncryption`,
`openVerify` (messaging and profile card), `openSoundSetup` and `openSquads`
(voice), `openFlow`.
