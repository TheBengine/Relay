//! The sign above the person's name: which way Relay reaches the server of the
//! community on screen. The page says which one that is
//! (`connection.route.watch {guild_id}`, null for the Friends service) and gets
//! `{guild_id, line}` back; later changes come as event `connection.route`.

use super::super::Core;
use crate::connection_path::{self as path, Quality, Transport};
use relay_fluxer_bridge::relay_host::{ApiError, Dispatcher, Outgoing};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::time::{Duration, Instant};

/// Between two looks at what is known.
const LOOK: Duration = Duration::from_millis(500);
/// Between two measurements: the network helper answers from what it knows,
/// an ordinary address costs two requests to the server.
const ASK_HELPER: Duration = Duration::from_secs(5);
const ASK_SERVER: Duration = Duration::from_secs(30);

struct Watch {
    /// As the page named it; null for the Friends service.
    guild: Value,
    url: Option<String>,
    line: Value,
    looked: Instant,
    asked: Option<Instant>,
}

thread_local! {
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
}

pub(super) fn register(d: &mut Dispatcher<Core>) {
    d.register("connection.route.watch", watch);
}

fn url_of(core: &mut Core, guild: &Value) -> Option<String> {
    if guild.is_null() {
        return super::friends::people_url();
    }
    let id = super::community_of(core, &json!({ "guild_id": guild }))?;
    core.server_url(&id).map(str::to_owned)
}

fn watch(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let guild = params.get("guild_id").cloned().unwrap_or(Value::Null);
    let mut watch = Watch { guild, url: None, line: Value::Null, looked: Instant::now(), asked: None };
    look(core, &mut watch);
    let answer = watch.answer();
    WATCH.with(|kept| kept.replace(Some(watch)));
    Ok(answer)
}

pub(super) fn tick(core: &mut Core) {
    let Some(mut watch) = WATCH.with(|kept| kept.borrow_mut().take()) else { return };
    if let Some(rest) = LOOK.checked_sub(watch.looked.elapsed()) {
        core.repaint_context().request_repaint_after(rest);
    } else if look(core, &mut watch) {
        super::i18n::deliver(core, &Outgoing::event("connection.route", watch.answer()).to_json());
    }
    WATCH.with(|kept| kept.replace(Some(watch)));
}

/// Measures when it is time, and says whether the line changed.
fn look(core: &mut Core, watch: &mut Watch) -> bool {
    watch.looked = Instant::now();
    let url = url_of(core, &watch.guild);
    if url != watch.url {
        watch.url = url;
        watch.asked = None;
    }
    let line = match &watch.url {
        None => Value::Null,
        Some(url) => {
            let every = every(path::transport_for(url));
            if watch.asked.is_none_or(|asked| asked.elapsed() >= every) {
                watch.asked = Some(Instant::now());
                path::observe(url, core.repaint_context());
            }
            line(url, path::sample(url).as_ref(), &watch.line)
        }
    };
    core.repaint_context().request_repaint_after(ASK_HELPER);
    let changed = line != watch.line;
    watch.line = line;
    changed
}

fn every(transport: Transport) -> Duration {
    match transport {
        Transport::Direct => ASK_SERVER,
        Transport::Iroh | Transport::Tailscale => ASK_HELPER,
    }
}

/// A sample of an ordinary address grows old before the next is due; until
/// then the last line stands.
fn line(url: &str, sample: Option<&path::PathSample>, before: &Value) -> Value {
    let old = sample.is_some_and(|sample| {
        sample.state == path::SampleState::Stale && sample.age.is_some_and(|age| age < every(path::transport_for(url)) + ASK_HELPER)
    });
    if old && !before.is_null() {
        return before.clone();
    }
    let sign = path::sign(url, sample);
    let quality = match sign.quality {
        Quality::Good => "good",
        Quality::Fair => "fair",
        Quality::Poor => "poor",
        Quality::Unknown => "unknown",
    };
    json!({ "headline": sign.headline, "quality": quality, "explanation": sign.explanation })
}

impl Watch {
    fn answer(&self) -> Value {
        json!({ "guild_id": self.guild, "line": self.line })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection_path::{direct_report, PathSample, SampleState};

    #[test]
    fn a_line_stands_until_the_next_measurement_is_due_but_not_longer() {
        let url = "https://chat.example.org";
        let sample = |state, age| PathSample { report: Some(direct_report(url, Some(20.0))), age: Some(Duration::from_secs(age)), state };
        let fresh = line(url, Some(&sample(SampleState::Current, 1)), &Value::Null);
        assert_eq!(fresh["headline"], "Direct to the server · 20 ms");
        assert_eq!(fresh["quality"], "good");
        assert_eq!(line(url, Some(&sample(SampleState::Stale, 25)), &fresh), fresh);
        assert_eq!(line(url, Some(&sample(SampleState::Stale, 60)), &fresh)["headline"], "Checking the connection…");
        assert_eq!(line(url, Some(&sample(SampleState::Failed, 2)), &fresh)["headline"], "No answer from the server");
    }
}
