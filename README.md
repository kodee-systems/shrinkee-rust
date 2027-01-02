![Shrinkee](https://shrinkee.com/brand/readme-header-1280x320.png)

# Shrinkee Rust SDK

[![crates.io](https://img.shields.io/crates/v/shrinkee)](https://crates.io/crates/shrinkee) [![CI](https://github.com/kodee-systems/shrinkee-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/kodee-systems/shrinkee-rust/actions/workflows/ci.yml) [![Rust 1.85+](https://img.shields.io/badge/Rust-1.85%2B-B7410E)](https://www.rust-lang.org) [![License: MIT](https://img.shields.io/badge/license-MIT-blue)](https://github.com/kodee-systems/shrinkee-rust/blob/main/LICENSE)

Use the [Shrinkee](https://shrinkee.com) API from Rust to compress, convert, and resize images. Send JPEG, PNG, WebP, AVIF, JPEG XL, HEIC, TIFF, or GIF. Get back an optimized JPEG, PNG, WebP, AVIF, or JPEG XL. Processing runs on Shrinkee's servers, so you don't have to run or scale it yourself.

- **No image libraries to install.** HEIC, AVIF, and JPEG XL work without native codecs on your machine.
- **No gain, no charge.** When the format and the dimensions stay the same and the image can't get smaller, you get the original back and it isn't billed.
- **Safe retries.** Server-busy responses and network errors are retried automatically, and the same job isn't billed twice.
- **Whole folders.** `process_many` processes up to 16 images at a time and yields each result as soon as it's ready.
- **Async and TLS in Rust.** Built on `reqwest` 0.13 with `rustls`, so OpenSSL isn't needed, and `http_client` takes a `reqwest` 0.13 client. The TLS library is compiled with the C compiler that Rust's linker already uses; Windows on ARM64 also needs Clang. A slim Linux image needs the system's root certificates (`ca-certificates`).

Rust 1.85 or newer. Async, on Tokio.

## Quickstart

1. Create a key at [shrinkee.com/dashboard/api](https://shrinkee.com/dashboard/api). 100 images a month free, no card. After that from 5 USD a month, 2.95 USD per 1,000 images ([Pricing](#pricing)).
2. Set the environment variable `SHRINKEE_API_KEY`: `export SHRINKEE_API_KEY="..."` on macOS and Linux, `$env:SHRINKEE_API_KEY = "..."` in PowerShell.
3. Install the package and put a `photo.jpg` in the project folder.

```bash
cargo new app && cd app
cargo add shrinkee
cargo add tokio --features full
```

Save this as `src/main.rs` and run it with `cargo run`:

```rust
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
```

It writes `photo.webp` and prints both sizes.

## Common tasks

These snippets use the `client` from the quickstart, inside an `async` function that returns a `Result`. Imports are omitted for brevity. Complete programs are in [`examples/`](https://github.com/kodee-systems/shrinkee-rust/tree/main/examples).

### Convert HEIC photos to JPEG

Convert iPhone photos to JPEG for wider compatibility.

```rust
let options = ProcessOptions {
    format: Some("jpeg".into()),
    quality: Some(80),
    ..Default::default()
};
let result = client.optimize(File::path("IMG_0042.heic"), options).await?;
fs::write("IMG_0042.jpg", &result.data)?;
```

### Make WebP and AVIF

Create both formats from the same image.

```rust
for format in ["webp", "avif"] {
    let options = ProcessOptions {
        format: Some(format.into()),
        ..Default::default()
    };
    let result = client.optimize(File::path("photo.jpg"), options).await?;
    fs::write(format!("photo.{format}"), &result.data)?;
}
```

### Make a thumbnail

The image fits inside the box and keeps its proportions. Nothing is cropped or enlarged.

```rust
let options = ResizeOptions {
    width: Some(400),
    height: Some(400),
    format: Some("webp".into()),
    ..Default::default()
};
let result = client.resize(File::path("photo.jpg"), options).await?;
fs::write("thumb.webp", &result.data)?;
```

### Make sizes for `srcset`

If you set only the width, the height is calculated to keep the proportions. Each size is billed as one image.

```rust
for width in [400, 800, 1600] {
    let options = ResizeOptions {
        width: Some(width),
        format: Some("webp".into()),
        ..Default::default()
    };
    let result = client.resize(File::path("photo.jpg"), options).await?;
    fs::write(format!("photo-{width}.webp"), &result.data)?;
}
```

### Shrink without changing the format

Omit `format` to keep the format of a JPEG, PNG, WebP, AVIF, or JPEG XL. HEIC, TIFF, and GIF become JPEG.

```rust
let result = client
    .optimize(File::path("logo.png"), ProcessOptions::default())
    .await?;
if result.original_kept {
    println!("Already as small as it gets, not billed");
} else {
    fs::write("logo.png", &result.data)?;
}
```

### Work with bytes instead of files

Use this when the image is already in memory, for example after an upload or a download from object storage.

```rust
let data = fs::read("photo.jpg")?; // any Vec<u8>
let options = ProcessOptions {
    format: Some("webp".into()),
    ..Default::default()
};
let result = client.optimize(File::bytes(data), options).await?;
// result.data is a Vec<u8>, result.content_type is "image/webp"
println!("{} {}", result.data.len(), result.content_type);
```

### Process a whole folder

A failed image doesn't stop the others. Only a 401, 402, or 403, or `DAILY_CAP_REACHED` stops the run.

```rust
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
```

Files that differ only in the extension get the same output name here, so add something to the name if your folder has such pairs. The snippet needs `shrinkee::ManyOptions` and `std::path::Path`.

### Optimize uploads

A handler for axum. It returns 413 or 422 when the API rejects the image and 502 for any other error, and logs the details on the server.

First: `cargo add axum --features multipart`

```rust
async fn upload(State(client): State<Client>, mut form: Multipart) -> Response {
    loop {
        let field = match form.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(error) => return error.into_response(),
        };
        if field.name() != Some("image") {
            continue;
        }
        let bytes = match field.bytes().await {
            Ok(bytes) => bytes,
            Err(error) => return error.into_response(), // 413 when the file is too large
        };
        let options = ProcessOptions {
            format: Some("webp".into()),
            ..Default::default()
        };
        return match client.optimize(File::bytes(bytes), options).await {
            Ok(result) => ([(CONTENT_TYPE, result.content_type)], result.data).into_response(),
            Err(error) => {
                eprintln!("{} {}: {}", error.status, error.code, error.message);
                let status = match error.status {
                    413 => StatusCode::PAYLOAD_TOO_LARGE,
                    422 => StatusCode::UNPROCESSABLE_ENTITY,
                    _ => StatusCode::BAD_GATEWAY,
                };
                (status, "The image could not be processed").into_response()
            }
        };
    }
    (
        StatusCode::BAD_REQUEST,
        "Send an image in the field 'image'",
    )
        .into_response()
}

let app = Router::new()
    .route("/upload", post(upload))
    .layer(DefaultBodyLimit::max(51 * 1024 * 1024)) // 50 MiB image plus the form around it
    .with_state(client);
```

This is a minimal example. Anyone who can reach the endpoint can use up your API budget. Before you make it public, require a sign-in or add rate limiting. Each image is held in memory while it is processed, so also limit how many uploads run at once.

### Handle errors

The SDK returns API errors as `ApiError`.

```rust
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
```

### Set a time limit or cancel

The default timeout for one attempt is 60 seconds.

```rust
let call = client.optimize(File::path("photo.jpg"), options);
// The 20 seconds include the retries.
let result = tokio::time::timeout(Duration::from_secs(20), call).await??;
```

Dropping the future cancels a call, dropping the receiver ends a `process_many` run and the requests that are still running. A run starts a new file only as you receive results. The time limit of one attempt is set with `Client::builder`.

## API

### Client

To set your own values, create the client like this instead of the client above.

```rust
let client = Client::new(std::env::var("SHRINKEE_API_KEY")?); // with the default settings

let client = Client::builder(std::env::var("SHRINKEE_API_KEY")?)
    .timeout(Duration::from_secs(60)) // one attempt
    .max_retries(2) // extra attempts; without it process_many uses 5
    .build()?; // also .base_url(…) and .http_client(…)
```

### Methods

| Method | Returns | What it does |
| --- | --- | --- |
| `optimize(File, ProcessOptions)` | `Result<ImageResult, ApiError>` | Compress an image, or convert it to another format |
| `process(File, ProcessOptions)` | `Result<ImageResult, ApiError>` | The same as `optimize` |
| `resize(File, ResizeOptions)` | `Result<ImageResult, ApiError>` | Resize an image, and optionally convert it |
| `process_many(files, ManyOptions)` | `Result<Receiver<FileResult>, ApiError>` | Process many images, one request each. Results arrive in the order they finish |
| `whoami()` | `Result<Whoami, ApiError>` | Show which workspace the key belongs to. A quick way to test a key |

A file is `File::path(...)`, `File::bytes(...)`, or `File::from(Body::Read(...))`. Options are `Option` values; `..Default::default()` leaves the rest unset.

### Options

| Option | Used by | Meaning |
| --- | --- | --- |
| `format` | all | `webp`, `avif`, `jpeg`, `png`, or `jxl`. Default: the input format; HEIC, TIFF, and GIF become JPEG |
| `quality` | all | 1 to 100, default 75. PNG is lossless and ignores it. JPEG XL is lossless at 100 |
| `max_width`, `max_height` | `optimize` | Maximum width and height in pixels. An image already within both limits isn't resized |
| `width`, `height` | `resize` | Target size in pixels. At least one is required |
| `resize_mode` | `resize` | `fit` (default) keeps the image inside the box. `cover` fills the box, so one side can be longer than requested |
| `idempotency_key` | single calls | Your own key for this job, 8 to 128 characters. Default: a new key for each call |

`contain` and `inside` do the same as `fit`; `outside` does the same as `cover`. No mode crops the image.

### Result

| Field | Type | Meaning |
| --- | --- | --- |
| `data` | `Vec<u8>` | The image |
| `content_type` | `String` | For example `image/webp` |
| `original_kept` | `bool` | `true` when the original came back and was not billed |
| `request_id` | `Option<String>` | Include it when you contact support |

Each `FileResult` has `id` and `result`, a `Result` with the image or the `ApiError`. `id` is your own `File::id`, else the path, else the position.

### Errors

`ApiError` has `status`, `code`, `message`, `details`, `retry_after`, and `request_id`. The most common errors:

| Status | Code | Why | What to do |
| --- | --- | --- | --- |
| 401 | `E_AUTH_INVALID_API_KEY`, `MISSING_API_KEY` | The key is wrong, revoked, or empty | Check `SHRINKEE_API_KEY` |
| 402 | `API_FREE_LIMIT_REACHED` | The 100 free images of the month are used | [Turn on API billing](https://shrinkee.com/dashboard/api), or wait for the next month |
| 402 | `API_SUBSCRIPTION_REQUIRED` | The workspace has no API billing and no free images | [Turn it on](https://shrinkee.com/dashboard/api) |
| 403 | `API_EMAIL_NOT_CONFIRMED` | Free images wait for the e-mail address to be confirmed | [Send the mail again](https://shrinkee.com/dashboard/api) |
| 402 | `PAYMENT_METHOD_REQUIRED` | There is no card on file | [Add one](https://shrinkee.com/dashboard/billing) |
| 409 | `IDEMPOTENCY_KEY_REUSED` | You already used this key for a different file or different options | Use a new key |
| 413 | `HTTP_LIMIT_EXCEEDED` | The file or its dimensions are too large | See [Limits](#limits) |
| 422 | `HTTP_DECODE_FAILED`, `HTTP_INVALID_IMAGE` | The file isn't an image we can read | Check the file |
| 429 | `SERVER_BUSY`, `MINUTE_CAP_REACHED`, `HOURLY_CAP_REACHED` | The service is busy, or the workspace reached its limit per minute or hour | Retried for you |
| 429 | `DAILY_CAP_REACHED` | The workspace reached its daily image limit | Try again after midnight UTC |
| 503 | `TIME_LIMIT`, `HTTP_INTERNAL` | Processing took too long, or the service had a problem | Retried for you |
| 0 | `NETWORK_ERROR` | No response arrived, or the time limit was reached | Retried for you |
| — | `ABORTED_AFTER_FATAL` | `process_many` stopped before it started this file, because an earlier error affects every file | Fix that error, then process this file again |

All codes: [error reference](https://shrinkee.com/docs/errors).

## Retries and billing

- HTTP 429, HTTP 503, and network errors are retried: up to 2 more times for a single call, and up to 5 more times per file in `process_many`. If the API sends `Retry-After`, the SDK waits that long. `whoami` is never retried.
- Every call has an `Idempotency-Key`, and its retries reuse it. That's why the same job isn't billed twice.
- The API remembers an `Idempotency-Key` for 7 days. Within that time, repeating a call with the same key, file, and options counts as the same job and isn't billed again. Reusing the key with a different file or different options returns 409.
- Set your own key if your program might repeat the whole job, for example after a restart:

```rust
let options = ProcessOptions {
    format: Some("webp".into()),
    idempotency_key: Some("product-1042-main".into()),
    ..Default::default()
};
```

- You pay only when an image gets smaller, is converted, or is resized. Failed images and returned originals are free.
- `process_many` doesn't start new files after a 401, 402, or 403, or `DAILY_CAP_REACHED`. The remaining files come back with the code `ABORTED_AFTER_FATAL` and aren't billed.

## Limits

| Limit | Value |
| --- | --- |
| File | 50 MiB |
| Dimensions | 33,554,432 pixels in total (about 5800 × 5800), 16,384 pixels per side |
| Processing time | 30 seconds per image |
| `process_many` concurrency | 1 to 16, default 4 |
| Images per workspace | 10,000 per minute, 100,000 per hour, 1,000,000 per day |

iPhone photos of 12 or 24 megapixels fit. A 48-megapixel photo is too large and isn't billed. For a GIF, only the first frame is used. See all [limits](https://shrinkee.com/docs/api/limits).

## Pricing

100 images a month free, no card. After that from 5 USD a month, 2.95 USD per 1,000 images. Prices are graduated. A payment card is needed only for API billing. Details on [shrinkee.com/pricing](https://shrinkee.com/pricing).

## Help

- **Documentation:** [Rust](https://shrinkee.com/docs/sdk/rust), [API reference](https://shrinkee.com/docs/api), [changelog](https://github.com/kodee-systems/shrinkee-rust/blob/main/CHANGELOG.md)
- **Bugs in this SDK:** [open an issue](https://github.com/kodee-systems/shrinkee-rust/issues) and include the request ID. Never post your API key.
- **Account and billing:** [support@shrinkee.com](mailto:support@shrinkee.com)
- **Security problems:** follow [SECURITY.md](https://github.com/kodee-systems/shrinkee-rust/blob/main/SECURITY.md). Don't report them in a public issue.
- **Contributing:** see [CONTRIBUTING.md](https://github.com/kodee-systems/shrinkee-rust/blob/main/CONTRIBUTING.md)

## License

[MIT](https://github.com/kodee-systems/shrinkee-rust/blob/main/LICENSE). Shrinkee is developed by [Kodee](https://www.kodeedev.com).
