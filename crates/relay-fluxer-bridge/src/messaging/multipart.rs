//! The `multipart/form-data` bodies Fluxer's client sends when files go
//! with a request (`payload_json` plus `files[n]`), for example a new forum
//! post with pictures. The bridge does not see request headers, so the
//! boundary is read from the body's first line, as RFC 7578 allows.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilePart {
    pub field: String,
    pub filename: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    /// `payload_json`, or `Null` when there is none.
    pub payload: serde_json::Value,
    pub files: Vec<FilePart>,
}

/// Largest number of parts read; Fluxer sends at most 10 files.
const MAX_PARTS: usize = 32;

pub fn parse(body: &[u8]) -> Option<Form> {
    let first_line_end = find(body, b"\r\n")?;
    let delimiter = &body[..first_line_end];
    if !delimiter.starts_with(b"--") || delimiter.len() < 3 || delimiter.len() > 72 {
        return None;
    }
    let mut separator = b"\r\n".to_vec();
    separator.extend_from_slice(delimiter);
    let mut rest = &body[first_line_end + 2..];
    let mut payload = serde_json::Value::Null;
    let mut files = Vec::new();
    for _ in 0..MAX_PARTS {
        let header_end = find(rest, b"\r\n\r\n")?;
        let headers = std::str::from_utf8(&rest[..header_end]).ok()?;
        let content_start = header_end + 4;
        let content_end = content_start + find(&rest[content_start..], &separator)?;
        let content = &rest[content_start..content_end];
        let mut name = None;
        let mut filename = None;
        let mut content_type = String::from("application/octet-stream");
        for line in headers.split("\r\n") {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            match key.trim().to_ascii_lowercase().as_str() {
                "content-disposition" => {
                    name = parameter(value, "name");
                    filename = parameter(value, "filename");
                }
                "content-type" => content_type = value.trim().to_owned(),
                _ => {}
            }
        }
        let name = name?;
        match filename {
            Some(filename) => files.push(FilePart {
                field: name,
                filename,
                content_type,
                bytes: content.to_vec(),
            }),
            None if name == "payload_json" => payload = serde_json::from_slice(content).ok()?,
            None => {}
        }
        rest = &rest[content_end + separator.len()..];
        if rest.starts_with(b"--") {
            return Some(Form { payload, files });
        }
        rest = rest.strip_prefix(b"\r\n")?;
    }
    None
}

fn parameter(header: &str, wanted: &str) -> Option<String> {
    for part in header.split(';').skip(1) {
        let (key, value) = part.trim().split_once('=')?;
        if key.trim().eq_ignore_ascii_case(wanted) {
            let value = value.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(value);
            return Some(value.replace("\\\"", "\""));
        }
    }
    None
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(parts: &[(&str, Option<&str>, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        for (name, filename, content) in parts {
            out.extend_from_slice(b"------WebKitFormBoundaryAbC\r\n");
            match filename {
                Some(file) => out.extend_from_slice(format!("Content-Disposition: form-data; name=\"{name}\"; filename=\"{file}\"\r\nContent-Type: image/png\r\n\r\n").as_bytes()),
                None => out.extend_from_slice(format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes()),
            }
            out.extend_from_slice(content);
            out.extend_from_slice(b"\r\n");
        }
        out.extend_from_slice(b"------WebKitFormBoundaryAbC--\r\n");
        out
    }

    #[test]
    fn payload_and_files_are_read() {
        let png = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0, 1];
        let form = parse(&body(&[
            ("payload_json", None, br#"{"name":"Desk"}"#),
            ("files[0]", Some("desk.png"), &png),
        ]))
        .unwrap();
        assert_eq!(form.payload["name"], "Desk");
        assert_eq!(
            form.files,
            vec![FilePart {
                field: "files[0]".into(),
                filename: "desk.png".into(),
                content_type: "image/png".into(),
                bytes: png.to_vec()
            }]
        );
    }

    #[test]
    fn broken_bodies_are_refused() {
        let good = body(&[("payload_json", None, b"{}")]);
        assert!(parse(&good).is_some());
        assert!(parse(b"{}").is_none());
        assert!(parse(&good[..good.len() - 30]).is_none(), "cut off");
        assert!(parse(&body(&[("payload_json", None, b"not json")])).is_none());
    }
}
