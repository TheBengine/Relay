//! Community images for the page: emoji, stickers, server icon and banner,
//! served under `/media` from the community's own server.
//!
//! Fluxer asks for `/media/emojis/<id>.webp`, `/media/stickers/<id>.webp`,
//! `/media/icons/<guild>/<hash>.webp` and `/media/banners/<guild>/<hash>.webp`.
//! Relay stores them as PNGs at `MediaAsset::url`; the browser reads either.
//! Profile pictures (`/media/avatars/<user>/<hash>.webp`) come the same way
//! from the person's `avatar_url`.
//!
//! Relay's core has one active connection, so an image is only fetched from
//! the community that is active. Server icons and banners are fetched as soon
//! as a community's guild is built, so the server list keeps them when
//! another community is active. Kept in memory for this run only.

use super::super::{Bytes, Core, Outcome};
use crate::network::{Command, CommandOrigin, Update, ASSETS_AT_ONCE};
use relay_fluxer_bridge::engine::Ticket;
use relay_fluxer_bridge::guild_admin::model;
use relay_fluxer_bridge::guild_admin::view::CommunityView;
use relay_fluxer_bridge::ids::Kind;
use relay_fluxer_bridge::world::{Scope, OWN_USER_KEY};
use relay_fluxer_bridge::Ids;
use relay_fluxer_bridge::{Request, Response};
use relay_protocol::MediaAsset;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// Images kept at most; past this the oldest run's images are dropped.
const CACHE_BYTES: usize = 64 * 1024 * 1024;

/// The core gives up on an image after 30 seconds. An answer that is later
/// than this was lost with its connection and no longer holds a place.
const LOST_AFTER: Duration = Duration::from_secs(40);

#[derive(Default)]
struct Images {
    /// By `server_id` + `MediaAsset::url` (the url carries the version).
    cached: HashMap<String, Vec<u8>>,
    size: usize,
    /// Fetches on their way: request id → key, the page requests waiting and
    /// when it started.
    loading: HashMap<u64, (String, Vec<Ticket>, Instant)>,
    /// Images past the ones the core loads at a time, oldest first.
    waiting: VecDeque<Waiting>,
}

struct Waiting {
    server_id: String,
    url: String,
    tickets: Vec<Ticket>,
}

thread_local! {
    static IMAGES: RefCell<Images> = RefCell::new(Images::default());
}

fn key(server_id: &str, url: &str) -> String {
    format!("{server_id}\n{url}")
}

/// A `/media` request this area serves.
pub(super) fn media(core: &mut Core, request: &Request) -> Option<Outcome> {
    if request.method != "GET" {
        return None;
    }
    let segments = request.segments();
    if let ["avatars", user, _file] = segments.as_slice() {
        return Some(match avatar(core, user) {
            Some((server_id, url)) => serve(core, &server_id, &url),
            None => Outcome::Now(not_found()),
        });
    }
    let (kind, guild, file) = match segments.as_slice() {
        ["emojis", file] => ("emoji", None, *file),
        ["stickers", file] => ("sticker", None, *file),
        ["icons", guild, file] => ("server_icon", Some(*guild), *file),
        ["banners", guild, file] => ("server_banner", Some(*guild), *file),
        _ => return None,
    };
    let id = file.split('.').next().unwrap_or_default();
    let found = match guild {
        None => expression(core, kind, id),
        Some(guild) => community_image(core, kind, guild),
    };
    // `/media/banners` names a community or a person.
    let (server_id, asset) = match found {
        Some(found) => found,
        None if kind == "server_banner" => {
            return Some(match profile_banner(core, guild.unwrap_or_default()) {
                Some((server_id, url)) => serve(core, &server_id, &url),
                None => Outcome::Now(not_found()),
            });
        }
        None if guild.is_some() => return None,
        None => return Some(Outcome::Now(not_found())),
    };
    Some(serve(core, &server_id, &asset.url))
}

/// The server and `avatar_url` behind a Fluxer user id.
fn avatar(core: &mut Core, user: &str) -> Option<(String, String)> {
    let (server_id, user_id) = person(core, user)?;
    let bootstrap = core.server(&server_id)?;
    let person = std::iter::once(&bootstrap.user)
        .chain(bootstrap.members.iter())
        .find(|person| person.id == user_id)?;
    let url = person.profile.avatar_url.clone()?;
    Some((server_id, url))
}

/// The server and picture address of a person's profile banner.
fn profile_banner(core: &mut Core, user: &str) -> Option<(String, String)> {
    let (server_id, user_id) = person(core, user)?;
    let banner = core
        .server(&server_id)?
        .assets
        .iter()
        .find(|asset| asset.kind == "profile_banner" && asset.owner_id == user_id)?;
    let url = banner.url.clone();
    Some((server_id, url))
}

/// The server and Relay user behind a Fluxer user id. The person's own id
/// stands for them on every server, so the open one answers for it.
fn person(core: &mut Core, user: &str) -> Option<(String, String)> {
    let key = Ids::relay_id(&*core.ids(), Kind::User, user)?;
    match key.split_once('/') {
        Some((server, user)) => Some((server.to_owned(), user.to_owned())),
        None if key == OWN_USER_KEY => {
            let server_id = core.active_server()?.to_owned();
            let own = core.server(&server_id)?.user.id.clone();
            Some((server_id, own))
        }
        None => None,
    }
}

fn not_found() -> Response {
    Response::error(404, "UNKNOWN_MEDIA", "This image is not available")
}

fn png(bytes: &[u8]) -> Bytes {
    Bytes {
        status: 200,
        content_type: "image/png".into(),
        bytes: zeroize::Zeroizing::new(bytes.to_vec()),
    }
}

/// The emoji or sticker behind a snowflake, in any signed-in community.
fn expression(core: &mut Core, kind: &str, id: &str) -> Option<(String, MediaAsset)> {
    let bootstraps = core.servers().to_vec();
    let now_ms = core.now_ms();
    bootstraps.iter().find_map(|bootstrap| {
        let view = CommunityView {
            bootstrap,
            categories: &[],
            channel_rules: &HashMap::new(),
            admin_members: None,
            reply_mention: 0,
            now_ms,
        };
        model::asset_by_snowflake(core.ids(), &view, kind, id)
            .map(|asset| (bootstrap.server_id.clone(), asset.clone()))
    })
}

/// A community's icon or banner by its guild snowflake.
fn community_image(core: &mut Core, kind: &str, guild: &str) -> Option<(String, MediaAsset)> {
    let bootstraps = core.servers().to_vec();
    let now_ms = core.now_ms();
    bootstraps.iter().find_map(|bootstrap| {
        let scope = Scope {
            server_id: &bootstrap.server_id,
            own_user_id: &bootstrap.user.id,
            now_ms,
        };
        if scope.guild_id(core.ids()) != guild {
            return None;
        }
        let asset = bootstrap.assets.iter().find(|a| a.kind == kind)?;
        Some((bootstrap.server_id.clone(), asset.clone()))
    })
}

fn serve(core: &mut Core, server_id: &str, url: &str) -> Outcome {
    let key = key(server_id, url);
    if let Some(bytes) = IMAGES.with(|images| images.borrow().cached.get(&key).map(|b| png(b))) {
        return Outcome::Bytes(bytes);
    }
    let ticket = core.defer();
    // Join a fetch on its way, or start one.
    let joined = IMAGES.with(|images| {
        let mut images = images.borrow_mut();
        let images = &mut *images;
        let loading = images.loading.values_mut().find(|(k, ..)| *k == key);
        let tickets = loading.map(|(_, tickets, _)| tickets).or_else(|| {
            let same = |w: &&mut Waiting| w.server_id == server_id && w.url == url;
            images.waiting.iter_mut().find(same).map(|w| &mut w.tickets)
        });
        tickets.map(|tickets| tickets.push(ticket)).is_some()
    });
    if !joined {
        load(core, server_id, url, vec![ticket]);
        give_up_lost(core);
    }
    Outcome::Later(ticket)
}

/// Fetch one image now, or as soon as one of those on their way is here. The
/// core refuses more than `ASSETS_AT_ONCE`, and a refused picture stayed
/// broken in the page.
fn load(core: &mut Core, server_id: &str, url: &str, tickets: Vec<Ticket>) {
    let full = IMAGES.with(|images| images.borrow().loading.len() >= ASSETS_AT_ONCE);
    if full {
        IMAGES.with(|images| {
            images.borrow_mut().waiting.push_back(Waiting {
                server_id: server_id.to_owned(),
                url: url.to_owned(),
                tickets,
            })
        });
    } else if let Err(response) = fetch(core, server_id, url, tickets.clone()) {
        for ticket in tickets {
            core.complete(ticket, response.clone());
        }
    }
}

/// Free the places of images whose answer never came.
fn give_up_lost(core: &mut Core) {
    let lost: Vec<Ticket> = IMAGES.with(|images| {
        let mut images = images.borrow_mut();
        let (lost, loading) = std::mem::take(&mut images.loading)
            .into_iter()
            .partition(|(_, (_, _, since))| since.elapsed() > LOST_AFTER);
        images.loading = loading;
        let lost: HashMap<u64, (String, Vec<Ticket>, Instant)> = lost;
        lost.into_values()
            .flat_map(|(_, tickets, _)| tickets)
            .collect()
    });
    for ticket in lost {
        core.complete(ticket, not_found());
    }
    load_waiting(core);
}

/// Start the images that waited for a free place.
fn load_waiting(core: &mut Core) {
    loop {
        let next = IMAGES.with(|images| {
            let mut images = images.borrow_mut();
            (images.loading.len() < ASSETS_AT_ONCE)
                .then(|| images.waiting.pop_front())
                .flatten()
        });
        let Some(next) = next else { return };
        load(core, &next.server_id, &next.url, next.tickets);
    }
}

/// Ask the active connection for one image. Another community's image is
/// not fetched: that would switch the active connection.
fn fetch(
    core: &mut Core,
    server_id: &str,
    url: &str,
    tickets: Vec<Ticket>,
) -> Result<(), Response> {
    if core.active_server() != Some(server_id) {
        return Err(not_found());
    }
    let origin = CommandOrigin {
        url: core.server_url(server_id).ok_or_else(not_found)?.to_owned(),
        server_id: server_id.to_owned(),
        user_id: core
            .server(server_id)
            .ok_or_else(not_found)?
            .user
            .id
            .clone(),
    };
    let request_id = core.request_id();
    core.send(Command::FetchAssetBytes {
        origin,
        path: url.to_owned(),
        request_id,
    })?;
    IMAGES.with(|images| {
        images
            .borrow_mut()
            .loading
            .insert(request_id, (key(server_id, url), tickets, Instant::now()))
    });
    Ok(())
}

/// Fetch the community's icon and banner while it is the active one.
pub(super) fn prefetch(core: &mut Core, server_id: &str) {
    if core.active_server() != Some(server_id) {
        return;
    }
    let Some(bootstrap) = core.server(server_id) else {
        return;
    };
    let wanted: Vec<MediaAsset> = bootstrap
        .assets
        .iter()
        .filter(|a| matches!(a.kind.as_str(), "server_icon" | "server_banner"))
        .cloned()
        .collect();
    for asset in wanted {
        let key = key(server_id, &asset.url);
        let known = IMAGES.with(|images| {
            let images = images.borrow();
            images.cached.contains_key(&key)
                || images.loading.values().any(|(k, ..)| *k == key)
                || (images.waiting.iter()).any(|w| w.server_id == server_id && w.url == asset.url)
        });
        if !known {
            load(core, server_id, &asset.url, Vec::new());
        }
    }
}

/// `Update::AssetBytes`: store the image and answer the page.
pub(super) fn on_update(core: &mut Core, update: &Update) {
    let Update::AssetBytes { request_id, result } = update else {
        return;
    };
    let Some((key, tickets, _)) =
        IMAGES.with(|images| images.borrow_mut().loading.remove(request_id))
    else {
        return;
    };
    match result {
        Ok(bytes) => {
            for ticket in tickets {
                core.complete_bytes(ticket, png(bytes));
            }
            IMAGES.with(|images| {
                let mut images = images.borrow_mut();
                if images.size + bytes.len() > CACHE_BYTES {
                    images.cached.clear();
                    images.size = 0;
                }
                images.size += bytes.len();
                if let Some(old) = images.cached.insert(key, bytes.clone()) {
                    images.size -= old.len();
                }
            });
        }
        Err(_) => {
            for ticket in tickets {
                core.complete(ticket, not_found());
            }
        }
    }
    load_waiting(core);
}
