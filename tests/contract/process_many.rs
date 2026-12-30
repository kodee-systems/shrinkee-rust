//! Many files: how many run at once, what stops a run and how it is canceled.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::stub::{collect, small_file, Reply, Stub};
use shrinkee::{File, ManyOptions, Operation};

fn at_once(concurrency: usize) -> ManyOptions {
    ManyOptions {
        concurrency,
        ..Default::default()
    }
}

/// An input of `count` files and the number of files that were taken from it.
fn counted(count: usize) -> (impl Iterator<Item = File> + Send, Arc<AtomicUsize>) {
    let taken = Arc::new(AtomicUsize::new(0));
    let counter = taken.clone();
    let files = (0..count).map(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
        small_file()
    });
    (files, taken)
}

#[tokio::test]
async fn every_file_gets_a_result_and_only_so_many_run_at_once() {
    let stub = Stub::start().slow(Duration::from_millis(100));
    let mut files: Vec<_> = (0..8).map(|_| small_file()).collect();
    files[7].id = Some("last".into());
    let results = collect(&stub.client(), files, at_once(2)).await;
    assert!(results.iter().all(|item| item.result.is_ok()));
    let mut ids: Vec<_> = results.into_iter().map(|item| item.id).collect();
    ids.sort();
    assert_eq!(ids, ["0", "1", "2", "3", "4", "5", "6", "last"]);
    assert_eq!(stub.most_running(), 2);
}

#[tokio::test]
async fn resize_runs_on_every_file() {
    let stub = Stub::start();
    let options = ManyOptions {
        operation: Operation::Resize,
        width: Some(10),
        ..Default::default()
    };
    collect(&stub.client(), [small_file()], options).await;
    assert_eq!(stub.calls()[0].path, "/v1/resize");
}

#[tokio::test]
async fn files_are_taken_only_as_slots_free_up() {
    let stub = Stub::start().slow(Duration::from_millis(200));
    let (files, taken) = counted(100);
    let mut results = stub.client().process_many(files, at_once(2)).unwrap();
    results.recv().await.unwrap();
    assert!(taken.load(Ordering::SeqCst) <= 4);
}

#[tokio::test]
async fn a_fatal_error_stops_the_run() {
    let stub = Stub::replying([Reply::error(401, "E_AUTH_INVALID_API_KEY")]);
    let files = [small_file(), small_file(), small_file()];
    let results = collect(&stub.client(), files, at_once(1)).await;
    assert_eq!(stub.calls().len(), 1);
    assert_eq!(results[0].result.as_ref().unwrap_err().status, 401);
    let skipped = results[2].result.as_ref().unwrap_err();
    assert_eq!(skipped.code, "ABORTED_AFTER_FATAL");
    assert_eq!(skipped.details["code"], "E_AUTH_INVALID_API_KEY");
    assert_eq!(results[2].id, "2");
}

#[tokio::test]
async fn dropping_the_receiver_ends_the_run() {
    let stub = Stub::start();
    let (files, taken) = counted(100_000);
    let mut results = stub.client().process_many(files, at_once(2)).unwrap();
    for _ in 0..5 {
        results.recv().await.unwrap();
    }
    drop(results);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(taken.load(Ordering::SeqCst) < 200);
}

/// The input is dropped when the run ends, so its end shows that the running requests were not waited for.
#[tokio::test]
async fn dropping_the_receiver_does_not_wait_for_running_requests() {
    let stub = Stub::start().slow(Duration::from_secs(5));
    let guard = Arc::new(());
    let held = guard.clone();
    let files = (0..2).map(move |_| {
        let _keep = &held;
        small_file()
    });
    let results = stub.client().process_many(files, at_once(2)).unwrap();
    while stub.calls().len() < 2 {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    drop(results);
    let dropped = Instant::now();
    while Arc::strong_count(&guard) > 1 {
        assert!(dropped.elapsed() < Duration::from_secs(1), "the run is still waiting");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
