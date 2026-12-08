# Relay licensing

Copyright (C) 2026 TheBengine and Relay contributors.

Relay-authored code in this repository is free software: you can redistribute
it and/or modify it under the terms of the
[GNU Affero General Public License](LICENSE) as published by the Free Software
Foundation, either version 3 of the License, or (at your option) any later
version (SPDX: `AGPL-3.0-or-later`). This is the same license Fluxer uses.

Relay is distributed in the hope that it will be useful, but WITHOUT ANY
WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A
PARTICULAR PURPOSE. See the GNU Affero General Public License for more details.

## What this means

- Anyone may use, study, change, share and host Relay, including commercially.
- If you distribute Relay or a changed version (for example an installer or a
  fork), you must provide the complete corresponding source under the AGPL.
- If you run a **changed** Relay server or app and let other people use it over
  a network, you must offer those users the source of your changed version
  (AGPL section 13). Running unmodified Relay only requires pointing people to
  this repository.
- Keep copyright and license notices intact, and mark your changes.

The official source is <https://github.com/TheBengine/Relay>.

## Third-party code and assets

The root license does not replace third-party terms. In particular:

- `vendor/`, including Relay's documented upstream patches, retains its existing
  package licenses, copyright headers, and patch notices.
- Rust, Go, native WebRTC, LiveKit, Opus, fonts, emoji, password-list data and
  other dependencies/assets retain their own licenses and attribution.
- Read [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt), the notices alongside
  assets, and the native license files in `docs/` before redistributing a build.
  MPL-covered components retain their source-availability obligations.

Code adapted from other AGPL-3.0 projects, such as Fluxer, keeps its original
copyright notices and names its source in the file or commit that adds it.

## Earlier licenses

Relay was earlier published under MIT and then under the PolyForm Perimeter
License 1.0.0. Copies received under those terms keep the rights they were
given. The MIT text is preserved in [`LICENSES/MIT.txt`](LICENSES/MIT.txt) for
prior grants and notice generation. From this change on, Relay-authored code is
offered under AGPL-3.0-or-later.

## Contributions

Read [CONTRIBUTING.md](CONTRIBUTING.md) before submitting code. Contributors
retain their copyright and license their contributions under
AGPL-3.0-or-later.

Free use and public source do not by themselves make a build signed. Published
installers may remain unsigned; check each release's actual status.
