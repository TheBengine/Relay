# Versioning

From 1.0.0 on, Relay uses [semantic versioning](https://semver.org/):
`MAJOR.MINOR.PATCH`.

| Change | Example | When |
| --- | --- | --- |
| Patch | 1.0.0 → 1.0.1 | Bug and security fixes only. |
| Minor | 1.0.1 → 1.1.0 | New features that keep existing profiles, servers and invites working. |
| Major | 1.0.0 → 2.0.0 | A change that breaks compatibility, such as a client that can no longer talk to an older server, or a new generation of the app. 2.0.0 is the release where Relay opens in the new interface; it keeps existing profiles, servers and invites working. |

The version is set in one place: `version` under `[workspace.package]` in the
root `Cargo.toml`. Every crate inherits it, and the installer, the update
metadata, the sign-in screen, Settings, `Relay.exe --build-info` and the
server's health report (`relay-server --health-report`) all read it from there.
`scripts/build-windows-installer.py` refuses an installer whose version differs from the source's `Cargo.toml`.

The date is no longer part of the version. Before 1.0.0, releases were tagged
`v0.10.0-preview.YYYYMMDD.N` and the sign-in screen showed `Relay 0.10.0 · 21 Nov
2026`; now it shows `Relay 1.0.0`.

## Build identifier

Each build still has a 14-digit UTC build identifier (`RELAY_BUILD_SEQUENCE`,
for example `20261208120000`). It is not a version and people don't need to read
it. The updater uses it as rollback protection: an update is accepted only if
its version is the same or higher **and** its build identifier is later than the
installed one. It appears in Settings under build details and as the `Build:`
line in the release notes, which the GitHub release check reads.

## Releasing a version

1. Raise `version` in the root `Cargo.toml` and run `cargo metadata` so
   `Cargo.lock` follows. Commit that on `main`.
   `python scripts/publish-updates.py check-source` in the folder you build from
   says whether it is `main` without other changes. Publishing refuses a program
   built from anything else.
2. Write `docs/releases/<version>.md` (the GitHub release) and
   `docs/releases/<version>-update.txt` (shown in the app, at most 4096 bytes),
   and run `python scripts/generate-notices.py`.
3. Build `relay-iroh.exe` and `relay-network.exe` from the same commit, with
   their notices (`generate-notices.py --helper iroh` and `--helper network`).
   Do not take them from an earlier release unless `git log` shows that
   `iroh-helper` and `network-helper` have not changed since.
4. Build, sign and stage the update as described in
   [publisher-setup.md](publisher-setup.md). The installer is named
   `Relay-<version>-<build identifier>-Setup.exe`.
5. Let a few people try it first; see below.
6. Tag the release `v<version>`, for example `v1.0.1`. A test build that goes
   out ahead of a release may be tagged `v1.1.0-beta.1` or `v1.1.0-rc.1` and
   marked as a prerelease on GitHub. Any other suffix is ignored by the client's
   release check.
7. Publish a full release (not a prerelease) as GitHub's *Latest* release.
   The download links in the README and GUIDE point at
   `releases/latest/download/...`, which GitHub serves only from the newest full
   release.

## Trying a version before everybody gets it

Settings → Updates has the switch **Get new versions early**, off by default.
Relay on those PCs also reads the feed `updates/early/` and takes whichever of
the two is newest. Nobody else reads it. It is signed with the same keys, and if
it is empty or out of date the ordinary updates go on as before.

1. Build the installer once, from `main`, with its final version number.
2. Publish it on GitHub as a **prerelease** tagged `v<version>-beta.1`, and stage
   the feed with `publish-updates.py publish --channel early`.
3. Let it run for a day or two. Found a fault? Fix it on `main`, raise the
   version or build it anew, and start over with `-beta.2`.
4. Publish the same installer, unchanged, with `--channel beta`, the feed
   everybody reads. The script refuses a build that was not tried early. For an
   urgent fix there is `--without-trial`. Those who tried it already have it and
   download nothing.

The feed `beta` got its name before there were trials; every installed Relay
reads it, so it keeps it. Somebody on 2.0.12 or older has no switch yet and
installs the first trial version by hand from its prerelease page. A trial
version cannot be taken back by the updater: to leave it, install the ordinary
version by hand or wait for the next one.

On the `gh-pages` branch the early installer has its own row in
`.github/large-targets.json`. `materialize-targets.py` there must accept paths
under `updates/early/` before the first trial, and the whole site must stay
below 1 GiB, which is about three installers.

## Moving from the 0.10.0 previews

Installed 0.10.0 previews accept 1.0.0 through the signed update feed, because
1.0.0 is numerically higher than 0.10.0 and its build identifier is later
(tested in `crates/relay-updater/src/tests.rs`,
`preview_install_upgrades_to_semantic_version_one`). The previews' GitHub release
check reads a plain `v1.0.0` tag on a full release, but ignores a prerelease
whose tag has no `-preview.` date, so publish 1.0.0 as a full release.

The existing installs follow the beta update channel. Publish 1.0.0 to the beta
channel so they receive it. The stable channel needs an Authenticode-signed
installer; see [stabil-kanal-og-signering.md](stabil-kanal-og-signering.md).
