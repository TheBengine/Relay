//! Voice messages, join sounds, saved media, host link previews and the
//! webhook badge. Everything here is opt-in or local to this PC:
//! - a voice message is recorded here and attached like any other file;
//! - join sounds play only when "Play members' join sounds" is on;
//! - saved media are copies kept in this PC's media folder;
//! - link previews are asked from the host only when the owner turned them on
//!   for an open community and this PC allows them.
use super::*;
use crate::voice_clips;
use relay_protocol::chat_features::{LinkPreview, WEBHOOK_ROLE};
use relay_protocol::voice_clip::VoiceClip;
use std::path::Path;
use std::sync::mpsc;

const MAX_PREVIEWS: usize = 300;
const MAX_VOICE_CLIPS: usize = 32;
const MAX_JOIN_SOUNDS: usize = 64;

pub(super) enum PreviewState {
    Pending,
    Ready(LinkPreview, Option<AnimatedImage>),
    Failed,
}

struct VoiceLoaded {
    waveform: Vec<u8>,
    duration_ms: u32,
    samples: Arc<Vec<f32>>,
}

enum Quiet {
    Voice { attachment_id: String },
    Save { name: String },
}

pub(super) struct State {
    media_root: PathBuf,
    recorder: Option<(Target, voice_clips::Recorder)>,
    voice: HashMap<String, VoiceLoaded>,
    voice_errors: HashMap<String, String>,
    voice_loading: HashSet<String>,
    play_when_loaded: Option<String>,
    playing: Option<(String, voice_clips::Playback)>,
    quiet: HashMap<String, (Quiet, PathBuf)>,
    previews_for: String,
    previews: HashMap<String, PreviewState>,
    join_for: String,
    join_sounds: HashMap<String, (u64, Arc<Vec<f32>>)>,
    join_pending: HashSet<(String, u64)>,
    join_play_requested: Option<(String, u64, Instant)>,
    join_playback: Option<voice_clips::Playback>,
    gif_copies: (
        mpsc::Sender<Result<PathBuf, String>>,
        mpsc::Receiver<Result<PathBuf, String>>,
    ),
}

impl State {
    pub(super) fn new(media_root: PathBuf) -> Self {
        clean_old_recordings();
        Self {
            media_root,
            recorder: None,
            voice: HashMap::new(),
            voice_errors: HashMap::new(),
            voice_loading: HashSet::new(),
            play_when_loaded: None,
            playing: None,
            quiet: HashMap::new(),
            previews_for: String::new(),
            previews: HashMap::new(),
            join_for: String::new(),
            join_sounds: HashMap::new(),
            join_pending: HashSet::new(),
            join_play_requested: None,
            join_playback: None,
            gif_copies: mpsc::channel(),
        }
    }
}

fn recordings_dir() -> PathBuf {
    std::env::temp_dir().join("relay-voice-messages")
}

/// Recordings are kept only until they are uploaded; drop day-old leftovers.
fn clean_old_recordings() {
    let Ok(entries) = std::fs::read_dir(recordings_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > Duration::from_secs(24 * 3600));
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .take(80)
        .collect();
    let cleaned = cleaned.trim_matches(|c| c == '.' || c == ' ').to_owned();
    if cleaned.is_empty() {
        "media".into()
    } else {
        cleaned
    }
}

fn duration_label(ms: u32) -> String {
    let seconds = ms / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The first web link in a message that is not code or a hidden spoiler.
fn first_link(content: &str) -> Option<String> {
    let bounded: String = content.chars().take(10_000).collect();
    crate::message_format::parse(&bounded)
        .into_iter()
        .filter(|span| !span.style.code && !span.style.spoiler)
        .filter_map(|span| span.link)
        .find(|link| {
            link.len() <= relay_protocol::chat_features::MAX_PREVIEW_URL
                && url::Url::parse(link).is_ok_and(|u| matches!(u.scheme(), "https" | "http"))
        })
}

pub(super) fn webhook_badge(ui: &mut egui::Ui, author: &User) {
    if author.role == WEBHOOK_ROLE {
        egui::Frame::none()
            .fill(c_accent())
            .rounding(3.0)
            .inner_margin(Margin::symmetric(4.0, 0.0))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("BOT")
                        .size(font_size(10.0))
                        .strong()
                        .color(egui::Color32::WHITE),
                );
            })
            .response
            .on_hover_text("Posted by a webhook that an administrator set up");
    }
}

impl RelayApp {
    /// Runs every frame: finished copies and expired requests.
    pub(super) fn host_chat_frame(&mut self) {
        while let Ok(result) = self.host_chat.gif_copies.1.try_recv() {
            match result {
                Ok(path) => {
                    self.prefs.gifs.save_favorite(path);
                    self.save_preferences();
                }
                Err(error) => {
                    self.notice = Some((
                        format!("The GIF was favorited, but no copy was kept: {error}"),
                        Instant::now(),
                    ))
                }
            }
        }
        if self
            .host_chat
            .playing
            .as_ref()
            .is_some_and(|(_, p)| p.finished())
        {
            self.host_chat.playing = None;
        }
        if self
            .host_chat
            .join_playback
            .as_ref()
            .is_some_and(|p| p.finished())
        {
            self.host_chat.join_playback = None;
        }
        if self
            .host_chat
            .join_play_requested
            .as_ref()
            .is_some_and(|(_, _, at)| at.elapsed() > Duration::from_secs(5))
        {
            // Too late to belong to the join it was for.
            self.host_chat.join_play_requested = None;
        }
    }

    // ---- Voice messages -------------------------------------------------

    pub(super) fn start_voice_message(&mut self) {
        let Some(target) = self.current.clone() else {
            return;
        };
        if self.host_chat.recorder.is_some() {
            return;
        }
        match voice_clips::Recorder::start(self.audio_applied.input_device.clone()) {
            Ok(recorder) => self.host_chat.recorder = Some((target, recorder)),
            Err(error) => self.error = Some(format!("Voice message: {error}")),
        }
    }

    fn finish_voice_message(&mut self, keep: bool) {
        let Some((target, recorder)) = self.host_chat.recorder.take() else {
            return;
        };
        if !keep {
            return;
        }
        let result = recorder.finish().and_then(|bytes| {
            let dir = recordings_dir();
            std::fs::create_dir_all(&dir)
                .map_err(|e| format!("The recording could not be saved: {e}"))?;
            let path = dir.join(voice_clips::file_name());
            std::fs::write(&path, bytes)
                .map_err(|e| format!("The recording could not be saved: {e}"))?;
            Ok(path)
        });
        match result {
            Ok(path) => self.stage_file(target, path),
            Err(error) => self.error = Some(format!("Voice message: {error}")),
        }
    }

    /// The bar shown above the composer while recording.
    pub(super) fn voice_recording_ui(&mut self, ui: &mut egui::Ui) {
        let Some((target, recorder)) = &self.host_chat.recorder else {
            return;
        };
        let elsewhere = self.current.as_ref() != Some(target);
        let (elapsed, level, error, full) = (
            recorder.elapsed(),
            recorder.level(),
            recorder.error(),
            recorder.full(),
        );
        if let Some(error) = error {
            self.host_chat.recorder = None;
            self.error = Some(format!("Voice message: {error}"));
            return;
        }
        if full {
            self.finish_voice_message(true);
            return;
        }
        ui.ctx().request_repaint_after(Duration::from_millis(100));
        let mut action = None;
        egui::Frame::none()
            .fill(c_card())
            .rounding(8.0)
            .inner_margin(Margin::symmetric(10.0, 6.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("●").color(c_bad()));
                    ui.label(format!(
                        "Recording {}{}",
                        duration_label(elapsed.as_millis() as u32),
                        if elsewhere {
                            " for another conversation"
                        } else {
                            ""
                        }
                    ));
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(80.0, 6.0), Sense::hover());
                    ui.painter().rect_filled(rect, 3.0, c_line());
                    let mut filled = rect;
                    filled.set_width(rect.width() * level);
                    ui.painter().rect_filled(filled, 3.0, c_accent());
                    if ui
                        .add(primary("Attach"))
                        .on_hover_text("Stop and add the recording to your message")
                        .clicked()
                    {
                        action = Some(true);
                    }
                    if ui.add(secondary("Discard")).clicked() {
                        action = Some(false);
                    }
                });
            });
        if let Some(keep) = action {
            self.finish_voice_message(keep);
        }
    }

    fn quiet_download(&mut self, attachment: &Attachment, path: PathBuf, purpose: Quiet) -> bool {
        let Some(origin) = self.command_origin() else {
            return false;
        };
        let operation_id = crate::network::operation_id();
        match self.network.send(Command::StartDownload {
            origin,
            attachment: attachment.clone(),
            path: path.clone(),
            operation_id: operation_id.clone(),
        }) {
            Ok(()) => {
                self.host_chat.quiet.insert(operation_id, (purpose, path));
                true
            }
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }

    /// Handles downloads started here. Returns false for ordinary downloads.
    pub(super) fn host_chat_download_finished(&mut self, operation_id: &str, path: &Path) -> bool {
        let Some((purpose, _)) = self.host_chat.quiet.remove(operation_id) else {
            return false;
        };
        match purpose {
            Quiet::Voice { attachment_id } => {
                self.host_chat.voice_loading.remove(&attachment_id);
                let loaded = std::fs::read(path)
                    .map_err(|_| "The voice message could not be read.".to_string())
                    .and_then(|bytes| VoiceClip::decode(&bytes).map_err(str::to_string))
                    .and_then(|clip| {
                        Ok(VoiceLoaded {
                            waveform: clip.waveform.clone(),
                            duration_ms: clip.duration_ms(),
                            samples: Arc::new(voice_clips::decode(&clip)?),
                        })
                    });
                let _ = std::fs::remove_file(path);
                match loaded {
                    Ok(loaded) => {
                        if self.host_chat.voice.len() >= MAX_VOICE_CLIPS {
                            let playing = self.host_chat.playing.as_ref().map(|(id, _)| id.clone());
                            self.host_chat
                                .voice
                                .retain(|id, _| Some(id) == playing.as_ref());
                        }
                        let samples = loaded.samples.clone();
                        self.host_chat.voice.insert(attachment_id.clone(), loaded);
                        if self.host_chat.play_when_loaded.as_deref()
                            == Some(attachment_id.as_str())
                        {
                            self.host_chat.play_when_loaded = None;
                            self.play_voice(&attachment_id, &samples);
                        }
                    }
                    Err(error) => {
                        self.host_chat.voice_errors.insert(attachment_id, error);
                    }
                }
            }
            Quiet::Save { name } => {
                self.prefs.gifs.save_favorite(path.to_path_buf());
                self.save_preferences();
                self.notice = Some((format!("Saved {name} to your media"), Instant::now()));
            }
        }
        true
    }

    pub(super) fn host_chat_download_failed(&mut self, operation_id: &str, error: &str) -> bool {
        let Some((purpose, path)) = self.host_chat.quiet.remove(operation_id) else {
            return false;
        };
        let _ = std::fs::remove_file(&path);
        match purpose {
            Quiet::Voice { attachment_id } => {
                self.host_chat.voice_loading.remove(&attachment_id);
                self.host_chat
                    .voice_errors
                    .insert(attachment_id, error.to_owned());
            }
            Quiet::Save { .. } => {
                self.error = Some(format!("Could not save to your media: {error}"))
            }
        }
        true
    }

    fn play_voice(&mut self, attachment_id: &str, samples: &[f32]) {
        self.host_chat.playing = None;
        match voice_clips::Playback::start(samples, self.audio_applied.output_device.clone(), 1.0) {
            Ok(playback) => self.host_chat.playing = Some((attachment_id.to_owned(), playback)),
            Err(error) => self.error = Some(format!("Voice message: {error}")),
        }
    }

    /// A player for voice message attachments. Returns false for other files.
    pub(super) fn voice_attachment_ui(
        &mut self,
        ui: &mut egui::Ui,
        attachment: &Attachment,
    ) -> bool {
        if !voice_clips::is_voice_attachment(attachment) {
            return false;
        }
        let id = attachment.id.clone();
        let playing = self
            .host_chat
            .playing
            .as_ref()
            .filter(|(p, _)| *p == id)
            .map(|(_, p)| p.progress());
        if playing.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        let loading = self.host_chat.voice_loading.contains(&id);
        let mut toggle = false;
        ui.add_space(6.0);
        egui::Frame::none()
            .fill(c_card())
            .stroke(egui::Stroke::new(1.0_f32, c_line()))
            .rounding(16.0)
            .inner_margin(Margin::symmetric(10.0, 6.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let label = if playing.is_some() {
                        "■"
                    } else if loading {
                        "…"
                    } else {
                        "▶"
                    };
                    if ui
                        .add_enabled(
                            !loading,
                            egui::Button::new(label)
                                .min_size(Vec2::splat(28.0))
                                .rounding(14.0),
                        )
                        .on_hover_text(if playing.is_some() {
                            "Stop"
                        } else {
                            "Play voice message"
                        })
                        .clicked()
                    {
                        toggle = true;
                    }
                    let bars: Vec<u8> = self
                        .host_chat
                        .voice
                        .get(&id)
                        .map(|v| v.waveform.clone())
                        .unwrap_or_else(|| vec![40; relay_protocol::voice_clip::WAVEFORM_BARS]);
                    let width = 180.0;
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
                    let step = width / bars.len().max(1) as f32;
                    for (i, level) in bars.iter().enumerate() {
                        let height = 3.0 + 18.0 * (*level as f32 / 255.0);
                        let x = rect.left() + i as f32 * step + step / 2.0;
                        let done =
                            playing.is_some_and(|p| (i as f32 + 0.5) / bars.len() as f32 <= p);
                        ui.painter().line_segment(
                            [
                                Pos2::new(x, rect.center().y - height / 2.0),
                                Pos2::new(x, rect.center().y + height / 2.0),
                            ],
                            egui::Stroke::new(
                                (step * 0.6).max(1.0),
                                if done { c_accent() } else { c_muted() },
                            ),
                        );
                    }
                    let duration = self.host_chat.voice.get(&id).map(|v| v.duration_ms);
                    ui.label(
                        RichText::new(
                            duration.map_or_else(|| "Voice message".to_owned(), duration_label),
                        )
                        .size(font_size(TEXT_CAPTION))
                        .color(c_muted()),
                    );
                });
                if let Some(error) = self.host_chat.voice_errors.get(&id) {
                    ui.label(
                        RichText::new(error)
                            .size(font_size(TEXT_CAPTION))
                            .color(c_bad()),
                    );
                }
            });
        if toggle {
            if playing.is_some() {
                self.host_chat.playing = None;
            } else if let Some(samples) = self.host_chat.voice.get(&id).map(|v| v.samples.clone()) {
                self.play_voice(&id, &samples);
            } else {
                self.host_chat.voice_errors.remove(&id);
                let dir = recordings_dir();
                if std::fs::create_dir_all(&dir).is_ok() {
                    let path = dir.join(format!(
                        "play-{}.{}",
                        crate::network::operation_id(),
                        relay_protocol::voice_clip::EXTENSION
                    ));
                    if self.quiet_download(
                        attachment,
                        path,
                        Quiet::Voice {
                            attachment_id: id.clone(),
                        },
                    ) {
                        self.host_chat.voice_loading.insert(id.clone());
                        self.host_chat.play_when_loaded = Some(id);
                    }
                }
            }
        }
        true
    }

    // ---- Saved media ----------------------------------------------------

    /// Keeps a copy of a chat file in this PC's media folder, as a favorite.
    pub(super) fn save_to_my_media(&mut self, attachment: &Attachment) {
        if std::fs::create_dir_all(&self.host_chat.media_root).is_err() {
            self.error = Some("Relay could not create your media folder.".into());
            return;
        }
        let short: String = attachment
            .id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(8)
            .collect();
        let path = self
            .host_chat
            .media_root
            .join(format!("{short}-{}", safe_file_name(&attachment.name)));
        if path.exists() {
            self.prefs.gifs.save_favorite(path);
            self.save_preferences();
            self.notice = Some(("Already in your media".into(), Instant::now()));
            return;
        }
        self.quiet_download(
            attachment,
            path,
            Quiet::Save {
                name: attachment.name.clone(),
            },
        );
    }

    /// Favoriting a GIPHY GIF also keeps a copy, so the favorite works even if GIPHY drops it.
    pub(super) fn keep_giphy_copy(&mut self, id: &str, url: &str) {
        if std::fs::create_dir_all(&self.host_chat.media_root).is_err() {
            return;
        }
        let path = self
            .host_chat
            .media_root
            .join(format!("giphy-{}.gif", safe_file_name(id)));
        let url = url.to_owned();
        let done = self.host_chat.gif_copies.0.clone();
        let ctx = self.capture_ctx.clone();
        let _ = std::thread::Builder::new()
            .name("relay-gif-copy".into())
            .spawn(move || {
                let _ = done.send(crate::online_gifs::save_copy(&url, &path).map(|()| path));
                ctx.request_repaint();
            });
    }

    // ---- Link previews --------------------------------------------------

    pub(super) fn host_link_preview_ui(&mut self, ui: &mut egui::Ui, message: &Message) {
        if !self.prefs.host_link_previews {
            return;
        }
        if !self
            .bootstrap
            .as_ref()
            .is_some_and(|b| b.chat_features.link_previews())
        {
            return;
        }
        let Some(link) = first_link(&message.content) else {
            return;
        };
        if self.host_chat.previews_for != self.login.url {
            self.host_chat.previews_for = self.login.url.clone();
            self.host_chat.previews.clear();
        }
        match self.host_chat.previews.get_mut(&link) {
            None => {
                if !ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, Vec2::new(80.0, 20.0)))
                {
                    return;
                }
                if self.host_chat.previews.len() >= MAX_PREVIEWS {
                    self.host_chat
                        .previews
                        .retain(|_, s| !matches!(s, PreviewState::Ready(..)));
                }
                let Some(origin) = self.command_origin() else {
                    return;
                };
                if self
                    .network
                    .send(Command::LinkPreview {
                        origin,
                        link: link.clone(),
                    })
                    .is_ok()
                {
                    self.host_chat.previews.insert(link, PreviewState::Pending);
                }
            }
            Some(PreviewState::Ready(preview, image)) => {
                let mut open = false;
                ui.add_space(6.0);
                egui::Frame::none()
                    .fill(c_card())
                    .stroke(egui::Stroke::new(1.0_f32, c_line()))
                    .rounding(6.0)
                    .inner_margin(Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width().min(420.0));
                        if !preview.site_name.is_empty() {
                            ui.label(RichText::new(&preview.site_name).small().color(c_muted()));
                        }
                        if !preview.title.is_empty()
                            && ui
                                .add(
                                    egui::Label::new(
                                        RichText::new(&preview.title).strong().color(c_accent()),
                                    )
                                    .wrap(true)
                                    .sense(Sense::click()),
                                )
                                .on_hover_text(&preview.url)
                                .clicked()
                        {
                            open = true;
                        }
                        if !preview.description.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&preview.description)
                                        .size(font_size(TEXT_CAPTION)),
                                )
                                .wrap(true),
                            );
                        }
                        if let Some(image) = image {
                            let dimensions = image.dimensions();
                            let scale = (ui.available_width().clamp(1.0, 400.0) / dimensions.x)
                                .min(220.0 / dimensions.y)
                                .min(1.0);
                            let size = dimensions * scale;
                            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                            let texture = image.texture_with_autoplay(
                                ui.ctx(),
                                ui.is_rect_visible(rect),
                                self.prefs.reduced_motion,
                                false,
                            );
                            ui.put(rect, egui::Image::new((texture, size)).rounding(4.0));
                        }
                        ui.label(
                            RichText::new("Preview made by your community's host")
                                .size(font_size(10.0))
                                .color(c_muted()),
                        );
                    });
                if open {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(&preview.url));
                }
            }
            Some(_) => {}
        }
    }

    pub(super) fn link_preview_received(
        &mut self,
        url: String,
        link: String,
        result: Result<(LinkPreview, Option<crate::chat_media::DecodedMedia>), String>,
    ) {
        if url != self.host_chat.previews_for {
            return;
        }
        let state = match result {
            Ok((preview, media)) => PreviewState::Ready(preview, media.map(AnimatedImage::new)),
            // Too many previews loading at once: ask again when it is drawn next.
            Err(error) if error == "Busy" => {
                self.host_chat.previews.remove(&link);
                return;
            }
            Err(_) => PreviewState::Failed,
        };
        self.host_chat.previews.insert(link, state);
    }

    // ---- Join sounds ----------------------------------------------------

    /// Called when other members join the voice channel this PC is in.
    /// Returns true when a member's own join sound plays instead of the usual cue.
    pub(super) fn play_join_sound(&mut self, bootstrap: &Bootstrap, joined: &[String]) -> bool {
        if !self.prefs.join_sounds {
            return false;
        }
        if self.host_chat.join_for != self.login.url {
            self.host_chat.join_for = self.login.url.clone();
            self.host_chat.join_sounds.clear();
            self.host_chat.join_pending.clear();
        }
        let Some((user, version)) = joined.iter().find_map(|user| {
            bootstrap
                .assets
                .iter()
                .find(|a| a.kind == "join_sound" && &a.name == user)
                .map(|a| (user.clone(), a.version))
        }) else {
            return false;
        };
        if let Some((cached, samples)) = self.host_chat.join_sounds.get(&user) {
            if *cached == version {
                let samples = samples.clone();
                self.start_join_playback(&samples);
                return true;
            }
        }
        self.host_chat.join_play_requested = Some((user.clone(), version, Instant::now()));
        self.fetch_join_sound(user, version);
        true
    }

    fn fetch_join_sound(&mut self, user_id: String, version: u64) {
        if !self
            .host_chat
            .join_pending
            .insert((user_id.clone(), version))
        {
            return;
        }
        let Some(origin) = self.command_origin() else {
            return;
        };
        if self
            .network
            .send(Command::FetchJoinSound {
                origin,
                user_id: user_id.clone(),
                version,
            })
            .is_err()
        {
            self.host_chat.join_pending.remove(&(user_id, version));
        }
    }

    fn start_join_playback(&mut self, samples: &[f32]) {
        let volume = self.audio_applied.sound_volume * 2.0;
        // A failed join sound is not worth an error banner.
        self.host_chat.join_playback =
            voice_clips::Playback::start(samples, self.audio_applied.output_device.clone(), volume)
                .ok();
    }

    pub(super) fn join_sound_received(
        &mut self,
        url: String,
        user_id: String,
        version: u64,
        result: Result<Vec<u8>, String>,
    ) {
        self.host_chat
            .join_pending
            .remove(&(user_id.clone(), version));
        if url != self.login.url {
            return;
        }
        let Ok(samples) = result
            .and_then(|bytes| VoiceClip::validate_join_sound(&bytes).map_err(str::to_string))
            .and_then(|clip| voice_clips::decode(&clip))
        else {
            return;
        };
        let samples = Arc::new(samples);
        if self.host_chat.join_sounds.len() >= MAX_JOIN_SOUNDS {
            self.host_chat.join_sounds.clear();
        }
        self.host_chat
            .join_sounds
            .insert(user_id.clone(), (version, samples.clone()));
        if self
            .host_chat
            .join_play_requested
            .as_ref()
            .is_some_and(|(user, v, _)| *user == user_id && *v == version)
        {
            self.host_chat.join_play_requested = None;
            self.start_join_playback(&samples);
        }
    }

    /// Settings: this member's own join sound, and whether to hear others'.
    pub(super) fn join_sound_settings_ui(&mut self, ui: &mut egui::Ui) {
        crate::settings_ui::section_heading(
            ui,
            "Join Sounds",
            "A short sound others hear when you join a voice channel, and theirs for you.",
        );
        if crate::settings_ui::switch_row(
            ui,
            "join-sounds",
            "Play Members' Join Sounds",
            "When someone with a join sound enters your voice channel, play it instead of the usual join cue.",
            &mut self.prefs.join_sounds,
        )
        .changed()
        {
            self.defer_preferences();
        }
        let Some(bootstrap) = self.bootstrap.as_ref() else {
            return;
        };
        if !bootstrap
            .capabilities
            .iter()
            .any(|c| c == relay_protocol::chat_features::JOIN_SOUNDS_CAPABILITY)
        {
            crate::settings_ui::description(
                ui,
                "Update this community's server to set your own join sound.",
            );
            return;
        }
        let user_id = bootstrap.user.id.clone();
        let own = bootstrap
            .assets
            .iter()
            .find(|a| a.kind == "join_sound" && a.name == user_id)
            .map(|a| a.version);
        crate::settings_ui::description(
            ui,
            "Choose a WAV file. Relay keeps the first three seconds. Like your avatar, the host of this community can hear it.",
        );
        ui.horizontal(|ui| {
            if ui
                .add(secondary(if own.is_some() {
                    "Replace Join Sound"
                } else {
                    "Choose Join Sound"
                }))
                .clicked()
            {
                if let Some(path) =
                    crate::file_pick::pick(rfd::FileDialog::new().add_filter("WAV audio", &["wav"]))
                {
                    let result = std::fs::metadata(&path)
                        .map_err(|_| "The file could not be read.".to_string())
                        .and_then(|m| {
                            if m.len() > 32 * 1024 * 1024 {
                                Err("Choose a WAV file under 32 MB.".to_string())
                            } else {
                                Ok(())
                            }
                        })
                        .and_then(|()| {
                            std::fs::read(&path)
                                .map_err(|_| "The file could not be read.".to_string())
                        })
                        .and_then(|bytes| voice_clips::join_sound_from_wav(&bytes));
                    match result {
                        Ok(clip) => {
                            use base64::Engine;
                            let encoded = base64::engine::general_purpose::STANDARD.encode(clip);
                            self.admin_request(
                                AdminMethod::Put,
                                format!("/api/assets/join_sound/{user_id}"),
                                serde_json::json!({ "audio_base64": encoded }),
                                "action:join-sound".into(),
                            );
                        }
                        Err(error) => self.error = Some(format!("Join sound: {error}")),
                    }
                }
            }
            if let Some(version) = own {
                if ui.add(secondary("Preview")).clicked() {
                    let user = user_id.clone();
                    match self
                        .host_chat
                        .join_sounds
                        .get(&user)
                        .filter(|(v, _)| *v == version)
                        .map(|(_, s)| s.clone())
                    {
                        Some(samples) => self.start_join_playback(&samples),
                        None => {
                            self.host_chat.join_play_requested =
                                Some((user.clone(), version, Instant::now()));
                            self.fetch_join_sound(user, version);
                        }
                    }
                }
                if ui.add(secondary("Remove")).clicked() {
                    self.admin_request(
                        AdminMethod::Delete,
                        format!("/api/assets/join_sound/{user_id}"),
                        serde_json::Value::Null,
                        "action:join-sound".into(),
                    );
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_use_the_first_visible_web_link() {
        assert_eq!(
            first_link("see https://example.com/a and https://b.example").as_deref(),
            Some("https://example.com/a")
        );
        assert_eq!(
            first_link("`https://code.example` then https://ok.example").as_deref(),
            Some("https://ok.example")
        );
        assert_eq!(first_link("no links here"), None);
    }

    #[test]
    fn saved_file_names_are_plain() {
        assert_eq!(
            safe_file_name("../../evil\\name?.gif"),
            "_.._evil_name_.gif"
        );
        assert_eq!(safe_file_name("..."), "media");
        assert_eq!(duration_label(61_000), "1:01");
    }
}
