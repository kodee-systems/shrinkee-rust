//! What is sent, and what comes back.

use crate::stub::{small_file, Reply, Stub};
use shrinkee::{Body, Client, File, ProcessOptions, ResizeOptions};

#[tokio::test]
async fn process_sends_the_file_and_the_options() {
    let stub = Stub::replying([Reply::image().header("X-Request-Id", "req_1")]);
    let options = ProcessOptions {
        format: Some("webp".into()),
        quality: Some(80),
        max_width: Some(640),
        max_height: Some(480),
        ..Default::default()
    };
    let result = stub.client().process(small_file(), options).await.unwrap();
    assert_eq!(result.data, b"ok-image");
    assert_eq!(result.content_type, "image/webp");
    assert_eq!(result.request_id.as_deref(), Some("req_1"));
    assert!(!result.original_kept);

    let calls = stub.calls();
    assert_eq!(
        (calls[0].method.as_str(), calls[0].path.as_str()),
        ("POST", "/v1/process")
    );
    assert_eq!(calls[0].header("authorization"), "Bearer test-key");
    assert!(calls[0].header("user-agent").starts_with("shrinkee-rust/"));
    assert_eq!(calls[0].field("format").as_deref(), Some("webp"));
    assert_eq!(calls[0].field("quality").as_deref(), Some("80"));
    assert_eq!(calls[0].field("max_width").as_deref(), Some("640"));
    assert_eq!(calls[0].field("max_height").as_deref(), Some("480"));
    assert!(calls[0].form().contains("\r\n\r\nimg\r\n"));
}

#[tokio::test]
async fn resize_and_optimize_have_their_own_endpoints() {
    let stub = Stub::start();
    let client = stub.client();
    let resize = ResizeOptions {
        width: Some(320),
        height: Some(240),
        resize_mode: Some("cover".into()),
        ..Default::default()
    };
    client.resize(small_file(), resize).await.unwrap();
    client.optimize(small_file(), ProcessOptions::default()).await.unwrap();
    let calls = stub.calls();
    assert_eq!(calls[0].path, "/v1/resize");
    assert_eq!(calls[0].field("resize_mode").as_deref(), Some("cover"));
    assert_eq!(calls[1].path, "/v1/optimize");
    assert_eq!(calls[1].field("quality"), None);
}

#[tokio::test]
async fn a_path_a_reader_and_a_name_of_your_own() {
    let stub = Stub::start();
    let client = stub.client();
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/sample-400x300.png");
    let options = ProcessOptions::default;
    client.optimize(File::path(fixture), options()).await.unwrap();
    let mut file = File::from(Body::Read(Box::new(&b"from a reader"[..])));
    file.name = Some("scan.png".into());
    client.optimize(file, options()).await.unwrap();
    let calls = stub.calls();
    assert!(calls[0].form().contains("filename=\"sample-400x300.png\""));
    assert!(calls[1].form().contains("filename=\"scan.png\""));
    assert!(calls[1].form().contains("from a reader"));
}

#[tokio::test]
async fn a_file_name_cannot_break_out_of_its_header() {
    let stub = Stub::start();
    let mut file = small_file();
    file.name = Some("a\"b\r\nX-Injected: 1.png".into());
    stub.client().optimize(file, ProcessOptions::default()).await.unwrap();
    let form = stub.calls()[0].form();
    assert!(!form.contains("\r\nX-Injected"), "{form}");
    assert!(!form.contains("a\"b"), "{form}");
}

#[tokio::test]
async fn original_kept_is_read_from_its_header() {
    let stub = Stub::replying([Reply::image().header("X-Shrinkee-Result", "original-kept")]);
    let result = stub.client().process(small_file(), ProcessOptions::default()).await;
    assert!(result.unwrap().original_kept);
}

#[tokio::test]
async fn whoami_reads_who_the_key_belongs_to() {
    let body = r#"{"userId":"u","apiKeyId":"k","accountId":"a","organization":"Kodee","workspaceId":"ws_1"}"#;
    let stub = Stub::replying([Reply::json(200, body)]);
    let identity = stub.client().whoami().await.unwrap();
    assert_eq!(identity.organization, "Kodee");
    assert_eq!(identity.workspace_name, "ws_1");
    let calls = stub.calls();
    assert_eq!(calls[0].method, "GET");
    assert_eq!(calls[0].header("idempotency-key"), "");
}

#[test]
fn debug_output_never_shows_the_key() {
    let builder = Client::builder("shk_secret_value");
    assert!(!format!("{builder:?}").contains("secret"));
    let client = builder.build().unwrap();
    assert!(!format!("{client:#?}").contains("secret"));
}
