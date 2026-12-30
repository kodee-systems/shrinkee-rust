use shrinkee::{Client, File, ResizeOptions};
use std::fs;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(std::env::var("SHRINKEE_API_KEY")?);

    for width in [400, 800, 1600] {
        let options = ResizeOptions {
            width: Some(width),
            format: Some("webp".into()),
            ..Default::default()
        };
        let result = client.resize(File::path("photo.jpg"), options).await?;
        fs::write(format!("photo-{width}.webp"), &result.data)?;
    }
    Ok(())
}
