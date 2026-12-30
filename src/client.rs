use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use crate::connection::Connection;
use crate::error::{header, ApiError};
use crate::file::File;
use crate::job::Job;
use crate::options::{ProcessOptions, ResizeOptions};
use crate::results::{ImageResult, Whoami};

const DEFAULT_BASE_URL: &str = "https://api.shrinkee.com";
const RETRIES: u32 = 2;
const RETRIES_OF_MANY: u32 = 5;

/// A client of the Shrinkee API. Cloning it is cheap and the clones share their connections.
#[derive(Clone)]
pub struct Client {
    connection: Arc<Connection>,
    retries: u32,
    retries_of_many: u32,
}

/// The settings of a [`Client`], made by [`Client::builder`].
#[must_use]
pub struct ClientBuilder {
    api_key: String,
    base_url: String,
    max_retries: Option<u32>,
    timeout: Duration,
    http_client: Option<reqwest::Client>,
}

impl ClientBuilder {
    /// The address of the API. Default: `https://api.shrinkee.com`.
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }

    /// Extra attempts after the first. Default: 2 for one image, 5 for each file of many.
    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = Some(max_retries);
        self
    }

    /// The time limit of one attempt. Default: 60 seconds. Not used with [`Self::http_client`].
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Your own HTTP client, with its time limits and proxies: a [`reqwest::Client`] of `reqwest` 0.13.
    pub fn http_client(mut self, http_client: reqwest::Client) -> Self {
        self.http_client = Some(http_client);
        self
    }

    /// Creates the client.
    ///
    /// # Errors
    ///
    /// When the HTTP client cannot be created.
    pub fn build(self) -> Result<Client, ApiError> {
        let http = match self.http_client {
            Some(client) => client,
            None => reqwest::Client::builder()
                .timeout(self.timeout)
                .build()
                .map_err(ApiError::network)?,
        };
        let base_url = match self.base_url.trim_end_matches('/') {
            "" => DEFAULT_BASE_URL,
            other => other,
        };
        Ok(Client {
            connection: Arc::new(Connection {
                api_key: self.api_key.trim().to_string(),
                base_url: base_url.to_string(),
                http,
            }),
            retries: self.max_retries.unwrap_or(RETRIES),
            retries_of_many: self.max_retries.unwrap_or(RETRIES_OF_MANY),
        })
    }
}

/// The key is left out, so that logging a builder never shows it.
impl fmt::Debug for ClientBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientBuilder")
            .field("base_url", &self.base_url)
            .field("max_retries", &self.max_retries)
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

/// The key is left out, so that logging a client never shows it.
impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("base_url", &self.connection.base_url)
            .finish_non_exhaustive()
    }
}

impl Client {
    /// A client with the default settings.
    ///
    /// # Panics
    ///
    /// When the HTTP client cannot be created, as [`reqwest::Client::new`] does.
    pub fn new(api_key: impl Into<String>) -> Self {
        Self::builder(api_key).build().expect("the default HTTP client")
    }

    /// Starts a client with settings other than the defaults.
    pub fn builder(api_key: impl Into<String>) -> ClientBuilder {
        ClientBuilder {
            api_key: api_key.into(),
            base_url: DEFAULT_BASE_URL.into(),
            max_retries: None,
            timeout: Duration::from_secs(60),
            http_client: None,
        }
    }

    /// Compresses an image or converts it (`POST /v1/process`).
    ///
    /// # Errors
    ///
    /// When an option or the file is refused, or the call fails.
    pub async fn process(&self, file: File, options: ProcessOptions) -> Result<ImageResult, ApiError> {
        let job = Job::process("/v1/process", &options)?;
        self.send(&job, file, options.idempotency_key, self.retries, None).await
    }

    /// The same as [`Self::process`], on `POST /v1/optimize`.
    ///
    /// # Errors
    ///
    /// When an option or the file is refused, or the call fails.
    pub async fn optimize(&self, file: File, options: ProcessOptions) -> Result<ImageResult, ApiError> {
        let job = Job::process("/v1/optimize", &options)?;
        self.send(&job, file, options.idempotency_key, self.retries, None).await
    }

    /// Resizes an image and never enlarges it (`POST /v1/resize`).
    ///
    /// # Errors
    ///
    /// When an option or the file is refused, or the call fails.
    pub async fn resize(&self, file: File, options: ResizeOptions) -> Result<ImageResult, ApiError> {
        let job = Job::resize(&options)?;
        self.send(&job, file, options.idempotency_key, self.retries, None).await
    }

    /// Tells who the API key belongs to (`GET /v1/whoami`). It is not retried.
    ///
    /// # Errors
    ///
    /// When the call fails.
    pub async fn whoami(&self) -> Result<Whoami, ApiError> {
        self.connection.require_key()?;
        let (headers, body) = self.connection.get("/v1/whoami").await?;
        Whoami::parse(&body).ok_or_else(|| {
            let mut error = ApiError::new(200, "INVALID_RESPONSE", "whoami response was not JSON");
            error.request_id = header(&headers, "x-request-id");
            error
        })
    }

    /// How many extra attempts a file of `process_many` gets.
    pub(crate) fn retries_of_many(&self) -> u32 {
        self.retries_of_many
    }

    pub(crate) async fn send(
        &self,
        job: &Job,
        file: File,
        idempotency_key: Option<String>,
        retries: u32,
        max_bytes: Option<u64>,
    ) -> Result<ImageResult, ApiError> {
        self.connection.require_key()?;
        let key = checked_key(idempotency_key)?;
        let file = file.load(max_bytes).await?;
        self.connection.post_image(job, &file, &key, retries).await
    }
}

/// The caller's idempotency key after a length check, or a new one.
fn checked_key(key: Option<String>) -> Result<String, ApiError> {
    match key {
        None => Ok(uuid::Uuid::new_v4().to_string()),
        Some(key) if (8..=128).contains(&key.len()) => Ok(key),
        Some(_) => Err(ApiError::new(
            400,
            "INVALID_IDEMPOTENCY_KEY",
            "Idempotency-Key must be 8–128 characters",
        )),
    }
}
