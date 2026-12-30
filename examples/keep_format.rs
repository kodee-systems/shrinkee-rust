use shrinkee::{Client, File, ProcessOptions};
use std::fs;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(std::env::var("SHRINKEE_API_KEY")?);

    let result = client
        .optimize(File::path("logo.png"), ProcessOptions::default())
        .await?;
    if result.original_kept {
        println!("Already as small as it gets, not billed");
    } else {
        fs::write("logo.png", &result.data)?;
    }
    Ok(())
}
