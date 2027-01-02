use shrinkee::{Client, File, ProcessOptions};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(std::env::var("SHRINKEE_API_KEY")?);

    let options = ProcessOptions {
        format: Some("webp".into()),
        ..Default::default()
    };
    match client.optimize(File::path("photo.jpg"), options).await {
        Ok(result) => println!("{} bytes", result.data.len()),
        Err(error) if error.status == 402 => {
            eprintln!("API billing or a card is needed: https://shrinkee.com/dashboard/billing");
        }
        Err(error) => eprintln!(
            "{} {}: {} (request {:?})",
            error.status, error.code, error.message, error.request_id
        ),
    }
    Ok(())
}
