# Push notifications: plan (not built yet)

Relay's Windows app already shows native notifications and a tray badge while
it runs (`notifications.rs`, `message_alerts.rs`, `tray.rs`). What is missing is
a way to reach someone whose app is **closed**. That only matters once Relay has
a phone or browser client, so this note records the design to use then.

## The problem for self-hosted servers

Phones only accept pushes through Apple (APNs) and Google (FCM). Those services
require a secret that belongs to whoever publishes the app. A community host
running on a friend's PC or a VPS will never have Relay's APNs/FCM secrets, so
it cannot talk to APNs or FCM itself.

Fluxer's answer, worth borrowing as an idea (we write our own code; Fluxer is
AGPL), is a **push relay**: one small service run by the app publisher that
holds the APNs/FCM secrets. Self-hosted servers send an envelope to the relay,
and the relay forwards it to Apple or Google. Browsers are simpler: Web Push
(VAPID) needs no publisher secret, so a host can send those directly.

## Proposed design for Relay

1. **Device registration.** A phone or browser client registers its push token
   with the community server it belongs to. The server stores it per device and
   deletes it on logout and device revocation.
2. **What gets sent.** Protected (E2EE) communities must not leak content to
   Apple, Google or the relay. The push carries only an opaque "wake up" with
   a server id and a counter. The client wakes, fetches and decrypts locally,
   then shows the notification itself. Open communities may include a preview
   if the member allows it.
3. **Relay service.** A tiny stateless Rust service run by TheBengine, holding
   the APNs/FCM keys. It accepts signed envelopes from community servers,
   enforces per-server rate limits, and forwards. It stores nothing.
4. **Web Push.** Hosts send Web Push directly with their own VAPID key; no relay.
5. **Policy reuse.** Today the app's `NotificationPolicy` (mentions, DMs,
   muted channels, mute-until) is applied on the PC. For push, members' choices
   need a copy on the server so muted channels never wake a phone.

## Order of work

Build this together with the first non-Windows client. Web Push first (works
for a browser client with no publisher infrastructure), then the relay for
Android/iOS.
