use shrinkee::{Client, File, ProcessOptions};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(std::env::var("SHRINKEE_API_KEY")?);

    let options = ProcessOptions {
        format: Some("webp".into()),
        idempotency_key: Some("product-1042-main".into()),
        ..Default::default()
    };
    client.optimize(File::path("photo.jpg"), options).await?;
    Ok(())
}
