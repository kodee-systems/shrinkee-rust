//! What a failed call returns.

use crate::stub::{small_file, Reply, Stub};
use shrinkee::{Client, ProcessOptions};

#[tokio::test]
async fn the_error_of_the_api_is_passed_on() {
    let body = r#"{"error":{"code":"HTTP_INVALID_IMAGE","message":"not an image","details":{"reason":"header"}}}"#;
    let stub = Stub::replying([Reply::json(422, body).header("X-Request-Id", "req_9")]);
    let error = stub.client().process(small_file(), ProcessOptions::default()).await;
    let error = error.unwrap_err();
    assert_eq!(error.status, 422);
    assert_eq!(error.code, "HTTP_INVALID_IMAGE");
    assert_eq!(error.to_string(), "not an image");
    assert_eq!(error.details["reason"], "header");
    assert_eq!(error.request_id.as_deref(), Some("req_9"));
}

#[tokio::test]
async fn an_answer_that_is_not_from_the_api_is_described_by_its_words() {
    let stub = Stub::replying([Reply::json(403, "<h1>Blocked</h1> by the firewall")]);
    let error = stub.client().whoami().await.unwrap_err();
    assert_eq!(error.code, "HTTP_ERROR");
    assert_eq!(error.message, "HTTP 403: Blocked by the firewall");
}

#[tokio::test]
async fn whoami_that_is_not_an_object_is_an_invalid_response() {
    for body in ["not json", "[1]", "null"] {
        let stub = Stub::replying([Reply::json(200, body)]);
        let error = stub.client().whoami().await.unwrap_err();
        assert_eq!(error.code, "INVALID_RESPONSE", "{body}");
    }
}

#[tokio::test]
async fn no_server_is_a_network_error() {
    let client = Client::builder("test-key")
        .base_url("http://127.0.0.1:1")
        .build()
        .unwrap();
    let error = client.whoami().await.unwrap_err();
    assert_eq!((error.status, error.code.as_str()), (0, "NETWORK_ERROR"));
}

#[tokio::test]
async fn an_empty_key_sends_nothing() {
    let stub = Stub::start();
    let client = Client::builder("  ").base_url(&stub.url).build().unwrap();
    assert_eq!(client.whoami().await.unwrap_err().code, "MISSING_API_KEY");
    assert!(stub.calls().is_empty());
}
