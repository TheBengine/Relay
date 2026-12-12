# Live calls in Discord

Relay can show your friends on Discord that a call is going on, with the
number of people and an optional link that opens Relay and joins the server.
It is off until a server admin turns it on.

## What it looks like

When the first person joins the shared voice room, one message appears in
the Discord channel you chose:

> 🔴 **Live now on Relay** · Friday games
> 3 people in the call
> [Join in Relay](https://thebengine.github.io/Relay/)

The count is updated at most every 15 seconds. A minute after the room is
empty, the message is deleted. It is sent silently and never mentions anyone.
The text can be English or Danish.

`/relay` (bot only) answers with the same first two lines, or "No call right
now". It never includes the link, because the command reaches everyone in
the Discord server, not only the chosen channel.

## Set it up with a webhook (easiest)

1. In Discord, open the text channel's settings, **Integrations**,
   **Webhooks**, **New Webhook**, then **Copy Webhook URL**.
2. In Relay, open **Server settings**, **Discord**, **Live calls in Discord**.
3. Choose **Webhook**, paste the URL and choose **Save webhook URL**.
4. Pick the shared voice room and a name for the call, then
   **Save changes**.

On a Linux host you can also set `RELAY_DISCORD_WEBHOOK_URL`. A URL saved in
the app wins over it, and **Remove webhook URL** turns both off.

## Set it up with the bot

Use this when you also want `/relay` or a Discord voice channel status.

1. Set up the bot further down the same page: application ID, Discord server
   ID, text channel ID, and the bot token on the host.
2. Choose **Discord bot** under **Live calls in Discord** and save.
3. Install the app again with the link on the page, so it gets View Channel
   and Send Messages (and Manage Channels and Set Voice Channel Status if you
   use the voice channel status).

Optionally enter a Discord voice channel ID. During a call its status then
reads "🔴 Live on Relay · 3 people", and it is cleared afterwards.

## The join link

With **Add a "Join in Relay" link** on, each call gets its own invitation:

- up to 25 people can use it,
- it stops working 30 minutes after the call (at the latest two hours after
  the host last saw the call),
- it is a plain invitation without device verification, so people who join
  this way are trusted on first use, not marked Verified,
- it contains the server address you enter, which must be reachable from the
  internet. A home network, Tailscale or this-PC address is refused, and so
  are private Tailscale shares and the iroh admission token.

Everyone who can read that Discord channel, and Discord itself, can see the
link and join the server while a call is live. If the server allows guests,
they can join with only a nickname.

## What is shared

Only the name of the call, the extra text you write, the number of people
and, if you turn it on, the link. Never names, messages, keys or private
rooms. A room that gets channel rules or becomes private ends the
announcement at once.

## When something goes wrong

The settings page shows what the host is doing. If a message could not be
deleted (for example when Discord was down while the host stopped), the page
says a message may be left in Discord; delete it there by hand. Its link has
already stopped working by then.
