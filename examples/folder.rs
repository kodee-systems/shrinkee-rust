use shrinkee::{Client, File, ManyOptions};
use std::fs;
use std::path::Path;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(std::env::var("SHRINKEE_API_KEY")?);

    let mut files = Vec::new();
    for entry in fs::read_dir("photos")? {
        let path = entry?.path();
        if path.is_file() {
            files.push(File::path(path));
        }
    }
    fs::create_dir_all("optimized")?;

    let options = ManyOptions {
        format: Some("webp".into()),
        quality: Some(80),
        concurrency: 8,
        ..Default::default()
    };
    let mut results = client.process_many(files, options)?;

    while let Some(item) = results.recv().await {
        match item.result {
            Ok(image) => {
                let stem = Path::new(&item.id).file_stem().unwrap_or_default();
                let name = format!("{}.webp", stem.to_string_lossy());
                fs::write(Path::new("optimized").join(name), image.data)?;
            }
            Err(error) => eprintln!("{}: {} {}", item.id, error.code, error.message),
        }
    }
    Ok(())
}
