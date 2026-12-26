use std::{borrow::Cow, fmt};

#[derive(Debug)]
pub struct Error;
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the clipboard is not available")
    }
}
impl std::error::Error for Error {}

pub struct Clipboard;
impl Clipboard {
    pub fn new() -> Result<Self, Error> {
        Ok(Self)
    }
    pub fn get_text(&mut self) -> Result<String, Error> {
        let text = phone::ask("clipboard.read", ().into()).ok_or(Error)?;
        text.as_str().map(str::to_owned).ok_or(Error)
    }
    pub fn set_text<'a>(&mut self, text: impl Into<Cow<'a, str>>) -> Result<(), Error> {
        phone::ask("clipboard.write", text.into().into_owned().into()).map(drop).ok_or(Error)
    }
}
