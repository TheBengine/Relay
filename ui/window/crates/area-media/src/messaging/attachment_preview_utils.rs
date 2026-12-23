// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/AttachmentPreviewUtils.ts

use base::wire::Attachment;

pub const TEXT_PREVIEW_MAX_BYTES: f64 = 128.0 * 1024.0;
pub const TEXT_PREVIEW_COLLAPSED_BYTES: usize = 16 * 1024;

const TEXTUAL_MIME_PREFIXES: [&str; 5] =
    ["text/", "application/json", "application/ld+json", "application/xml", "application/javascript"];
const TEXTUAL_MIME_EXACT: [&str; 6] = [
    "application/x-sh", "application/x-shellscript", "application/x-bash", "application/sql", "application/x-yaml",
    "package/manifest+json",
];
/// Endings of names, and the language they stand for.
const EXTENSIONS: [(&str, &str); 35] = [
    ("txt", "plaintext"), ("md", "markdown"), ("markdown", "markdown"), ("log", "plaintext"), ("json", "json"),
    ("js", "javascript"), ("jsx", "javascript"), ("ts", "typescript"), ("tsx", "typescript"), ("py", "python"),
    ("java", "java"), ("c", "c"), ("cpp", "cpp"), ("h", "cpp"), ("cs", "csharp"), ("css", "css"), ("scss", "scss"),
    ("sass", "scss"), ("html", "xml"), ("htm", "xml"), ("xml", "xml"), ("yml", "yaml"), ("yaml", "yaml"), ("sh", "bash"),
    ("bash", "bash"), ("ps1", "powershell"), ("go", "go"), ("rb", "ruby"), ("php", "php"), ("rust", "rust"),
    ("dockerfile", "dockerfile"), ("sql", "sql"), ("ini", "ini"), ("cfg", "ini"), ("conf", "ini"),
];
const MIME_LANGUAGES: [(&str, &str); 25] = [
    ("application/json", "json"), ("application/ld+json", "json"), ("application/javascript", "javascript"),
    ("application/x-javascript", "javascript"), ("text/javascript", "javascript"),
    ("application/typescript", "typescript"), ("text/typescript", "typescript"), ("text/html", "xml"),
    ("application/xhtml+xml", "xml"), ("application/xml", "xml"), ("text/xml", "xml"), ("text/css", "css"),
    ("application/xml+rss", "xml"), ("application/atom+xml", "xml"), ("application/x-yaml", "yaml"), ("text/yaml", "yaml"),
    ("text/markdown", "markdown"), ("text/x-markdown", "markdown"), ("text/csv", "plaintext"),
    ("application/csv", "plaintext"), ("application/x-sh", "bash"), ("application/x-shellscript", "bash"),
    ("application/x-bash", "bash"), ("application/x-php", "php"), ("application/x-python", "python"),
];

/// `name.split('.').pop().toLowerCase()`: a name without a dot is its own ending.
pub fn extension_of(name: &str) -> String {
    name.rsplit('.').next().unwrap_or_default().to_lowercase()
}

pub fn normalized_type(attachment: &Attachment) -> String {
    let kind = attachment.content_type.value().map(|kind| kind.to_lowercase()).unwrap_or_default();
    kind.split(';').next().unwrap_or_default().trim().to_owned()
}

fn is_textual_attachment(attachment: &Attachment) -> bool {
    if attachment.url.value().is_none_or(|url| url.is_empty()) || attachment.expired.or(false) {
        return false;
    }
    let kind = normalized_type(attachment);
    let extension = extension_of(&attachment.filename);
    TEXTUAL_MIME_PREFIXES.iter().any(|prefix| kind.starts_with(prefix))
        || TEXTUAL_MIME_EXACT.contains(&kind.as_str())
        || extension == "csv"
        || EXTENSIONS.iter().any(|(known, _)| *known == extension)
}

pub fn get_language_from_attachment(attachment: &Attachment) -> Option<&'static str> {
    let find = |list: &[(&str, &'static str)], name: &str| list.iter().find(|(known, _)| *known == name).map(|(_, to)| *to);
    let extension = extension_of(&attachment.filename);
    if extension == "csv" {
        return Some("plaintext");
    }
    find(&EXTENSIONS, &extension).or_else(|| match normalized_type(attachment).as_str() {
        "application/x-ruby" => Some("ruby"),
        kind => find(&MIME_LANGUAGES, kind),
    })
}

pub fn should_preview_attachment(attachment: &Attachment) -> bool {
    is_textual_attachment(attachment) && attachment.size <= TEXT_PREVIEW_MAX_BYTES
}
