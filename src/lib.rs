//! The official Shrinkee client. It sends one image per request; [`Client::process_many`] runs many that way.
//!
//! The calls are asynchronous and need a Tokio runtime.
//!
//! ```no_run
//! use shrinkee::{Client, File, ProcessOptions};
//!
//! # async fn run() -> Result<(), Box<dyn std::error::Error>> {
//! let client = Client::new(std::env::var("SHRINKEE_API_KEY")?);
//! let result = client.optimize(File::path("photo.jpg"), ProcessOptions::default()).await?;
//! std::fs::write("smaller.jpg", &result.data)?;
//! # Ok(())
//! # }
//! ```

#![warn(missing_docs)]

mod client;
mod connection;
mod error;
mod file;
mod job;
mod limits;
mod many;
mod options;
mod results;
mod retry;

pub use client::{Client, ClientBuilder};
pub use error::ApiError;
pub use file::{Body, File};
pub use limits::{DEFAULT_QUALITY, MAX_DIMENSION, MAX_FILE_BYTES, MAX_PIXELS};
pub use options::{ManyOptions, Operation, ProcessOptions, ResizeOptions};
pub use results::{FileResult, ImageResult, Whoami};
