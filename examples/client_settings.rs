// The two ways side by side: the second client replaces the first.
#![allow(unused_variables)]
use shrinkee::Client;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(std::env::var("SHRINKEE_API_KEY")?); // with the default settings

    let client = Client::builder(std::env::var("SHRINKEE_API_KEY")?)
        .timeout(Duration::from_secs(60)) // one attempt
        .max_retries(2) // extra attempts; without it process_many uses 5
        .build()?; // also .base_url(…) and .http_client(…)
    println!("{}", client.whoami().await?.workspace_name);
    Ok(())
}
