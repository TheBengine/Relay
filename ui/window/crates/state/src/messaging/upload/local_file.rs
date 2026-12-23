// SPDX-License-Identifier: AGPL-3.0-or-later

use base::Str;

/// A `File` of the browser with what is asked of it all the time. Tests have none inside.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocalFile {
    pub name: Str,
    /// Bytes.
    pub size: f64,
    /// Its MIME type; empty when the browser does not know.
    pub kind: Str,
    pub file: Option<web_sys::File>,
}

impl LocalFile {
    pub fn new(file: web_sys::File) -> Self {
        Self { name: file.name().into(), size: file.size(), kind: file.type_().into(), file: Some(file) }
    }

    /// `Array.from(files)`
    pub fn list(files: &web_sys::FileList) -> Vec<Self> {
        (0..files.length()).filter_map(|at| files.get(at)).map(Self::new).collect()
    }

    pub fn slice(&self, start: f64, end: f64) -> Option<web_sys::Blob> {
        self.file.as_ref()?.slice_with_f64_and_f64(start, end).ok()
    }
}
