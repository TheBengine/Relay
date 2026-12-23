//! Remembers the last answer to what Relay fetches every few seconds, and asks
//! the server to send it again only when it has changed. A server which does
//! not know the question sends the whole answer, as before.
use super::*;

/// Enough for the community and its conversations in use.
const ANSWERS: usize = 8;
/// A larger answer is fetched whole each time rather than kept.
const KEPT: usize = 512 * 1024;

struct Answer {
    url: String,
    tag: reqwest::header::HeaderValue,
    body: Vec<u8>,
}

/// Belongs to one signed-in connection, so an answer never outlives it.
#[derive(Default)]
pub(super) struct Known(std::sync::Mutex<std::collections::VecDeque<Answer>>);

/// The server's time, which changes without the answer being news.
const TIME: &str = "relay-time";

impl Known {
    /// The answer, and the server's time where it sends that along.
    pub(super) fn get<T: DeserializeOwned>(
        &self,
        http: &Client,
        request: RequestBuilder,
        limit: usize,
    ) -> Result<(T, Option<u64>), String> {
        let mut request = request.build().map_err(network_error)?;
        let url = request.url().to_string();
        // Taken out while it is in use: two askers never share one answer.
        let known = {
            let mut answers = self.0.lock().unwrap_or_else(|e| e.into_inner());
            answers
                .iter()
                .position(|answer| answer.url == url)
                .and_then(|at| answers.remove(at))
        };
        if let Some(known) = &known {
            request
                .headers_mut()
                .insert(reqwest::header::IF_NONE_MATCH, known.tag.clone());
        }
        let response = http.execute(request).map_err(network_error)?;
        let time = response
            .headers()
            .get(TIME)
            .and_then(|time| time.to_str().ok()?.parse().ok());
        let answer = match known {
            Some(known) if response.status() == reqwest::StatusCode::NOT_MODIFIED => known,
            _ => {
                let response = checked(response)?;
                let tag = response.headers().get(reqwest::header::ETAG).cloned();
                let body = read_bounded(response, limit)?;
                let Some(tag) = tag.filter(|_| body.len() <= KEPT) else {
                    return Ok((read(&body)?, time));
                };
                Answer { url, tag, body }
            }
        };
        let value = read(&answer.body)?;
        let mut answers = self.0.lock().unwrap_or_else(|e| e.into_inner());
        answers.truncate(ANSWERS - 1);
        answers.push_front(answer);
        Ok((value, time))
    }
}

fn read<T: DeserializeOwned>(body: &[u8]) -> Result<T, String> {
    serde_json::from_slice(body)
        .map_err(|_| "The server returned an incompatible response.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// Answers each request with the next text and hands back what was asked.
    fn server(answers: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/api/bootstrap", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            answers
                .into_iter()
                .map(|answer| {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut asked = vec![];
                    let mut byte = [0];
                    while !asked.ends_with(b"\r\n\r\n") {
                        stream.read_exact(&mut byte).unwrap();
                        asked.push(byte[0]);
                    }
                    stream.write_all(answer.as_bytes()).unwrap();
                    String::from_utf8(asked).unwrap().to_ascii_lowercase()
                })
                .collect()
        });
        (url, thread)
    }

    fn full(tag: &str, body: &str) -> String {
        format!("HTTP/1.1 200 OK\r\n{tag}content-length: {}\r\nconnection: close\r\n\r\n{body}", body.len())
    }

    #[test]
    fn an_unchanged_answer_still_tells_the_time() {
        let (url, server) = server(vec![
            full("etag: \"one\"\r\nrelay-time: 100\r\n", "[1]"),
            "HTTP/1.1 304 Not Modified\r\nrelay-time: 105\r\nconnection: close\r\n\r\n".into(),
            // An older server has the time in its text only.
            full("", "[1]"),
        ]);
        let http = Client::builder().no_proxy().build().unwrap();
        let known = Known::default();
        let got = (0..3)
            .map(|_| known.get::<Vec<u32>>(&http, http.get(&url), 1024).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(got, [(vec![1], Some(100)), (vec![1], Some(105)), (vec![1], None)]);
        server.join().unwrap();
    }

    #[test]
    fn an_unchanged_answer_is_read_from_the_last_one() {
        let (url, server) = server(vec![
            full("etag: \"one\"\r\n", "[1]"),
            "HTTP/1.1 304 Not Modified\r\netag: \"one\"\r\nconnection: close\r\n\r\n".into(),
            full("etag: \"two\"\r\n", "[2]"),
            // An older server says nothing about versions.
            full("", "[3]"),
            full("", "[4]"),
        ]);
        let http = Client::builder().no_proxy().build().unwrap();
        let known = Known::default();
        let got = (0..5)
            .map(|_| known.get::<Vec<u32>>(&http, http.get(&url), 1024).unwrap().0[0])
            .collect::<Vec<_>>();
        assert_eq!(got, [1, 1, 2, 3, 4]);
        let asked = server.join().unwrap();
        assert!(!asked[0].contains("if-none-match"));
        assert!(asked[1].contains("if-none-match: \"one\""));
        assert!(asked[2].contains("if-none-match: \"one\""));
        assert!(asked[3].contains("if-none-match: \"two\""));
        assert!(!asked[4].contains("if-none-match"));
    }
}
