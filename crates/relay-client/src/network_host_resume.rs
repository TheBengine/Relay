//! Remembered reconnect uses public key proofs before a token changes hosts.
use super::*;

/// The proven host of a reopened login: its pinned authority or, without one,
/// its host key. A login that learned something new is written back first.
pub(super) fn remember_host(
    url: &str,
    remembered: &crate::credential_vault::RememberedSession,
    session: &Session,
    bootstrap: &Bootstrap,
) -> Result<
    (
        Option<relay_protocol::handover::RoutePin>,
        Option<relay_protocol::handover::RoutePin>,
    ),
    String,
> {
    let authority = crate::host_route::bootstrap_pin(
        url,
        &bootstrap.server_id,
        bootstrap.host_authority.as_ref(),
        None,
    )?;
    let host_key = crate::host_route::host_key(authority.as_ref(), bootstrap);
    if remembered.server_id.is_none()
        || match &remembered.authority {
            None => authority.is_some(),
            Some(saved) => saved.account_provider.is_none() && bootstrap.account_provider.is_some(),
        }
        || (authority.is_none() && remembered.host != host_key)
    {
        // Upgrade only after known community and account match. A login
        // without a host key learns it here once (trust on first use); a
        // remembered key changes only along a proof `resume_remembered` checked.
        // A failed vault write must preserve the current UI.
        crate::credential_vault::save_full(
            url,
            &bootstrap.server_id,
            session,
            authority
                .as_ref()
                .map(|pin| crate::host_route::RememberedAuthority {
                    pin: pin.clone(),
                    account_provider: bootstrap.account_provider.clone(),
                    previous_urls: Vec::new(),
                })
                .as_ref(),
            host_key.as_ref(),
        )?;
    }
    Ok((authority, host_key))
}

pub(super) fn aliases(remembered: &crate::credential_vault::RememberedSession) -> Vec<String> {
    remembered
        .authority
        .as_ref()
        .map(|a| a.previous_urls.clone())
        .unwrap_or_default()
}

impl Connection {
    /// A remembered login's connection, before anything was opened in it.
    pub(super) fn signed_in(
        url: &str,
        session: &Session,
        bootstrap: &Bootstrap,
        authority: Option<relay_protocol::handover::RoutePin>,
        host_key: Option<relay_protocol::handover::RoutePin>,
        aliases: Vec<String>,
    ) -> Self {
        let mut chat = extended::ChatSession::new(bootstrap);
        chat.authority = authority;
        chat.host_key = host_key;
        chat.authority_aliases = aliases;
        Self {
            known: Default::default(),
            url: url.into(),
            session: session.clone(),
            current: None,
            voice_channel: None,
            voice_attempt: None,
            voice_admission: None,
            voice_recovery: None,
            frame_ids: HashMap::new(),
            sharing: false,
            camera: false,
            server_id: bootstrap.server_id.clone(),
            name: bootstrap.server_name.clone(),
            change_cursor: bootstrap.latest_change_sequence,
            protocol_version: bootstrap.protocol_version,
            remembered: true,
            chat,
            crypto: None,
            crypto_registered: false,
            crypto_call_epoch: None,
            open_call_context: None,
            crypto_pending_join: None,
            room_wait: None,
            admissions: Default::default(),
            call_rotation: Default::default(),
        }
    }
}

impl Worker {
    pub(super) fn resume_same_host(
        &mut self,
        url: String,
        remembered: crate::credential_vault::RememberedSession,
        expected_server_id: Option<String>,
    ) -> Result<(), String> {
        self.unencrypted_gate(&url)?;
        let (session, bootstrap, call_received, alert_cursor) =
            match resume_remembered(&self.http, &url, &remembered, expected_server_id.as_deref()) {
                Ok(value) => value,
                Err(error) => {
                    if error == "Sign in again" {
                        let _ = crate::credential_vault::forget(&url);
                    }
                    return Err(error);
                }
            };
        let (authority, host_key) = remember_host(&url, &remembered, &session, &bootstrap)?;
        if crate::service_route::prefer(&self.http, &url, &session.token, &bootstrap).is_err() {
            log_line!("network", "Iroh unavailable. Keeping the verified HTTPS connection.");
        }
        self.live.epoch.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut context) = self.live.context.lock() {
            *context = None;
        }
        // What was written there since its last refresh is still to come: the
        // window keeps its chats and learns of changes only from the cursor.
        let seen = self
            .saved_connections
            .get(&url)
            .map(|saved| &saved.connection)
            .or(self.connection.as_ref().filter(|c| c.url == url))
            .filter(|c| c.server_id == bootstrap.server_id && c.session.user.id == session.user.id)
            .map_or(bootstrap.latest_change_sequence, |c| {
                c.change_cursor.min(bootstrap.latest_change_sequence)
            });
        self.park_connection(&url);
        self.chat_media_epoch.fetch_add(1, Ordering::SeqCst);
        self.chat_media_workers = None;
        self.legacy_reactions.clear();
        self.socket_stop = Arc::new(AtomicBool::new(false));
        self.refresh_pending =
            Arc::new(AtomicBool::new(seen < bootstrap.latest_change_sequence));
        self.connection = Some(Connection::signed_in(
            &url,
            &session,
            &bootstrap,
            authority,
            host_key,
            aliases(&remembered),
        ));
        self.connection.as_mut().unwrap().change_cursor = seen;
        self.sync_live_transport()?;
        spawn_events_with_alerts(
            url.clone(),
            session.token.clone(),
            self.refresh_pending.clone(),
            self.socket_stop.clone(),
            self.connection.as_ref().unwrap().chat.events.clone(),
            self.wake.clone(),
            self.alert_watch(
                self.connection.as_ref().unwrap(),
                &bootstrap,
                call_received,
                alert_cursor,
            ),
        );
        self.emit(Update::Connected {
            url: url.clone(),
            session: session.clone(),
            bootstrap: Box::new(bootstrap),
        });
        self.publish_communities();
        Ok(())
    }
}

impl Worker {
    pub(super) fn begin_host_resume(
        &mut self,
        url: String,
        remembered: crate::credential_vault::RememberedSession,
    ) -> Result<(), String> {
        self.unencrypted_gate(&url)?;
        let saved = remembered
            .authority
            .as_ref()
            .ok_or(crate::host_route::REFUSED)?;
        let origin = CommandOrigin {
            url: url.clone(),
            server_id: saved.pin.server_id.clone(),
            user_id: remembered.session.user.id.clone(),
        };
        let wake = self.wake.clone();
        let ctx = self.ctx.clone();
        let job = crate::host_route::Job::start(
            url,
            saved.pin.clone(),
            crate::host_locator::ReadCapability::session(&saved.pin, &remembered.session.token),
            self.background_active.clone(),
            move || {
                wake.notify();
                ctx.request_repaint();
            },
        )?;
        self.pending_host_resume = Some(PendingHostResume {
            origin,
            remembered,
            job,
        });
        self.emit(Update::Notice(
            "Checking this community's current host…".into(),
        ));
        Ok(())
    }
    pub(super) fn poll_host_resume(&mut self) {
        let Some(pending) = self.pending_host_resume.take() else {
            return;
        };
        let Some(answer) = pending.job.poll() else {
            self.pending_host_resume = Some(pending);
            return;
        };
        if self.live.shutdown.load(Ordering::Acquire) {
            return;
        }
        let url = pending.origin.url.clone();
        if let Err(error) = self.finish_host_resume(pending, answer) {
            self.emit(Update::OpenFailed {
                url,
                error: error.clone(),
            });
            self.emit(Update::Error(error));
        }
    }
    pub(super) fn finish_host_resume(
        &mut self,
        pending: PendingHostResume,
        answer: Result<Option<crate::host_route::VerifiedMove>, String>,
    ) -> Result<(), String> {
        // The pinned host itself is paused for a move: it can still be reopened
        // with this remembered login, so the move can be finished or cancelled.
        let next = match answer {
            Err(error) if error == crate::host_route::PAUSED => None,
            other => other?,
        };
        if let Some(next) = next {
            if self.saved_connections.contains_key(&next.url) {
                return Err(
                    "The new host is already open. Switch to that server session to continue."
                        .into(),
                );
            }
            // A reconnecting background server must not implicitly leave a
            // different community's call while its address is being checked.
            if self
                .connection
                .as_ref()
                .is_some_and(|c| c.url != pending.origin.url && c.voice_channel.is_some())
            {
                return Err("The community moved. Finish your current call, then open this community again.".into());
            }
            let saved = pending
                .remembered
                .authority
                .as_ref()
                .ok_or(crate::host_route::REFUSED)?;
            let moving = MovingSession {
                aliases: crate::host_route::alias_history(
                    &pending.origin.url,
                    &saved.previous_urls,
                ),
                origin: pending.origin,
                pin: next.pin,
                provider: saved.account_provider.clone(),
                remembered: true,
                resuming: true,
            };
            self.adopt_session_checked(
                next.url,
                Some(moving.origin.server_id.clone()),
                pending.remembered.session,
                None,
                Some(moving),
                None,
            )?;
        } else if self.is_open(&pending.origin.url) {
            // `Reopen` signed in here with the same login while the host was
            // checked. Resuming would replace that connection, and so sign
            // out the token both of them use.
            self.handle(Command::SwitchCommunity {
                url: pending.origin.url,
            })?;
        } else {
            self.resume_same_host(
                pending.origin.url,
                pending.remembered,
                Some(pending.origin.server_id),
            )?;
        }
        Ok(())
    }
}
