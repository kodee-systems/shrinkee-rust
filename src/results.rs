use std::fmt;

use serde_json::Value;

use crate::error::ApiError;

/// The image from one successful call.
#[derive(Clone)]
#[non_exhaustive]
pub struct ImageResult {
    /// The image.
    pub data: Vec<u8>,
    /// The media type of the image, for example `image/webp`.
    pub content_type: String,
    /// The ID of the request. Include it when you contact support.
    pub request_id: Option<String>,
    /// True when the original came back and was not billed.
    pub original_kept: bool,
}

/// The size of the image is shown, not its bytes: logging a result must not print the picture.
impl fmt::Debug for ImageResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageResult")
            .field("data", &format_args!("{} bytes", self.data.len()))
            .field("content_type", &self.content_type)
            .field("request_id", &self.request_id)
            .field("original_kept", &self.original_kept)
            .finish()
    }
}

/// What happened to one file of [`Client::process_many`](crate::Client::process_many).
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct FileResult {
    /// Your own ID, else the path, else the position in the input.
    pub id: String,
    /// The new image, or why there is none.
    pub result: Result<ImageResult, ApiError>,
}

/// Who an API key belongs to.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Whoami {
    /// The user who owns the key.
    pub user_id: String,
    /// The key itself, by its ID.
    pub api_key_id: String,
    /// The account that pays.
    pub account_id: String,
    /// The name of the organization.
    pub organization: String,
    /// The workspace of the key.
    pub workspace_id: String,
    /// The name of the workspace, or its ID when it has no name.
    pub workspace_name: String,
}

impl Whoami {
    /// Reads the answer of `GET /v1/whoami`. `None` when it is not a JSON object.
    pub(crate) fn parse(body: &[u8]) -> Option<Self> {
        let payload: Value = serde_json::from_slice(body).ok()?;
        let object = payload.as_object()?;
        let text = |name: &str| object.get(name).and_then(Value::as_str).unwrap_or_default().to_string();
        let workspace_id = text("workspaceId");
        let workspace_name = Some(text("workspaceName")).filter(|name| !name.is_empty());
        Some(Self {
            user_id: text("userId"),
            api_key_id: text("apiKeyId"),
            account_id: text("accountId"),
            organization: text("organization"),
            workspace_name: workspace_name.unwrap_or_else(|| workspace_id.clone()),
            workspace_id,
        })
    }
}
