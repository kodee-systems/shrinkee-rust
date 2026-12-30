use shrinkee::{Client, File, ProcessOptions};
use std::fs;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(std::env::var("SHRINKEE_API_KEY")?);

    let options = ProcessOptions {
        format: Some("webp".into()),
        ..Default::default()
    };
    let call = client.optimize(File::path("photo.jpg"), options);
    // The 20 seconds include the retries.
    let result = tokio::time::timeout(Duration::from_secs(20), call).await??;
    fs::write("photo.webp", &result.data)?;
    Ok(())
}
