//! The webhook URL lets anyone post in one Discord channel. It is kept in a
//! private file on this host, never in the community database, so it does not
//! travel to a co-host's copy or a database backup.
use relay_protocol::discord_live::{webhook_url, WebhookUrl};
use std::io::Write;
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

const FILE: &str = "webhook.url";
/// An explicit removal also retires `RELAY_DISCORD_WEBHOOK_URL`, as removing
/// the bot token on the host retires its environment variable.
const REMOVED: &str = "removed";

enum Loaded {
    Unloaded,
    Absent,
    Removed,
    Saved(WebhookUrl),
    Damaged,
}

pub(crate) struct Store {
    folder: PathBuf,
    loaded: Loaded,
    environment: Option<WebhookUrl>,
    revision: u64,
}

fn canonical(url: &WebhookUrl) -> Zeroizing<String> {
    Zeroizing::new(format!(
        "https://discord.com/api/webhooks/{}/{}",
        url.id, url.token
    ))
}

impl Store {
    pub(crate) fn open(data: &Path) -> Self {
        Self {
            folder: data.join("discord-live"),
            loaded: Loaded::Unloaded,
            environment: None,
            revision: 0,
        }
    }

    pub(crate) fn environment(&mut self, value: Option<String>) {
        self.environment = value.as_deref().and_then(webhook_url);
    }

    fn load(&mut self) {
        if !matches!(self.loaded, Loaded::Unloaded) {
            return;
        }
        let path = self.folder.join(FILE);
        self.loaded = match std::fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Loaded::Absent,
            Ok(m) if m.is_file() && m.len() <= 512 => match std::fs::read_to_string(&path) {
                Ok(text) if text.trim() == REMOVED => Loaded::Removed,
                Ok(text) => {
                    webhook_url(&Zeroizing::new(text)).map_or(Loaded::Damaged, Loaded::Saved)
                }
                Err(_) => Loaded::Damaged,
            },
            _ => Loaded::Damaged,
        };
    }

    /// The saved URL wins over `RELAY_DISCORD_WEBHOOK_URL`. The number changes
    /// with every save or removal, so a running carrier picks up the change.
    pub(crate) fn current(&mut self) -> (Option<WebhookUrl>, u64) {
        self.load();
        let url = match &self.loaded {
            Loaded::Saved(url) => Some(url.clone()),
            Loaded::Absent => self.environment.clone(),
            _ => None,
        };
        (url, self.revision)
    }

    fn write(&mut self, content: &str) -> std::io::Result<()> {
        crate::handover_target::private_directory(&self.folder)
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        let pending = self.folder.join(format!("{FILE}.new"));
        let _ = std::fs::remove_file(&pending);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&pending)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&pending, self.folder.join(FILE))?;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub(crate) fn save(&mut self, url: &WebhookUrl) -> std::io::Result<()> {
        self.write(&canonical(url))?;
        self.loaded = Loaded::Saved(url.clone());
        Ok(())
    }

    pub(crate) fn remove(&mut self) -> std::io::Result<()> {
        self.write(REMOVED)?;
        self.loaded = Loaded::Removed;
        self.environment = None;
        Ok(())
    }
}
