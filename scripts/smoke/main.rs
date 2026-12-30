//! One run against the real API. Not part of `cargo test`.
//!
//! ```text
//! SHRINKEE_API_KEY=... cargo run --example smoke
//! ```

use std::error::Error;
use std::path::Path;

use shrinkee::{Client, File, ImageResult, ManyOptions, ProcessOptions, ResizeOptions};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let client = Client::new(std::env::var("SHRINKEE_API_KEY")?);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/sample-400x300.png");

    println!("whoami workspace={}", client.whoami().await?.workspace_name);

    let options = ProcessOptions {
        format: Some("png".into()),
        ..Default::default()
    };
    report("optimize", &client.optimize(File::path(&fixture), options).await?)?;

    let options = ResizeOptions {
        width: Some(200),
        height: Some(150),
        format: Some("png".into()),
        ..Default::default()
    };
    report("resize", &client.resize(File::path(&fixture), options).await?)?;

    let files: Vec<_> = (0..3).map(|_| File::path(&fixture)).collect();
    let options = ManyOptions {
        format: Some("png".into()),
        ..Default::default()
    };
    let mut results = client.process_many(files, options)?;
    while let Some(item) = results.recv().await {
        report("process_many", &item.result?)?;
    }
    Ok(())
}

/// Prints the size of a PNG answer, read from its header.
fn report(call: &str, image: &ImageResult) -> Result<(), Box<dyn Error>> {
    let data = &image.data;
    if data.len() < 24 || !data.starts_with(b"\x89PNG") {
        return Err("the answer is not a PNG".into());
    }
    let width = u32::from_be_bytes(data[16..20].try_into()?);
    let height = u32::from_be_bytes(data[20..24].try_into()?);
    println!("{call} {width}x{height} {} bytes {}", data.len(), image.content_type);
    Ok(())
}
