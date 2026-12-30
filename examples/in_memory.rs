use shrinkee::{Client, File, ProcessOptions};
use std::fs;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(std::env::var("SHRINKEE_API_KEY")?);

    let data = fs::read("photo.jpg")?; // any Vec<u8>
    let options = ProcessOptions {
        format: Some("webp".into()),
        ..Default::default()
    };
    let result = client.optimize(File::bytes(data), options).await?;
    // result.data is a Vec<u8>, result.content_type is "image/webp"
    println!("{} {}", result.data.len(), result.content_type);
    Ok(())
}
