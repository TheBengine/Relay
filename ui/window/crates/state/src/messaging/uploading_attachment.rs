// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/models/UploadingAttachment.ts

use crate::Message;
use base::wire::{Attachment, Field};
use base::{tr, Id, Str};

const DEFAULT_CONTENT_TYPE: &str = "application/octet-stream";
/// `uploading` in the source; no attachment of a server has this number.
const PLACEHOLDER_ID: Id = Id(0);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UploadingAttachmentDescriptor {
    pub filename: Str,
    pub title: Option<Str>,
    pub size: f64,
    pub content_type: Option<Str>,
}

/// What stands in a message while its files are on their way.
pub struct UploadingAttachment;

impl UploadingAttachment {
    pub fn from_descriptor(descriptor: UploadingAttachmentDescriptor) -> Attachment {
        Attachment {
            id: PLACEHOLDER_ID,
            filename: descriptor.filename,
            title: descriptor.title.map_or(Field::Absent, Field::Is),
            size: descriptor.size,
            url: Field::Null,
            proxy_url: Field::Null,
            content_type: Field::Is(
                descriptor.content_type.filter(|kind| !kind.is_empty()).unwrap_or(Str::Static(DEFAULT_CONTENT_TYPE)),
            ),
            flags: 0,
            ..Default::default()
        }
    }

    /// One for all of them; of each file its name, size and type.
    pub fn from_files(files: &[(Str, f64, Option<Str>)]) -> Option<Attachment> {
        let (name, _, kind) = files.first()?;
        let size = files.iter().map(|(_, size, _)| size).sum();
        Some(Self::from_descriptor(match files.len() {
            1 => UploadingAttachmentDescriptor { filename: name.clone(), title: Some(name.clone()), size, content_type: kind.clone() },
            count => UploadingAttachmentDescriptor { filename: format_uploading_attachment_summary(count), size, ..Default::default() },
        }))
    }

    pub fn is(attachment: &Attachment) -> bool {
        let empty = |url: &Field<Str>| url.value().is_none_or(|url| url.is_empty());
        attachment.id == PLACEHOLDER_ID && empty(&attachment.url) && empty(&attachment.proxy_url)
    }

    pub fn is_in_sending_message(message: &Message) -> bool {
        message.is_sending()
            && message.nonce.as_deref().and_then(Id::parse) == Some(message.id)
            && message.attachments.iter().any(Self::is)
    }
}

/// `formatUploadingAttachmentSummary`
pub fn format_uploading_attachment_summary(count: usize) -> Str {
    tr!("Uploading {count, plural, one {# file} other {# files}}", count = count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_file_keeps_its_name_and_several_are_counted() {
        let file = |name: &'static str, size| (Str::from(name), size, Some(Str::from("image/png")));
        let one = UploadingAttachment::from_files(&[file("a.png", 5.0)]).unwrap();
        assert_eq!((&*one.filename, one.size, one.content_type.cloned().as_deref()), ("a.png", 5.0, Some("image/png")));
        let two = UploadingAttachment::from_files(&[file("a.png", 5.0), file("b.png", 7.0)]).unwrap();
        assert_eq!((&*two.filename, two.size, two.title.is_absent()), ("Uploading 2 files", 12.0, true));
        assert_eq!(two.content_type.cloned().as_deref(), Some(DEFAULT_CONTENT_TYPE));
        assert!(UploadingAttachment::is(&two) && UploadingAttachment::from_files(&[]).is_none());
        assert!(!UploadingAttachment::is(&Attachment { url: Field::Is("x".into()), ..two }));
    }
}
