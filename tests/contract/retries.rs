//! When a request is sent again, and how long the client waits first.

use std::time::{Duration, Instant, SystemTime};

use crate::stub::{collect, small_file, Reply, Stub};
use shrinkee::{ApiError, Client, ManyOptions, ProcessOptions};

async fn process(client: &Client) -> Result<shrinkee::ImageResult, ApiError> {
    client.process(small_file(), ProcessOptions::default()).await
}

fn busy(retry_after: &str) -> Reply {
    Reply::error(429, "SERVER_BUSY").header("Retry-After", retry_after)
}

#[tokio::test]
async fn a_retry_waits_and_repeats_the_idempotency_key() {
    let stub = Stub::replying([busy("1")]);
    let started = Instant::now();
    process(&stub.client()).await.unwrap();
    assert!(started.elapsed() >= Duration::from_millis(900));
    let calls = stub.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].header("idempotency-key").len(), 36);
    assert_eq!(calls[0].header("idempotency-key"), calls[1].header("idempotency-key"));
}

#[tokio::test]
async fn retry_after_may_be_an_http_date() {
    let in_two_seconds = httpdate::fmt_http_date(SystemTime::now() + Duration::from_secs(3));
    let stub = Stub::replying([busy(&in_two_seconds)]);
    let started = Instant::now();
    process(&stub.client()).await.unwrap();
    assert!(started.elapsed() >= Duration::from_millis(1500));
}

#[tokio::test]
async fn retry_after_that_is_not_a_number_or_a_date_is_ignored() {
    for header in ["inf", "-1", "1.5", "soon", "99999999999999999999"] {
        let stub = Stub::replying([busy(header), busy(header), busy(header)]);
        let error = process(&stub.client()).await.unwrap_err();
        assert_eq!(error.retry_after, None, "{header}");
        assert_eq!(stub.calls().len(), 3, "{header}");
    }
}

#[tokio::test]
async fn one_image_gets_two_more_attempts_and_a_file_of_many_five() {
    let stub = Stub::replying(vec![busy("0"); 3]);
    let error = process(&stub.client()).await.unwrap_err();
    assert_eq!((error.code.as_str(), error.retry_after), ("SERVER_BUSY", Some(0.0)));
    assert_eq!(stub.calls().len(), 3);

    let stub = Stub::replying(vec![Reply::error(503, "TIME_LIMIT").header("Retry-After", "0"); 6]);
    let results = collect(&stub.client(), [small_file()], ManyOptions::default()).await;
    assert_eq!(results[0].result.as_ref().unwrap_err().code, "TIME_LIMIT");
    assert_eq!(stub.calls().len(), 6);
}

#[tokio::test]
async fn max_retries_applies_to_both() {
    let stub = Stub::replying(vec![busy("0"); 4]);
    let client = Client::builder("test-key")
        .base_url(&stub.url)
        .max_retries(0)
        .build()
        .unwrap();
    process(&client).await.unwrap_err();
    collect(&client, [small_file()], ManyOptions::default()).await;
    assert_eq!(stub.calls().len(), 2);
}

#[tokio::test]
async fn the_daily_cap_is_not_retried() {
    let stub = Stub::replying([Reply::error(429, "DAILY_CAP_REACHED").header("Retry-After", "40000")]);
    let error = process(&stub.client()).await.unwrap_err();
    assert_eq!(error.code, "DAILY_CAP_REACHED");
    assert_eq!(stub.calls().len(), 1);
}

#[tokio::test]
async fn an_attempt_over_the_time_limit_is_a_network_error() {
    let stub = Stub::start().slow(Duration::from_millis(500));
    let client = Client::builder("test-key")
        .base_url(&stub.url)
        .timeout(Duration::from_millis(100))
        .max_retries(1)
        .build()
        .unwrap();
    let error = process(&client).await.unwrap_err();
    assert_eq!((error.status, error.code.as_str()), (0, "NETWORK_ERROR"));
    assert_eq!(stub.calls().len(), 2);
}
