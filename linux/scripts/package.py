#!/usr/bin/env python3
"""Put a built Relay for Linux into a package.

  package.py --work WORK --programs FOLDER --electron electron.zip --web web.zip
             --sequence 20261226133000 --output FOLDER

WORK is the source made by assemble.sh; FOLDER holds relay, relay-server,
relay-iroh, relay-network and livekit-server. The result is
relay-linux-amd64.deb (Debian, Ubuntu), relay-linux-x86_64.pkg.tar.zst (Arch,
CachyOS) and relay-linux-x64.tar.gz, each with its SHA256.
"""
import argparse
import hashlib
import io
import re
import shutil
import subprocess
import tarfile
import tempfile
import zipfile
from datetime import datetime
from pathlib import Path

LINUX = Path(__file__).resolve().parents[1]
ELECTRON_SHA256 = "fac4e412c83c71d4fe78c098aba46486db84e76e7511bce28dfe914ee2c737a3"
APP_ID = "3bed570c-afb7-4f36-8a88-8c6f1772d6af"
PROGRAMS = ["relay", "relay-server", "relay-iroh", "relay-network", "livekit-server"]
# https://www.electronjs.org/docs/latest/tutorial/fuses: the program can then
# only be Relay's window, not a general Node.
FUSES = b"dL7pKGdnNz796PbbjQWNKmHXBZaB9tsX"
OFF = [0, 2, 3]  # RunAsNode, NODE_OPTIONS, --inspect
DEPENDS = [
    "libasound2t64 | libasound2", "libatk-bridge2.0-0t64 | libatk-bridge2.0-0", "libatk1.0-0t64 | libatk1.0-0",
    "libatspi2.0-0t64 | libatspi2.0-0", "libcairo2", "libcups2t64 | libcups2", "libdbus-1-3", "libdrm2",
    "libexpat1", "libgbm1", "libglib2.0-0t64 | libglib2.0-0", "libgtk-3-0t64 | libgtk-3-0", "libnspr4", "libnss3",
    "libpango-1.0-0", "libpulse0", "libudev1", "libx11-6", "libxcb1", "libxcomposite1", "libxdamage1", "libxext6",
    "libxfixes3", "libxkbcommon0", "libxrandr2", "xdg-utils",
]
RECOMMENDS = ["gnome-keyring | kwalletmanager", "xdg-desktop-portal", "libpipewire-0.3-0t64 | libpipewire-0.3-0",
              "libayatana-appindicator3-1"]
ARCH_DEPENDS = [
    "alsa-lib", "at-spi2-core", "cairo", "dbus", "expat", "gcc-libs", "glib2", "glibc", "gtk3", "libcups", "libdrm",
    "libpulse", "libx11", "libxcb", "libxcomposite", "libxdamage", "libxext", "libxfixes", "libxkbcommon", "libxrandr",
    "mesa", "nspr", "nss", "pango", "systemd-libs", "xdg-utils",
]
ARCH_OPTIONAL = [
    "kwallet: keeps saved sign-ins (KDE)", "gnome-keyring: keeps saved sign-ins (other desktops)",
    "xdg-desktop-portal: screen sharing and push-to-talk on Wayland", "libpipewire: screen sharing on Wayland",
]


def digest(path: Path) -> str:
    result = hashlib.sha256()
    with path.open("rb") as file:
        while block := file.read(1 << 20):
            result.update(block)
    return result.hexdigest()


def set_fuses(program: Path) -> None:
    data = bytearray(program.read_bytes())
    place = data.find(FUSES)
    if place < 0 or data.find(FUSES, place + 1) >= 0:
        raise SystemExit("Electron's switches were not found")
    start = place + len(FUSES)
    if data[start] != 1:
        raise SystemExit("Electron's switches have a new form")
    count = data[start + 1]
    for fuse in OFF:
        if fuse >= count or data[start + 2 + fuse] not in b"01":
            raise SystemExit(f"Electron has no switch {fuse}")
        data[start + 2 + fuse] = ord("0")
    program.write_bytes(data)


def lay_out(args, app: Path) -> None:
    window = app / "window"
    window.mkdir(parents=True)
    if digest(args.electron) != ELECTRON_SHA256:
        raise SystemExit("This is not the Electron that Relay was tried with")
    with zipfile.ZipFile(args.electron) as archive:
        for item in archive.infolist():
            path = Path(archive.extract(item, window))
            if path.is_file() and item.external_attr >> 16:
                path.chmod(item.external_attr >> 16 & 0o755)
    (window / "electron").rename(window / "relay-window")
    set_fuses(window / "relay-window")
    (window / "resources/default_app.asar").unlink()
    shutil.copytree(LINUX / "window", window / "resources/app")
    for name in PROGRAMS:
        shutil.copyfile(args.programs / name, app / name)
        subprocess.run(["strip", "--strip-unneeded", app / name], check=True)
        (app / name).chmod(0o755)
    subprocess.run(["python3", LINUX / "scripts/web-texts.py", args.web, app / "web.zip"], check=True)
    for name in ["LICENSE", "THIRD_PARTY_NOTICES.txt"]:
        shutil.copyfile(args.work / name, app / name)
    shutil.copytree(args.work / "LICENSES", app / "LICENSES")
    if args.notices:
        for file in args.notices.iterdir():
            shutil.copyfile(file, app / "LICENSES" / file.name)
    shutil.copyfile(LINUX / "package/relay.png", app / "relay.png")


def payload(app: Path) -> str:
    """One checksum over every file, in the order of their names."""
    whole = hashlib.sha256()
    for path in sorted(path for path in app.rglob("*") if path.is_file()):
        whole.update(f"{digest(path)}  {path.relative_to(app).as_posix()}\n".encode())
    return whole.hexdigest()


def member(info: tarfile.TarInfo) -> tarfile.TarInfo:
    info.uid = info.gid = 0
    info.uname = info.gname = "root"
    return info


def arch_package(root: Path, version: str, sequence: str, package: Path) -> None:
    """What makepkg makes: the files, with .PKGINFO in front of them."""
    size = sum(path.stat().st_size for path in root.rglob("*") if path.is_file() and not path.is_symlink())
    built = int(datetime.strptime(sequence + "+0000", "%Y%m%d%H%M%S%z").timestamp())
    lines = ["pkgname = relay", "pkgbase = relay", f"pkgver = {version}.{sequence}-1",
             "pkgdesc = Talk, call and share your screen with friends", "url = https://github.com/TheBengine/Relay",
             f"builddate = {built}", "packager = Relay <https://github.com/TheBengine/Relay>", f"size = {size}",
             "arch = x86_64", "license = AGPL-3.0-or-later"]
    lines += [f"depend = {name}" for name in ARCH_DEPENDS] + [f"optdepend = {name}" for name in ARCH_OPTIONAL]
    information = "".join(line + "\n" for line in lines).encode()
    with package.open("wb") as file:
        pack = subprocess.Popen(["zstd", "-q", "-T0", "-15", "-c"], stdin=subprocess.PIPE, stdout=file)
        with tarfile.open(fileobj=pack.stdin, mode="w|", format=tarfile.GNU_FORMAT) as archive:
            info = tarfile.TarInfo(".PKGINFO")
            info.size, info.mtime, info.mode = len(information), built, 0o644
            archive.addfile(member(info), io.BytesIO(information))
            for name in ["opt", "usr"]:
                archive.add(root / name, arcname=name, filter=member)
        pack.stdin.close()
        if pack.wait() != 0:
            raise SystemExit("zstd could not make the package")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ["work", "programs", "electron", "web", "output"]:
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--notices", type=Path, help="notices of the two network helpers")
    parser.add_argument("--sequence", required=True)
    args = parser.parse_args()
    if not re.fullmatch(r"\d{14}", args.sequence):
        raise SystemExit("--sequence is the time of the build, as 20261226133000")
    cargo = (args.work / "Cargo.toml").read_text(encoding="utf-8")
    version = re.search(r'^version = "([\d.]+)"', cargo, re.M).group(1)
    args.output.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(dir=args.output) as temporary:
        root = Path(temporary) / "root"
        root.mkdir(mode=0o755)
        app = root / "opt/relay"
        lay_out(args, app)
        checksum = payload(app)

        portable = args.output / "relay-linux-x64.tar.gz"
        with tarfile.open(portable, "w:gz", compresslevel=6) as archive:
            archive.add(app, arcname="relay", filter=member)

        # Only the package is an installed Relay: it starts with the PC and
        # opens invitations.
        (app / "relay-installation.ini").write_text(
            f"[Relay]\nAppId={APP_ID}\nVersion={version}\nSequence={args.sequence}\nPayloadSHA256={checksum}\n")
        (app / "window/chrome-sandbox").chmod(0o4755)
        for name in ["relay.desktop", "relay-invitation.desktop"]:
            place = root / "usr/share/applications" / name
            place.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(LINUX / "package" / name, place)
        icon = root / "usr/share/icons/hicolor/256x256/apps/relay.png"
        icon.parent.mkdir(parents=True)
        shutil.copyfile(LINUX / "package/relay.png", icon)
        notices = root / "usr/share/doc/relay/copyright"
        notices.parent.mkdir(parents=True)
        shutil.copyfile(LINUX / "package/copyright", notices)
        command = root / "usr/bin/relay"
        command.parent.mkdir(parents=True)
        command.symlink_to("/opt/relay/relay")

        size = sum(path.stat().st_size for path in root.rglob("*") if path.is_file()) // 1024
        control = root / "DEBIAN/control"
        control.parent.mkdir()
        control.write_text(
            f"Package: relay\nVersion: {version}+{args.sequence}\nArchitecture: amd64\n"
            f"Maintainer: Relay <https://github.com/TheBengine/Relay>\nSection: net\nPriority: optional\n"
            f"Installed-Size: {size}\nDepends: {', '.join(DEPENDS)}\nRecommends: {', '.join(RECOMMENDS)}\n"
            "Homepage: https://github.com/TheBengine/Relay\n"
            "Description: Talk, call and share your screen with friends\n"
            " Relay is a chat and call program for friends. Anyone can host a\n"
            " community on their own PC; messages and calls are encrypted.\n")
        for path in root.rglob("*"):
            if path.is_dir():
                path.chmod(0o755)
            elif not path.is_symlink() and not path.stat().st_mode & 0o111:
                path.chmod(0o644)
        arch = args.output / "relay-linux-x86_64.pkg.tar.zst"
        arch_package(root, version, args.sequence, arch)
        package = args.output / "relay-linux-amd64.deb"
        subprocess.run(["dpkg-deb", "--root-owner-group", "-Zxz", "-z6", "--build", root, package], check=True)
    for file in [package, arch, portable]:
        file.with_name(file.name + ".sha256").write_text(f"{digest(file)}  {file.name}\n")
        print(f"{file}: {file.stat().st_size:,} bytes")


if __name__ == "__main__":
    main()
