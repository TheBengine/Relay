# Contributing to Relay

Thanks for helping make Relay better. Bug reports, usability feedback, feature
ideas and pull requests are all welcome at
[TheBengine/Relay](https://github.com/TheBengine/Relay).

- [Report a bug](https://github.com/TheBengine/Relay/issues/new?template=bug_report.yml)
- [Suggest a feature](https://github.com/TheBengine/Relay/issues/new?template=feature_request.yml)
- [Report a security problem privately](https://github.com/TheBengine/Relay/security/advisories/new)

Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).

## Report a problem or suggest a feature

Search existing issues first. Describe what you wanted to do, the steps, what
you expected and what happened, your Relay version and your Windows version.
For a call problem, describe both directions and whether voice activity or push
to talk was used. Report measured results with their scope; do not call server
response time microphone-to-speaker latency.

Use disposable accounts and synthetic media where possible. Remove passwords,
tokens, invitations, private keys, recovery codes, account identifiers and private
messages from reports and screenshots. Do not upload a personal profile or raw
database. Report security vulnerabilities privately using [SECURITY.md](SECURITY.md).

## Set up a development build

| Part | Where it builds | How |
| --- | --- | --- |
| Server (`relay-server`) and shared crates | Linux, macOS or Windows | `cargo test -p relay-server` |
| Windows app (`relay-client`) | Windows only | [docs/building.md](docs/building.md) (needs Visual Studio Build Tools and Relay's prepared WebRTC SDK) |
| Always-on server package | Linux with Docker | [docs/operator](docs/operator/README.md) |

CI checks the parts a pull request touches: the server on Linux, the Docker image,
the Windows app, the interface and the network helpers. Everything is checked
again on `main` after the merge. Make sure it passes.

Tips that save time:

- `python3 scripts/changed-parts.py` lists the parts your change touches, and
  `--run` runs their checks on your own machine (Linux).
- While you fix something, build and test only its crate. To try it in the real
  app, build with `--profile fast`: optimised enough for calls and screen
  sharing, and a rebuild takes a fraction of `--release`, which is for releases.
- Maintainers can try any pull request in the real app on Windows without
  building it: `scripts/test-copy.py` turns one fixed test copy into that change.
- Don't run `cargo fmt` over a whole crate. Parts of the repository aren't
  rustfmt-clean and some files use CRLF line endings, so a full format produces a
  huge unrelated diff. Format only the code you changed.
- UI changes should follow [docs/design-rules.md](docs/design-rules.md). Include
  before and after screenshots in the pull request.

## Submit a change

1. Discuss substantial features in an issue before you build them.
2. Keep a pull request focused on one change. Explain the user-visible behavior,
   the checks you ran and any remaining limitations. The pull request template
   lists what to include.
3. The maintainer reviews it and decides what goes into official Relay releases.

### Changes made on a PC or by another assistant

Every release is built from `main`, and the publishing script refuses anything
else. So a change that lies in a folder on a PC, whether you, ChatGPT, Gemini or
another tool made it, has to reach `main` before it can be released:

1. Put it on a branch of its own that starts from the newest `main`, and commit
   everything, new files too. Leave out built programs, logs and profiles.
2. Say in the pull request what it should do, which tool made it, and what was
   tried by hand. If you cannot make a pull request, hand over the folder and
   the version or commit it was made from; without that the change cannot be
   told apart from what has happened on `main` since.
3. It is reviewed and tested like any other change, and merged when CI passes.

Forks are welcome under the AGPL; read [LICENSING.md](LICENSING.md) and
[LICENSE](LICENSE).

By intentionally submitting original code for inclusion in Relay, you agree that
your contribution is licensed under the GNU Affero General Public License,
version 3 or (at your option) any later version (AGPL-3.0-or-later). You retain
your copyright. Submit only work you have authority to license; identify
third-party material and its original terms. Code taken from another AGPL
project, such as Fluxer, must keep its copyright notices and say where it came
from. This is an inbound licensing statement, not a copyright assignment.

Keep existing attribution. Do not add dependencies with incompatible terms or
change security/privacy behavior without describing the impact. Clearly label
generated or AI-assisted contributions and review their correctness and origin.

Do not test against somebody else's live server or capture a person's
microphone, camera or screen without their consent. Report real hardware and
different-network results separately from local or generated tests.
