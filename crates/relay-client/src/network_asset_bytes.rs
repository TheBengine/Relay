//! The community's presentation images (emoji, stickers, server icon and
//! banner) as stored, for the Fluxer bridge, which serves them to its page.
//! They are plain PNGs (not end-to-end encrypted), at most 2 MiB each.
use super::*;
use std::io::Read;

const LIMIT: u64 = 3 * 1024 * 1024;
/// The bridge asks for no more than this and lines the rest up.
pub(crate) const AT_ONCE: usize = 4;
static ACTIVE: AtomicUsize = AtomicUsize::new(0);

impl Worker {
    /// Answers `Command::FetchAssetBytes` with `Update::AssetBytes` from its
    /// own thread, at most four at a time.
    pub(super) fn queue_asset_bytes(
        &mut self,
        origin: CommandOrigin,
        path: String,
        request_id: u64,
    ) -> Result<(), String> {
        let connection = self
            .connection
            .as_ref()
            .ok_or("Connect to a server first.")?;
        if origin != CommandOrigin::from(connection) {
            return Err("This request belongs to another account or community.".into());
        }
        if !valid_asset_path(&path) {
            return Err("Invalid image address.".into());
        }
        let url = connection.url.clone();
        let token = connection.session.token.clone();
        let http = self.transfer_client()?;
        if ACTIVE.fetch_add(1, Ordering::SeqCst) >= AT_ONCE {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return Err("Images are busy loading. Try again shortly.".into());
        }
        let updates = self.updates.clone();
        let ctx = self.ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("relay-asset-bytes".into())
            .spawn(move || {
                let result = fetch(&http, &url, &token, &path);
                // Free the place first: the answer brings the next request.
                ACTIVE.fetch_sub(1, Ordering::SeqCst);
                let _ = updates.send(Update::AssetBytes { request_id, result });
                super::wake_window(&ctx);
            });
        if let Err(error) = spawned {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return Err(format!("Cannot load the image: {error}"));
        }
        Ok(())
    }
}

/// `/api/assets/<kind>/<name>` with an optional `?v=<version>`, for the
/// community's pictures and a member's profile banner (no join sound), and a
/// person's profile picture, `/api/profiles/<user>/avatar?v=<version>`.
pub(super) fn valid_asset_path(path: &str) -> bool {
    let version_ok = |query: &str| {
        query.is_empty()
            || query.strip_prefix("v=").is_some_and(|v| {
                !v.is_empty() && v.len() <= 20 && v.bytes().all(|c| c.is_ascii_digit())
            })
    };
    if let Some(rest) = path.strip_prefix("/api/profiles/") {
        let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
        let Some(user) = rest.strip_suffix("/avatar") else {
            return false;
        };
        return version_ok(query)
            && (1..=64).contains(&user.len())
            && user
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_');
    }
    let Some(rest) = path.strip_prefix("/api/assets/") else {
        return false;
    };
    let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
    let version_ok = version_ok(query);
    let mut parts = rest.split('/');
    let (Some(kind), Some(name), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    version_ok
        && matches!(
            kind,
            "emoji" | "sticker" | "server_icon" | "server_banner" | "profile_banner"
        )
        && (1..=64).contains(&name.len())
        && name.bytes().all(|c| {
            c.is_ascii_alphanumeric() || c == b'_' || (c == b'-' && kind == "profile_banner")
        })
}

fn fetch(http: &Client, url: &str, token: &str, path: &str) -> Result<Vec<u8>, String> {
    let response = checked(
        http.get(crate::embedded_network::endpoint(&format!("{url}{path}")))
            .bearer_auth(token)
            .timeout(Duration::from_secs(30))
            .send()
            .map_err(network_error)?,
    )?;
    let mut bytes = Vec::new();
    response
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Unable to read the image.".to_string())?;
    if bytes.len() as u64 > LIMIT {
        return Err("The image is too large.".into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::valid_asset_path;

    #[test]
    fn only_pictures_can_be_fetched() {
        for ok in [
            "/api/assets/emoji/wave",
            "/api/assets/emoji/wave?v=3",
            "/api/assets/sticker/big_cat?v=12",
            "/api/assets/server_icon/community?v=1",
            "/api/assets/server_banner/community",
            "/api/assets/profile_banner/75530a95-8d4c-4b70-8034-5cd7775c4ebb?v=1",
            "/api/profiles/75530a95-8d4c-4b70-8034-5cd7775c4ebb/avatar?v=1",
        ] {
            assert!(valid_asset_path(ok), "{ok}");
        }
        for bad in [
            "/api/assets/profile_banner/../bootstrap",
            "/api/assets/emoji/wa-ve",
            "/api/assets/join_sound/u1",
            "/api/assets/emoji/../bootstrap",
            "/api/assets/emoji/wave/extra",
            "/api/assets/emoji/wave?v=3&x=1",
            "/api/assets/emoji/",
            "/api/bootstrap",
            "https://elsewhere/api/assets/emoji/wave",
            "/api/profiles/../bootstrap/avatar",
            "/api/profiles/u1/avatar/extra",
            "/api/profiles/u1/banner",
        ] {
            assert!(!valid_asset_path(bad), "{bad}");
        }
    }
}

/// The window draws nothing, so egui passes on only its first repaint request.
/// Every later update used to wait until the bridge looked by itself, 100 ms.
#[cfg(all(test, feature = "web-ui"))]
#[test]
fn every_update_wakes_the_window() {
    let ctx = eframe::egui::Context::default();
    let (woken, wakes) = mpsc::channel();
    let signal = crate::fluxer_bridge::DirectWake::attach(&ctx, Arc::new(move || woken.send(()).unwrap()));
    let (updates, arrived) = mpsc::sync_channel(8);
    let worker = Worker::new(updates, ctx, Arc::new(AtomicBool::new(false))).unwrap();
    for turn in 0..3 {
        worker.emit(Update::Error(format!("update {turn}")));
        assert!(arrived.try_recv().is_ok());
        assert_eq!(wakes.try_iter().count(), 1, "update {turn} did not wake the window");
        signal.consumed();
    }
}
