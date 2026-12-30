use shrinkee::{Client, File, ProcessOptions};
use std::fs;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(std::env::var("SHRINKEE_API_KEY")?);

    for format in ["webp", "avif"] {
        let options = ProcessOptions {
            format: Some(format.into()),
            ..Default::default()
        };
        let result = client.optimize(File::path("photo.jpg"), options).await?;
        fs::write(format!("photo.{format}"), &result.data)?;
    }
    Ok(())
}
