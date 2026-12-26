//! What Linux itself knows: drives, processes, network addresses.

use std::{
    collections::BTreeSet,
    ffi::CString,
    net::IpAddr,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::{mpsc, OnceLock},
};

use crate::data_location::{DriveInfo, DriveKind};

/// Starts a program that ends when Relay ends, however that happens.
pub(crate) fn spawn_tied(command: Command) -> std::io::Result<Child> {
    // The system ends the program with the thread that started it, so one
    // thread that stays for as long as Relay does starts them all.
    type Order = (Command, mpsc::Sender<std::io::Result<Child>>);
    static ORDERS: OnceLock<mpsc::Sender<Order>> = OnceLock::new();
    let orders = ORDERS.get_or_init(|| {
        let (orders, received) = mpsc::channel::<Order>();
        let _ = std::thread::Builder::new().name("relay-helpers".into()).spawn(move || {
            for (mut command, answer) in received {
                let _ = answer.send(tied(&mut command));
            }
        });
        orders
    });
    let gone = || std::io::Error::other("no helper can be started");
    let (answer, answered) = mpsc::channel();
    orders.send((command, answer)).map_err(|_| gone())?;
    answered.recv().map_err(|_| gone())?
}

fn tied(command: &mut Command) -> std::io::Result<Child> {
    use std::os::unix::process::CommandExt;
    let relay = std::process::id();
    // SAFETY: these calls are allowed between fork and exec.
    unsafe {
        command.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::getppid() as u32 != relay {
                return Err(std::io::Error::from_raw_os_error(libc::ESRCH));
            }
            Ok(())
        });
    }
    command.spawn()
}

/// The nearest folder that exists; free space and drives are asked of that.
fn existing(path: &Path) -> Option<&Path> {
    path.ancestors().find(|path| path.exists())
}

pub(crate) fn free_bytes(path: &Path) -> Option<u64> {
    let path = CString::new(existing(path)?.as_os_str().as_bytes()).ok()?;
    // SAFETY: plain numbers, filled by the call.
    let mut found: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: a path that ends with zero and one valid out-parameter.
    (unsafe { libc::statvfs(path.as_ptr(), &mut found) } == 0).then(|| found.f_bavail * found.f_frsize)
}

/// The mount a path is on, and its file system.
fn mount(path: &Path) -> Option<(PathBuf, String)> {
    let path = existing(path)?.canonicalize().ok()?;
    let table = std::fs::read_to_string("/proc/self/mountinfo").ok()?;
    find_mount(&table, &path)
}

fn find_mount(table: &str, path: &Path) -> Option<(PathBuf, String)> {
    table
        .lines()
        .filter_map(|line| {
            let (place, rest) = line.split_once(" - ")?;
            let place = place.split(' ').nth(4)?;
            let place = place.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\");
            Some((PathBuf::from(place), rest.split(' ').next()?.to_owned()))
        })
        .filter(|(place, _)| path.starts_with(place))
        // Of two on the same place the later one covers the earlier.
        .max_by_key(|(place, _)| place.components().count())
}

pub(crate) fn mount_of(path: &Path) -> PathBuf {
    mount(path).map_or_else(|| "/".into(), |(place, _)| place)
}

pub(crate) fn drive(path: &Path) -> DriveInfo {
    let Some((place, file_system)) = mount(path) else {
        return DriveInfo { kind: DriveKind::Missing, file_system: String::new(), free_bytes: 0 };
    };
    let kind = match file_system.as_str() {
        "nfs" | "nfs4" | "cifs" | "smb3" | "9p" | "ceph" | "afs" | "fuse.sshfs" | "fuse.rclone" | "fuse.gvfsd-fuse" => {
            DriveKind::Network
        }
        "tmpfs" | "ramfs" | "iso9660" | "udf" | "squashfs" | "proc" | "sysfs" | "devtmpfs" => DriveKind::Unsuitable,
        _ if place.starts_with("/media") || place.starts_with("/run/media") => DriveKind::Removable,
        _ => DriveKind::Fixed,
    };
    DriveInfo { kind, file_system, free_bytes: free_bytes(path).unwrap_or(0) }
}

/// The names of the programs this person is running, as the list of games
/// writes them. A Windows game in Wine or Proton names its .exe itself.
pub(crate) fn running_names() -> Vec<String> {
    use std::os::unix::fs::MetadataExt;
    let mut names = BTreeSet::new();
    for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        if !entry.file_name().as_bytes().first().is_some_and(u8::is_ascii_digit) {
            continue;
        }
        let folder = entry.path();
        if !entry.metadata().is_ok_and(|found| found.uid() == super::user()) {
            continue;
        }
        if let Ok(exe) = std::fs::read_link(folder.join("exe")) {
            if let Some(name) = exe.file_name() {
                names.insert(format!("{}.exe", name.to_string_lossy()));
            }
        }
        let line = std::fs::read(folder.join("cmdline")).unwrap_or_default();
        let first = String::from_utf8_lossy(line.split(|byte| *byte == 0).next().unwrap_or_default()).into_owned();
        if let Some(name) = first.rsplit(['\\', '/']).next().filter(|name| name.to_ascii_lowercase().ends_with(".exe")) {
            names.insert(name.to_owned());
        }
    }
    names.into_iter().collect()
}

/// This PC's own addresses with the size of the network each is on.
pub(crate) fn subnets() -> Vec<(IpAddr, u8)> {
    let mut found = Vec::new();
    let mut first: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: the call makes a list that is walked once and then given back.
    unsafe {
        if libc::getifaddrs(&mut first) != 0 {
            return found;
        }
        let mut next = first;
        while let Some(one) = next.as_ref() {
            next = one.ifa_next;
            if one.ifa_flags & libc::IFF_UP as u32 == 0 || one.ifa_addr.is_null() || one.ifa_netmask.is_null() {
                continue;
            }
            match i32::from((*one.ifa_addr).sa_family) {
                libc::AF_INET => {
                    let address = (*one.ifa_addr.cast::<libc::sockaddr_in>()).sin_addr.s_addr;
                    let mask = (*one.ifa_netmask.cast::<libc::sockaddr_in>()).sin_addr.s_addr;
                    found.push((IpAddr::from(address.to_ne_bytes()), mask.count_ones() as u8));
                }
                libc::AF_INET6 => {
                    let address = (*one.ifa_addr.cast::<libc::sockaddr_in6>()).sin6_addr.s6_addr;
                    let mask = (*one.ifa_netmask.cast::<libc::sockaddr_in6>()).sin6_addr.s6_addr;
                    found.push((IpAddr::from(address), u128::from_ne_bytes(mask).count_ones() as u8));
                }
                _ => {}
            }
        }
        libc::freeifaddrs(first);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_belongs_to_its_nearest_mount() {
        let table = "1 0 8:1 / / rw - ext4 /dev/a rw\n2 1 0:5 / /home/a\\040b rw - nfs4 server rw\n";
        assert_eq!(find_mount(table, Path::new("/home/c")), Some(("/".into(), "ext4".into())));
        assert_eq!(find_mount(table, Path::new("/home/a b/x")), Some(("/home/a b".into(), "nfs4".into())));
    }

    #[test]
    fn this_pc_has_itself_as_an_address() {
        assert!(subnets().contains(&(IpAddr::from([127, 0, 0, 1]), 8)));
    }

    #[test]
    fn a_tied_helper_starts_from_a_thread_that_ends() {
        let mut command = Command::new("sleep");
        command.arg("5");
        let mut child = std::thread::spawn(|| spawn_tied(command).unwrap()).join().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(child.try_wait().unwrap().is_none(), "it ended with the thread that asked for it");
        child.kill().unwrap();
        child.wait().unwrap();
    }
}
