use shrinkee::{Client, File, ProcessOptions};
use std::fs;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(std::env::var("SHRINKEE_API_KEY")?);

    let options = ProcessOptions {
        format: Some("jpeg".into()),
        quality: Some(80),
        ..Default::default()
    };
    let result = client.optimize(File::path("IMG_0042.heic"), options).await?;
    fs::write("IMG_0042.jpg", &result.data)?;
    Ok(())
}
