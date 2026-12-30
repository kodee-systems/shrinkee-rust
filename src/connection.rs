use reqwest::header::{HeaderMap, AUTHORIZATION, CONTENT_TYPE, USER_AGENT};
use reqwest::multipart::{Form, Part};
use reqwest::{Method, RequestBuilder};

use crate::error::{header, ApiError};
use crate::file::LoadedFile;
use crate::job::Job;
use crate::results::ImageResult;
use crate::retry;

const AGENT: &str = concat!("shrinkee-rust/", env!("CARGO_PKG_VERSION"));

/// Sends HTTP requests to the API with the key, and retries those that may succeed later.
pub(crate) struct Connection {
    pub api_key: String,
    pub base_url: String,
    pub http: reqwest::Client,
}

impl Connection {
    pub fn require_key(&self) -> Result<(), ApiError> {
        if self.api_key.is_empty() {
            return Err(ApiError::new(401, "MISSING_API_KEY", "API key is required"));
        }
        Ok(())
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.http
            .request(method, format!("{}{path}", self.base_url))
            .header(AUTHORIZATION, format!("Bearer {}", self.api_key))
            .header(USER_AGENT, AGENT)
    }

    /// One attempt of a GET request. It returns the headers and the body of a 200 answer.
    pub async fn get(&self, path: &str) -> Result<(HeaderMap, Vec<u8>), ApiError> {
        deliver(self.request(Method::GET, path)).await
    }

    /// Sends an image, with up to `retries` extra attempts.
    pub async fn post_image(
        &self,
        job: &Job,
        file: &LoadedFile,
        idempotency_key: &str,
        retries: u32,
    ) -> Result<ImageResult, ApiError> {
        let mut attempt = 0;
        loop {
            match self.post_once(job, file, idempotency_key).await {
                Err(error) if attempt < retries && retry::is_transient(&error) => {
                    tokio::time::sleep(retry::delay(&error, attempt)).await;
                    attempt += 1;
                }
                outcome => return outcome,
            }
        }
    }

    async fn post_once(&self, job: &Job, file: &LoadedFile, idempotency_key: &str) -> Result<ImageResult, ApiError> {
        let part = Part::stream_with_length(file.data.clone(), file.data.len() as u64)
            .file_name(file.name.clone())
            .mime_str("application/octet-stream")
            .map_err(|cause| ApiError::invalid(cause.to_string()))?;
        let form = job
            .fields
            .iter()
            .fold(Form::new().part("file", part), |form, (name, value)| {
                form.text(*name, value.clone())
            });
        let request = self
            .request(Method::POST, job.path)
            .header("Idempotency-Key", idempotency_key)
            .multipart(form);
        let (headers, data) = deliver(request).await?;
        let content_type = header(&headers, CONTENT_TYPE.as_str()).unwrap_or_default();
        let media_type = content_type.split(';').next().unwrap_or_default().trim();
        let kept = header(&headers, "x-shrinkee-result").unwrap_or_default();
        Ok(ImageResult {
            data,
            content_type: match media_type {
                "" => "application/octet-stream".into(),
                other => other.into(),
            },
            request_id: header(&headers, "x-request-id"),
            original_kept: kept.trim().eq_ignore_ascii_case("original-kept"),
        })
    }
}

/// Sends one request and reads the whole answer. An answer that breaks off is a network error.
async fn deliver(request: RequestBuilder) -> Result<(HeaderMap, Vec<u8>), ApiError> {
    let response = request.send().await.map_err(ApiError::network)?;
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let body = response.bytes().await.map_err(ApiError::network)?;
    if status != 200 {
        return Err(ApiError::from_response(status, &headers, &body));
    }
    Ok((headers, body.into()))
}
