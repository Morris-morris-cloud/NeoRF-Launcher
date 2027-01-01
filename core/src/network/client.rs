use std::sync::OnceLock;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::NeoRFError;

#[derive(Debug, Clone)]
pub struct NeoRFHttpClient {
    inner: reqwest::Client,
}

#[derive(Debug, Clone)]
pub struct NeoRFResponse {
    pub status: u16,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct NeoRFRawResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl NeoRFHttpClient {
    pub fn new() -> Result<Self, NeoRFError> {
        static NEORF_SHARED: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
        let shared = NEORF_SHARED.get_or_init(|| {
            reqwest::Client::builder()
                .user_agent(crate::brand::NEORF_USER_AGENT)
                .connect_timeout(std::time::Duration::from_secs(10))
                .read_timeout(std::time::Duration::from_secs(12))
                .pool_idle_timeout(std::time::Duration::from_secs(300))
                .tcp_nodelay(true)
                .build()
                .map_err(|error| error.to_string())
        });
        match shared {
            Ok(inner) => Ok(Self {
                inner: inner.clone(),
            }),
            Err(message) => Err(NeoRFError::Build(message.clone())),
        }
    }

    pub fn from_reqwest(inner: reqwest::Client) -> Self {
        Self { inner }
    }

    pub fn without_redirects() -> Result<Self, NeoRFError> {
        let inner = reqwest::Client::builder()
            .user_agent(crate::brand::NEORF_USER_AGENT)
            .connect_timeout(std::time::Duration::from_secs(10))
            .read_timeout(std::time::Duration::from_secs(12))
            .pool_idle_timeout(std::time::Duration::from_secs(300))
            .tcp_nodelay(true)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| NeoRFError::Build(error.to_string()))?;
        Ok(Self { inner })
    }

    pub fn inner(&self) -> &reqwest::Client {
        &self.inner
    }

    pub async fn head(&self, url: &str, timeout: std::time::Duration) -> Option<u64> {
        let response = self.inner.head(url).timeout(timeout).send().await.ok()?;
        if response.status().as_u16() != 200 {
            return None;
        }
        Some(response.content_length().unwrap_or(0))
    }

    pub async fn get(&self, url: &str, bearer: Option<&str>) -> Result<NeoRFResponse, NeoRFError> {
        let mut request = self.inner.get(url).header("Accept", "application/json");
        // `read_timeout` covers header reads and body reads independently.
        // A CDN that accepts the socket but never sends headers would
        // otherwise wait forever before the body layer is even reached.
        if let Some(token) = bearer {
            request = request.bearer_auth(token);
        }
        Self::collect(request).await
    }

    pub async fn post_json<B: Serialize + ?Sized>(
        &self,
        url: &str,
        body: &B,
        bearer: Option<&str>,
    ) -> Result<NeoRFResponse, NeoRFError> {
        let mut request = self
            .inner
            .post(url)
            .header("Accept", "application/json")
            .json(body);
        if let Some(token) = bearer {
            request = request.bearer_auth(token);
        }
        Self::collect(request).await
    }

    pub async fn post_form(
        &self,
        url: &str,
        form: &[(&str, &str)],
    ) -> Result<NeoRFResponse, NeoRFError> {
        let request = self
            .inner
            .post(url)
            .header("Accept", "application/json")
            .form(form);
        Self::collect(request).await
    }

    pub async fn get_raw(
        &self,
        url: &str,
        max_bytes: usize,
    ) -> Result<NeoRFRawResponse, NeoRFError> {
        let request = self.inner.get(url).header("Accept", "application/json");
        Self::collect_raw(request, max_bytes).await
    }

    pub async fn post_json_raw<B: Serialize + ?Sized>(
        &self,
        url: &str,
        body: &B,
        max_bytes: usize,
    ) -> Result<NeoRFRawResponse, NeoRFError> {
        let request = self
            .inner
            .post(url)
            .header("Accept", "application/json")
            .json(body);
        Self::collect_raw(request, max_bytes).await
    }

    pub async fn get_bytes(
        &self,
        url: &str,
        max_bytes: usize,
    ) -> Result<NeoRFRawResponse, NeoRFError> {
        let request = self.inner.get(url);
        Self::collect_raw(request, max_bytes).await
    }

    async fn collect(request: reqwest::RequestBuilder) -> Result<NeoRFResponse, NeoRFError> {
        let response = request.send().await?;
        let status = response.status().as_u16();
        let body = response.text().await?;
        Ok(NeoRFResponse { status, body })
    }

    async fn collect_raw(
        request: reqwest::RequestBuilder,
        max_bytes: usize,
    ) -> Result<NeoRFRawResponse, NeoRFError> {
        let mut response = request.send().await?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                value
                    .to_str()
                    .ok()
                    .map(|value| (name.as_str().to_owned(), value.to_owned()))
            })
            .collect();
        if response
            .content_length()
            .is_some_and(|length| length > max_bytes as u64)
        {
            return Err(NeoRFError::Invalid {
                message: format!("响应超过 {max_bytes} 字节限制"),
            });
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if body.len().saturating_add(chunk.len()) > max_bytes {
                return Err(NeoRFError::Invalid {
                    message: format!("响应超过 {max_bytes} 字节限制"),
                });
            }
            body.extend_from_slice(&chunk);
        }
        Ok(NeoRFRawResponse {
            status,
            headers,
            body,
        })
    }
}

impl NeoRFRawResponse {
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn json<T: DeserializeOwned>(&self) -> Result<T, NeoRFError> {
        Ok(serde_json::from_slice(&self.body)?)
    }

    pub fn text(&self) -> Result<&str, NeoRFError> {
        std::str::from_utf8(&self.body).map_err(|error| NeoRFError::Build(error.to_string()))
    }
}

impl NeoRFResponse {
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn json<T: DeserializeOwned>(&self) -> Result<T, NeoRFError> {
        Ok(serde_json::from_str(&self.body)?)
    }
}
