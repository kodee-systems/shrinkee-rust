use shrinkee::{Client, File, ResizeOptions};
use std::fs;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(std::env::var("SHRINKEE_API_KEY")?);

    let options = ResizeOptions {
        width: Some(400),
        height: Some(400),
        format: Some("webp".into()),
        ..Default::default()
    };
    let result = client.resize(File::path("photo.jpg"), options).await?;
    fs::write("thumb.webp", &result.data)?;
    Ok(())
}
