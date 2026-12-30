use axum::{
    extract::{DefaultBodyLimit, Multipart, State},
    http::{header::CONTENT_TYPE, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Router,
};
use shrinkee::{Client, File, ProcessOptions};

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

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(std::env::var("SHRINKEE_API_KEY")?);

    let app = Router::new()
        .route("/upload", post(upload))
        .layer(DefaultBodyLimit::max(51 * 1024 * 1024)) // 50 MiB image plus the form around it
        .with_state(client);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    axum::serve(listener, app).await?;
    Ok(())
}
