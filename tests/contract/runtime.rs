//! How the client behaves with a slow answer, a slow reader, many files and large results.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use shrinkee::{Client, File, ManyOptions, ProcessOptions};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// A server that keeps its connections open, and counts them and their requests.
struct Counted {
    url: String,
    requests: Arc<AtomicUsize>,
    connections: Arc<AtomicUsize>,
}

/// Answers each request with `size` bytes, one every `pause` when there is a pause.
async fn counted(size: usize, pause: Duration) -> Counted {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let made = Counted {
        url: format!("http://{}", listener.local_addr().unwrap()),
        requests: Arc::default(),
        connections: Arc::default(),
    };
    let (requests, connections) = (made.requests.clone(), made.connections.clone());
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            connections.fetch_add(1, Ordering::SeqCst);
            tokio::spawn(serve(socket, requests.clone(), size, pause));
        }
    });
    made
}

async fn serve(mut socket: TcpStream, requests: Arc<AtomicUsize>, size: usize, pause: Duration) {
    let mut received = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        // One request: the head, then as many bytes as it announces.
        let end = loop {
            if let Some(head) = received.windows(4).position(|w| w == b"\r\n\r\n") {
                let text = String::from_utf8_lossy(&received[..head]).to_ascii_lowercase();
                let length = text.lines().find_map(|line| line.strip_prefix("content-length:"));
                let length: usize = length.map_or(0, |value| value.trim().parse().unwrap());
                if received.len() >= head + 4 + length {
                    break head + 4 + length;
                }
            }
            match socket.read(&mut chunk).await {
                Ok(0) | Err(_) => return,
                Ok(read) => received.extend_from_slice(&chunk[..read]),
            }
        };
        received.drain(..end);
        requests.fetch_add(1, Ordering::SeqCst);
        let head = format!("HTTP/1.1 200 OK\r\nContent-Type: image/webp\r\nContent-Length: {size}\r\n\r\n");
        if socket.write_all(head.as_bytes()).await.is_err() {
            return;
        }
        let step = if pause.is_zero() { size } else { 1 };
        for _ in 0..size / step {
            tokio::time::sleep(pause).await;
            if socket.write_all(&vec![7; step]).await.is_err() {
                return;
            }
        }
    }
}

fn client(url: &str) -> Client {
    Client::builder("test-key").base_url(url).build().unwrap()
}

fn images(count: usize) -> Vec<File> {
    (0..count).map(|_| File::bytes(b"x".to_vec())).collect()
}

#[tokio::test]
async fn no_file_starts_while_the_caller_works_on_a_result() {
    let server = counted(8, Duration::ZERO).await;
    let mut results = client(&server.url)
        .process_many(images(100), ManyOptions::default())
        .unwrap();
    results.recv().await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(server.requests.load(Ordering::SeqCst) <= 6);
}

#[tokio::test(flavor = "current_thread")]
async fn a_run_on_a_current_thread_runtime_reuses_its_connections() {
    let server = counted(8, Duration::ZERO).await;
    let mut results = client(&server.url)
        .process_many(images(200), ManyOptions::default())
        .unwrap();
    let mut done = 0;
    while let Some(item) = results.recv().await {
        assert!(item.result.is_ok());
        done += 1;
    }
    assert_eq!(done, 200);
    assert!(server.connections.load(Ordering::SeqCst) <= 6);
}

#[tokio::test]
async fn the_time_limit_covers_the_body_of_the_answer() {
    let server = counted(10, Duration::from_millis(300)).await;
    let limited = Client::builder("test-key")
        .base_url(&server.url)
        .timeout(Duration::from_secs(1))
        .max_retries(0)
        .build()
        .unwrap();
    let started = Instant::now();
    let outcome = limited
        .optimize(File::bytes(b"x".to_vec()), ProcessOptions::default())
        .await;
    assert_eq!(outcome.unwrap_err().code, "NETWORK_ERROR");
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn a_result_is_printed_without_the_picture() {
    let server = counted(1_000_000, Duration::ZERO).await;
    let result = client(&server.url)
        .optimize(File::bytes(b"x".to_vec()), ProcessOptions::default())
        .await
        .unwrap();
    let printed = format!("{result:?}");
    assert!(
        printed.contains("1000000 bytes") && printed.len() < 300,
        "{}",
        printed.len()
    );
}

#[test]
fn a_file_whose_task_panicked_still_has_a_result() {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.server_addr().to_ip().unwrap());
    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            let _ = request.respond(tiny_http::Response::empty(503));
        }
    });
    // Without a timer the pause before a retry panics.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .build()
        .unwrap();
    let plain = Client::builder("test-key")
        .base_url(url)
        .http_client(reqwest::Client::new())
        .build()
        .unwrap();
    let mut named = File::bytes(b"x".to_vec());
    named.id = Some("first".into());
    let mut got = runtime.block_on(async {
        let files = vec![named, File::bytes(b"x".to_vec())];
        let mut results = plain.process_many(files, ManyOptions::default()).unwrap();
        let mut got = Vec::new();
        while let Some(item) = results.recv().await {
            got.push((item.id, item.result.unwrap_err().code));
        }
        got
    });
    got.sort();
    let failed = "PROCESSING_FAILED".to_string();
    assert_eq!(got, [("1".to_string(), failed.clone()), ("first".to_string(), failed)]);
}

#[tokio::test]
async fn files_that_have_ended_are_not_asked_again() {
    let server = counted(8, Duration::ZERO).await;
    let mut asked = 0;
    // Ends after one file, then would start again.
    let files = std::iter::from_fn(move || {
        asked += 1;
        (asked != 2 && asked < 4).then(|| File::bytes(b"x".to_vec()))
    });
    let mut results = client(&server.url).process_many(files, ManyOptions::default()).unwrap();
    let mut done = 0;
    while results.recv().await.is_some() {
        done += 1;
    }
    assert_eq!(done, 1);
}
