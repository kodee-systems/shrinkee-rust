use shrinkee::{Client, File, ProcessOptions};
use std::fs;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(std::env::var("SHRINKEE_API_KEY")?);

    let options = ProcessOptions {
        format: Some("webp".into()),
        ..Default::default()
    };
    let result = client.optimize(File::path("photo.jpg"), options).await?;
    fs::write("photo.webp", &result.data)?;

    let before = fs::metadata("photo.jpg")?.len();
    println!("photo.jpg {before} bytes -> photo.webp {} bytes", result.data.len());
    Ok(())
}
