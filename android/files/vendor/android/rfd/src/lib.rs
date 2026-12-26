//! The app copies a chosen file to its own folder and gives that path. A file
//! to save is written to the app's own folder too: the path is where Relay
//! writes, and the app offers to put it where the person wants when it is there.
use serde_json::json;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct FileDialog {
    title: String,
    name: String,
    extensions: Vec<String>,
}
impl FileDialog {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }
    pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }
    pub fn set_directory(self, _: impl AsRef<Path>) -> Self {
        self
    }
    pub fn add_filter(mut self, _: impl Into<String>, extensions: &[impl ToString]) -> Self {
        self.extensions.extend(extensions.iter().map(ToString::to_string).filter(|e| e != "*"));
        self
    }
    pub fn pick_file(self) -> Option<PathBuf> {
        self.path("file.pick")
    }
    pub fn save_file(self) -> Option<PathBuf> {
        self.path("file.save")
    }
    /// Relay's data stays in the app's own folder on a phone.
    pub fn pick_folder(self) -> Option<PathBuf> {
        None
    }
    fn path(self, what: &str) -> Option<PathBuf> {
        let answer = phone::ask(what, json!({"title": self.title, "name": self.name, "extensions": self.extensions}))?;
        answer.as_str().map(PathBuf::from)
    }
}
