use std::io::Read;
use std::path::{Path, PathBuf};

use bytes::Bytes;

use crate::error::ApiError;

/// Where the bytes of an image come from.
pub enum Body {
    /// A file on disk.
    Path(PathBuf),
    /// An image in memory.
    Bytes(Vec<u8>),
    /// A reader. It is read to its end on a thread that may block.
    Read(Box<dyn Read + Send>),
}

/// One image to send.
pub struct File {
    /// Your own ID for this file, repeated in [`FileResult::id`](crate::FileResult).
    pub id: Option<String>,
    /// The file name to send. Default: the name in the path.
    pub name: Option<String>,
    /// The image.
    pub body: Body,
}

/// The bytes and the name of one image, read before the first attempt.
pub(crate) struct LoadedFile {
    pub data: Bytes,
    pub name: String,
}

impl File {
    /// A file on disk.
    pub fn path(path: impl Into<PathBuf>) -> Self {
        Self::from(Body::Path(path.into()))
    }

    /// An image in memory.
    pub fn bytes(bytes: impl Into<Vec<u8>>) -> Self {
        Self::from(Body::Bytes(bytes.into()))
    }

    /// The caller's ID, else the path, else the position in the input.
    pub(crate) fn result_id(&self, position: usize) -> String {
        match (&self.id, &self.body) {
            (Some(id), _) => id.clone(),
            (None, Body::Path(path)) => path.display().to_string(),
            (None, _) => position.to_string(),
        }
    }

    /// Reads the image. A missing, unreadable or empty file is an `INVALID_REQUEST`.
    pub(crate) async fn load(self, max_bytes: Option<u64>) -> Result<LoadedFile, ApiError> {
        let mut name = self.name;
        let data = match self.body {
            Body::Path(path) => {
                name = name.or_else(|| file_name(&path));
                read_path(&path, max_bytes).await?
            }
            Body::Bytes(bytes) => bytes,
            Body::Read(reader) => read_to_end(reader).await?,
        };
        check_size(data.len() as u64, max_bytes)?;
        if data.is_empty() {
            return Err(ApiError::invalid("the file is empty"));
        }
        Ok(LoadedFile {
            data: data.into(),
            name: name.filter(|name| !name.is_empty()).unwrap_or_else(|| "image".into()),
        })
    }
}

impl From<Body> for File {
    fn from(body: Body) -> Self {
        Self {
            id: None,
            name: None,
            body,
        }
    }
}

fn file_name(path: &Path) -> Option<String> {
    path.file_name().map(|name| name.to_string_lossy().into_owned())
}

fn check_size(size: u64, max_bytes: Option<u64>) -> Result<(), ApiError> {
    match max_bytes {
        Some(limit) if size > limit => Err(ApiError::too_large(size)),
        _ => Ok(()),
    }
}

fn unreadable(path: &Path, cause: std::io::Error) -> ApiError {
    ApiError::invalid(format!("cannot read {}: {cause}", path.display()))
}

async fn read_path(path: &Path, max_bytes: Option<u64>) -> Result<Vec<u8>, ApiError> {
    let metadata = tokio::fs::metadata(path)
        .await
        .map_err(|cause| unreadable(path, cause))?;
    // A file over the limit is refused before it is loaded into memory.
    check_size(metadata.len(), max_bytes)?;
    tokio::fs::read(path).await.map_err(|cause| unreadable(path, cause))
}

async fn read_to_end(mut reader: Box<dyn Read + Send>) -> Result<Vec<u8>, ApiError> {
    let read = tokio::task::spawn_blocking(move || {
        let mut data = Vec::new();
        reader.read_to_end(&mut data).map(|_| data)
    });
    match read.await {
        Ok(Ok(data)) => Ok(data),
        Ok(Err(cause)) => Err(ApiError::invalid(format!("cannot read the file: {cause}"))),
        Err(cause) => Err(ApiError::invalid(format!("the reader failed: {cause}"))),
    }
}
