//! Reads the newest page of a conversation ahead of time, without putting its
//! server in use. The request runs on its own thread: a slow server must not
//! hold up what the person does meanwhile.
use super::*;

const TIMEOUT: Duration = Duration::from_secs(10);
const MESSAGES: usize = 100;

pub(super) struct Preloaded {
    origin: CommandOrigin,
    token: String,
    target: Target,
    page: Result<HistoryPage, String>,
}

impl Worker {
    fn connection_of(&mut self, origin: &CommandOrigin) -> Option<&mut Connection> {
        if self.connection.as_ref().is_some_and(|c| c.url == origin.url) {
            self.connection.as_mut()
        } else {
            self.saved_connections
                .get_mut(&origin.url)
                .map(|saved| &mut saved.connection)
        }
        .filter(|c| CommandOrigin::from(&**c) == *origin)
    }

    /// Answered with `Update::Preloaded`, always.
    pub(super) fn begin_preload(&mut self, origin: CommandOrigin, target: Target) {
        let token = self
            .connection_of(&origin)
            .filter(|c| c.protocol_version >= API_PROTOCOL_VERSION)
            .map(|c| c.session.token.clone());
        let started = token.is_some_and(|token| {
            let (http, done) = (self.http.clone(), self.preloaded.clone());
            let (origin, target) = (origin.clone(), target.clone());
            std::thread::Builder::new()
                .name("relay-preload".into())
                .spawn(move || {
                    let request = http
                        .get(crate::embedded_network::endpoint(&format!(
                            "{}/api/history",
                            origin.url
                        )))
                        .bearer_auth(&token)
                        .timeout(TIMEOUT)
                        .query(&[("limit", MESSAGES)]);
                    let request = match &target {
                        Target::Channel(id) => request.query(&[("channel_id", id)]),
                        Target::Direct(id) => request.query(&[("peer_id", id)]),
                    };
                    let page = request
                        .send()
                        .map_err(network_error)
                        .and_then(checked)
                        .and_then(|answer| read_json::<HistoryPage>(answer, 8 * 1024 * 1024));
                    let _ = done.send(Preloaded { origin, token, target, page });
                })
                .is_ok()
        });
        if !started {
            self.emit(Update::Preloaded { origin, target, page: None });
        }
    }

    pub(super) fn poll_preloaded(&mut self) {
        while let Ok(done) = self.preloaded_results.try_recv() {
            let Preloaded { origin, token, target, page } = done;
            let read = page.ok().and_then(|page| self.read_preloaded(&origin, &token, &target, page));
            let page = read.map(|(page, protections)| {
                self.emit(Update::MessageProtections { origin: origin.clone(), protections });
                page
            });
            self.emit(Update::Preloaded { origin, target, page });
        }
    }

    /// Only a page that can be shown as it is. An encrypted message this PC
    /// has not read yet may need keys that are fetched when its conversation
    /// is opened, so such a page is left for then.
    fn read_preloaded(
        &mut self,
        origin: &CommandOrigin,
        token: &str,
        target: &Target,
        mut page: HistoryPage,
    ) -> Option<(HistoryPage, Vec<(String, crate::e2ee::MessageProtection)>)> {
        if page.messages.len() > MESSAGES {
            return None;
        }
        let connection = self.connection_of(origin).filter(|c| c.session.token == token)?;
        let scope = encrypted::scope_for(&connection.server_id, &connection.session.user.id, target);
        let readable = page
            .messages
            .iter()
            .filter(|message| message.content.starts_with(crate::e2ee::MESSAGE_PREFIX))
            .all(|message| {
                connection.crypto.as_ref().is_some_and(|crypto| {
                    matches!(crypto.stored_content(&scope, &message.content), Ok(Some(_)))
                })
            });
        if !readable {
            return None;
        }
        let protections = encrypted::decrypt_in_connection(connection, target, &mut page.messages);
        let failed = protections.iter().any(|(_, protection)| {
            matches!(protection, crate::e2ee::MessageProtection::Unavailable(_))
        });
        (!failed).then_some((page, protections))
    }
}
