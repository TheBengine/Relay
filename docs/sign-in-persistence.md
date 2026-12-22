# Staying signed in

Relay's shared-account sign-in is remembered by default. The welcome screen,
account settings and Privacy & Safety expose **Stay signed in on this PC**.
It keeps the shared account and subsequent server/Friends logins. Independent
password-only community accounts retain their separate remembered-login choice;
existing explicit choices are preserved.

On Windows the refresh credential is stored in Credential Manager, separately
from community session credentials and preferences. It is bound to the identity
service, desktop client and Relay profile. Passwords and shared-account access tokens are not
saved. Restart requests fresh, signed identity tokens before opening saved
servers. Refresh-token rotation is saved; temporary connection failures retry
without deleting the saved login or opening another sign-in page.

Closing Relay keeps remembered logins. **Sign out of Relay** and the main
**Log Out** action remove both shared-account and known server/Friends logins.
Turning off the saved-login choice removes stored credentials while allowing
the current session to finish. Changing shared accounts discards the previous
account's remembered connections before opening the new account's servers.

## Who stays signed in, and how long

Friends and every community have a login of their own in the vault. They are
reopened at every start and do not need the shared account: when the account
service has ended the account's sign-in, Friends and the communities stay open,
and Relay asks for the account in the browser only when the person joins
another server with it. (Up to 2.0.12 Friends was opened only after the account
had been refreshed, and it was not among the logins reopened at start. When the
account service needed as little as half a second per answer, or had ended the
account's sign-in, the window showed the sign-in screen although every login
was still valid.)

A server login lasts 365 days past its last use, without another limit. It ends
at once on sign out, a new password, "sign out other sessions" or removal.

The window signs in by itself while Relay has an open login, also after its
browser profile was cleared. After **Sign out** it waits for the person.

A vault entry is at most 2560 bytes on Windows. A login that is larger is saved
without the profile texts.

`scripts/test-stay-signed-in.py` runs in CI: it starts the window on the files
Relay 2.0.12 leaves and fails when anybody has to sign in.

## Older builds and short sign-ins

Older builds kept shared-account refresh credentials only in memory. They
cannot be recovered after closing the app. An upgrade therefore needs one
interactive sign-in; previously unsaved server/Friends sessions also need one
fresh approval. Later launches resume the protected saved sessions. A revoked
or expired refresh grant still requires sign-in again.

The November 2 login update rechecks refreshed identities against newly fetched
provider signing keys before rejecting a saved login. A temporary key-discovery
outage keeps the credential and retries the same response. Identity, nonce and
issuer checks still apply; a permanently invalid identity remains rejected.

When a provider grants only a short-lived login, Relay keeps a warning with
that saved session and offers **Renew saved login** in Account settings. Existing
credentials remain readable. Old ordinary grants cannot become offline grants
through refresh alone: an explicit new sign-in must request the long-lived scope.
The Windows credential check exercises two separate client test processes,
using only an isolated profile and a synthetic loopback identity service.
