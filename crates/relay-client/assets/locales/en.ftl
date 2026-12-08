# Relay interface text, English (the source language).
# Fluent syntax: https://projectfluent.org. Keep keys in step with da.ftl;
# `cargo test i18n` checks both catalogs and the keys the code uses.

## Settings navigation
settings-nav-account = My account
settings-nav-profiles = Profiles
settings-nav-friends = Friends & status
settings-nav-events = Events
settings-nav-inbox = Inbox
settings-nav-encryption = Encryption
settings-nav-privacy = Privacy & safety
settings-nav-connections = Connections
settings-nav-voice-video = Voice & video
settings-nav-appearance = Appearance
settings-nav-accessibility = Accessibility
settings-nav-notifications = Notifications
settings-nav-sounds = Sounds
settings-nav-keybinds = Keybinds
settings-nav-advanced = Advanced
settings-nav-server = Server settings
settings-nav-help = Help
settings-nav-language = Language
settings-nav-streamer = Streamer mode
settings-search = Search settings
settings-back-to-user = User settings
settings-group-user = USER SETTINGS
settings-group-app = APP SETTINGS
settings-group-community = COMMUNITY
settings-log-out = Log out
settings-tagline = Free · Self-hosted · Native
settings-close = Close settings · Esc

## Server rail and tray
rail-direct-messages = Direct messages
tray-open = Open Relay
tray-quit = Quit Relay

## Message box
composer-hint = Message { $target }
composer-add-file = Select a file to review
composer-create-poll = Create poll
composer-mention = Mention someone
composer-formatting = Text formatting
composer-gifs-menu = GIF favorites & recent files
composer-gifs-tooltip = GIF favorites and recent files
composer-stickers = Stickers
composer-emoji = Emoji
composer-plus-tooltip = Add files, polls, mentions and expressions
composer-sending = Sending message…
composer-send = Send · Enter (Shift+Enter for a new line)

## Settings pages: appearance, accessibility, notifications
appearance-title = Appearance
appearance-intro = Make Relay feel like home.
appearance-theme = Theme
appearance-theme-body = Choose the background and contrast you prefer.
theme-dark = Dark
theme-onyx = Onyx
theme-ash = Ash
theme-light = Light
theme-system = System
theme-system-tooltip = Sync with your computer's light or dark theme
appearance-display = Message display
appearance-display-body = Choose how much room conversations use.
density-cozy = Cozy
density-cozy-body = Show avatars and comfortable message groups.
density-compact = Compact
density-compact-body = Fit more messages into less space.
font-scale = Chat font scaling
font-scale-body = Change text size independently of interface zoom.
message-spacing = Space between message groups
message-spacing-body = Leave more or less room between groups.
zoom-level = Zoom level
zoom-level-body = Scale the whole interface, including sidebars and controls.
appearance-preview = Preview
appearance-preview-body = These preferences also apply to your conversations.
preview-time = Today at 8:00 PM
preview-message-one = Hey! Ready to jump into voice?
preview-message-two = Absolutely. See you in the Lounge.
chatbox-heading = Chat box
chatbox-body = Choose the help you see while writing.
emoji-convert = Convert :names: to emoji
emoji-convert-body = Turn names such as :sob: and server emoji names into emoji when sending or saving an edit.
emoji-suggest = Show emoji suggestions
emoji-suggest-body = Show choices while typing :names. Tab or Enter inserts the selected choice.
mention-suggest = Show mention suggestions
mention-suggest-body = Show people while typing @names. Tab or Enter inserts the selected person.
send-button = Show send button
send-button-body = Enter still sends a message. Shift+Enter starts a new line.
a11y-heading = Accessibility
a11y-body = Make text and motion comfortable for you.
reduced-motion = Enable reduced motion
reduced-motion-body = Pause GIF animations and profile effects throughout Relay.
gif-autoplay = Automatically play GIFs
gif-autoplay-body = Animate GIFs in messages and expanded previews. Reduced motion takes priority.
text-size = Text size
text-size-body = Increase text size without enlarging every control.
keyboard-nav = Keyboard navigation
keyboard-nav-body = Use Tab and Shift+Tab to move between controls. Press Space or Enter to activate focused controls.
view-keybinds = View keybinds
notif-title = Notifications
notif-intro = Choose what gets your attention.
notif-desktop = Enable desktop notifications
notif-desktop-body = Show notifications for messages arriving while Relay is in the background.
notif-mentions = Only mentions and direct messages
notif-mentions-body = Keep notifications focused on messages for you.
notif-previews = Show message previews
notif-previews-body = Include message text in Windows notifications. Anyone who can see those notifications can read the preview; leave this off for private notifications.
notif-sounds = Sounds
notif-sounds-body = Customize message, call and voice channel sounds together.
notif-customize-sounds = Customize sounds

## Language and spellcheck
spell-no-suggestions = No suggestions
spell-add-word = Add “{ $word }” to dictionary
spell-ignore-word = Ignore until Relay closes
spell-heading = Spellcheck
spell-body = Relay underlines misspelt words in the message box using the dictionaries in Windows. Right-click a word for suggestions.
spell-enable = Check spelling while I type
spell-enable-body = Mentions, emoji names, links and code are never marked.
spell-none-installed = Windows has no spelling dictionaries installed. Add a language under Windows Settings › Time & language › Language & region.
spell-automatic = Choose languages automatically
spell-automatic-body = Uses Relay's language, your Windows region and English: { $languages }. A word is marked only when every language rejects it.
spell-pick-languages = Check with these languages
spell-more-languages = More languages come from Windows Settings › Time & language › Language & region. Restart Relay after adding one.
language-page-title = Language
language-page-intro = Choose the language Relay speaks and the languages it checks your spelling in.
language-ui-heading = App language
language-ui-body = Changes take effect immediately.
language-system = Same as Windows
language-system-english = Windows is set to a language Relay shows in English.
language-system-danish = Windows is set to Danish, so Relay is in Danish.
language-partial-note = Translation has started with the main screens and settings. Text that is not translated yet is shown in English.

## Streamer mode
streamer-hidden = Hidden in streamer mode
streamer-address-hidden = The address is hidden while streamer mode is on. Copy invitation still works.
streamer-rail-badge = LIVE
streamer-rail-tooltip = Streamer mode is on. Click to change it.
streamer-rail-tooltip-auto = Streamer mode is on because { $program } is running. Click to change it.
streamer-page-title = Streamer mode
streamer-page-intro = Hide personal details while you stream or share your screen.
streamer-mode-off = Off
streamer-mode-off-body = Show everything as usual.
streamer-mode-on = On
streamer-mode-on-body = Hide the details below until you turn it off.
streamer-mode-auto = Automatic
streamer-mode-auto-body = Turn on while OBS, Streamlabs, XSplit, Twitch Studio, Meld, PRISM Live or vMix is running. Relay checks every few seconds and keeps no list of your programs.
streamer-status-detected = On now: { $program } is running.
streamer-status-waiting = Off now: no streaming program is running.
streamer-hide-heading = What to hide
streamer-hide-body = A red LIVE marker in the server list shows when streamer mode is on.
streamer-hide-addresses = Hide server addresses and invitations
streamer-hide-addresses-body = Server addresses can reveal where you or your friends live. Copying an invitation still works.
streamer-hide-notifications = Hide names and text in notifications
streamer-hide-notifications-body = Windows notifications say only that a message or call arrived.

## Taskbar badge
badge-setting = Show unread count on the taskbar
badge-setting-body = A red badge on Relay's taskbar button counts unread messages in all your communities.
badge-one-unread = 1 unread message
badge-unread = { $count } unread messages
