use super::{Publisher, Result, MAX_INSTALLER, MAX_METADATA};
use async_trait::async_trait;
use futures_util::{StreamExt, TryStreamExt};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tough::{Transport, TransportError, TransportErrorKind, TransportStream};
use url::Url;

pub(super) fn base_url(value: &str) -> Result<Url> {
    let url = Url::parse(value).map_err(|e| e.to_string())?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.path().ends_with('/')
    {
        return Err("Updates require a bundled HTTPS publisher address.".into());
    }
    Ok(url)
}
fn allowed(url: &Url, base: &Url) -> bool {
    url.scheme() == "https"
        && url.origin() == base.origin()
        && url.path().starts_with(base.path())
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
}

#[derive(Clone, Debug)]
pub(super) struct HttpTransport {
    client: reqwest::Client,
    metadata: Url,
    targets: Url,
}
impl HttpTransport {
    pub fn new(publisher: &Publisher) -> Result<Self> {
        super::initialize_tls_provider();
        let client = Self::builder().build().map_err(|e| e.to_string())?;
        Ok(Self {
            client,
            metadata: publisher.metadata.clone(),
            targets: publisher.targets.clone(),
        })
    }
    fn builder() -> reqwest::ClientBuilder {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .connect_timeout(Duration::from_secs(10))
            // No total limit per request: a 300 MB installer takes longer than any
            // fixed time on a slow connection. A silent connection still ends the
            // request; the engine bounds metadata and installer downloads overall.
            .read_timeout(Duration::from_secs(30))
            .user_agent(concat!("Relay-Updater/", env!("CARGO_PKG_VERSION")))
    }
    #[cfg(test)]
    pub(super) fn with_fixture_certificate(publisher: &Publisher, der: &[u8]) -> Result<Self> {
        let mut transport = Self::new(publisher)?;
        transport.client = Self::builder()
            .add_root_certificate(reqwest::Certificate::from_der(der).map_err(|e| e.to_string())?)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(transport)
    }
}
/// A transport that can continue a file from the bytes already on disk.
#[async_trait]
pub(super) trait Source: Transport {
    /// The file from `offset` on. The answer says where its bytes really
    /// start: zero when the server sent the whole file again.
    async fn fetch_from(
        &self,
        url: Url,
        offset: u64,
    ) -> std::result::Result<(u64, TransportStream), TransportError> {
        let _ = offset;
        Ok((0, self.fetch(url).await?))
    }
}
#[async_trait]
impl Transport for HttpTransport {
    async fn fetch(&self, url: Url) -> std::result::Result<TransportStream, TransportError> {
        Ok(self.request(url, 0).await?.1)
    }
}
#[async_trait]
impl Source for HttpTransport {
    async fn fetch_from(
        &self,
        url: Url,
        offset: u64,
    ) -> std::result::Result<(u64, TransportStream), TransportError> {
        self.request(url, offset).await
    }
}
/// The first byte of a `Content-Range: bytes 100-199/200` answer.
fn range_start(value: &str) -> Option<u64> {
    value.strip_prefix("bytes ")?.split_once('-')?.0.parse().ok()
}
impl HttpTransport {
    async fn request(
        &self,
        url: Url,
        offset: u64,
    ) -> std::result::Result<(u64, TransportStream), TransportError> {
        let max = if allowed(&url, &self.metadata) {
            MAX_METADATA
        } else if allowed(&url, &self.targets) {
            MAX_INSTALLER
        } else {
            return Err(TransportError::new(
                TransportErrorKind::UnsupportedUrlScheme,
                &url,
            ));
        };
        let mut request = self.client.get(url.clone());
        if offset > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={offset}-"));
        }
        let response = request
            .send()
            .await
            .map_err(|e| TransportError::new_with_cause(TransportErrorKind::Other, &url, e))?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(TransportError::new(TransportErrorKind::FileNotFound, &url));
        }
        let start = if response.status() == reqwest::StatusCode::OK {
            0
        } else if offset > 0
            && response.status() == reqwest::StatusCode::PARTIAL_CONTENT
            && response
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|value| value.to_str().ok())
                .and_then(range_start)
                == Some(offset)
        {
            offset
        } else {
            return Err(TransportError::new(TransportErrorKind::Other, &url));
        };
        if response
            .content_length()
            .is_some_and(|length| length.saturating_add(start) > max)
        {
            return Err(TransportError::new(TransportErrorKind::Other, &url));
        }
        let mut count = start;
        let stream = response.bytes_stream().map(move |result| {
            let bytes = result
                .map_err(|e| TransportError::new_with_cause(TransportErrorKind::Other, &url, e))?;
            count = count.saturating_add(bytes.len() as u64);
            if count > max {
                return Err(TransportError::new(TransportErrorKind::Other, &url));
            }
            Ok(bytes)
        });
        Ok((start, Box::pin(stream)))
    }
}

#[derive(Debug, Clone)]
pub(super) struct RootRecorder<T> {
    inner: T,
    base: Url,
    roots: Arc<Mutex<BTreeMap<u64, Vec<u8>>>>,
}
impl<T> RootRecorder<T> {
    pub fn new(inner: T, base: Url, roots: Arc<Mutex<BTreeMap<u64, Vec<u8>>>>) -> Self {
        Self { inner, base, roots }
    }
}
#[async_trait]
impl<T: Transport + Clone + 'static> Transport for RootRecorder<T> {
    async fn fetch(&self, url: Url) -> std::result::Result<TransportStream, TransportError> {
        let mut stream = self.inner.fetch(url.clone()).await?;
        let name = url.path().strip_prefix(self.base.path()).unwrap_or("");
        let version = name
            .strip_suffix(".root.json")
            .and_then(|s| s.parse::<u64>().ok());
        if !allowed(&url, &self.base) || version.is_none() {
            return Ok(stream);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = stream.try_next().await? {
            if bytes.len() as u64 + chunk.len() as u64 > MAX_METADATA {
                return Err(TransportError::new(TransportErrorKind::Other, &url));
            }
            bytes.extend_from_slice(&chunk);
        }
        self.roots
            .lock()
            .map_err(|_| TransportError::new(TransportErrorKind::Other, &url))?
            .insert(version.unwrap(), bytes.clone());
        Ok(Box::pin(futures_util::stream::iter([Ok(bytes.into())])))
    }
}
