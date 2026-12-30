//! What is refused before a request.

use crate::stub::{collect, small_file, Stub};
use shrinkee::{Body, File, ManyOptions, Operation, ProcessOptions, ResizeOptions, MAX_FILE_BYTES};

struct BrokenReader;

impl std::io::Read for BrokenReader {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("the disk is gone"))
    }
}

#[tokio::test]
async fn a_file_that_cannot_be_sent_is_an_invalid_request() {
    let stub = Stub::start();
    let client = stub.client();
    let unusable = || {
        [
            File::path("no/such/file.png"),
            File::path(env!("CARGO_MANIFEST_DIR")),
            File::bytes(Vec::new()),
            File::from(Body::Read(Box::new(std::io::empty()))),
            File::from(Body::Read(Box::new(BrokenReader))),
        ]
    };
    for file in unusable() {
        let error = client.optimize(file, ProcessOptions::default()).await.unwrap_err();
        assert_eq!((error.status, error.code.as_str()), (400, "INVALID_REQUEST"), "{error}");
    }
    for item in collect(&client, unusable(), ManyOptions::default()).await {
        assert_eq!(item.result.unwrap_err().code, "INVALID_REQUEST", "{}", item.id);
    }
    assert!(stub.calls().is_empty());
}

#[tokio::test]
async fn wrong_options_are_refused() {
    let stub = Stub::start();
    let client = stub.client();
    let process = [
        ProcessOptions {
            quality: Some(0),
            ..Default::default()
        },
        ProcessOptions {
            quality: Some(101),
            ..Default::default()
        },
        ProcessOptions {
            format: Some("gif".into()),
            ..Default::default()
        },
        ProcessOptions {
            max_width: Some(0),
            ..Default::default()
        },
    ];
    for options in process {
        let error = client.process(small_file(), options).await.unwrap_err();
        assert_eq!(error.code, "INVALID_REQUEST");
    }
    let resize = [
        ResizeOptions::default(),
        ResizeOptions {
            width: Some(1),
            resize_mode: Some("stretch".into()),
            ..Default::default()
        },
    ];
    for options in resize {
        let error = client.resize(small_file(), options).await.unwrap_err();
        assert_eq!(error.code, "INVALID_REQUEST");
    }
    let short_key = ProcessOptions {
        idempotency_key: Some("short".into()),
        ..Default::default()
    };
    let error = client.optimize(small_file(), short_key).await.unwrap_err();
    assert_eq!(error.code, "INVALID_IDEMPOTENCY_KEY");
    assert!(stub.calls().is_empty());
}

#[tokio::test]
async fn many_refuses_wrong_options_before_it_reads_a_file() {
    let wrong = [
        ManyOptions {
            quality: Some(101),
            ..Default::default()
        },
        ManyOptions {
            concurrency: 0,
            ..Default::default()
        },
        ManyOptions {
            concurrency: 17,
            ..Default::default()
        },
        ManyOptions {
            width: Some(10),
            ..Default::default()
        },
        ManyOptions {
            operation: Operation::Resize,
            width: Some(10),
            max_width: Some(10),
            ..Default::default()
        },
    ];
    let stub = Stub::start();
    for options in wrong {
        let files = std::iter::from_fn(|| -> Option<File> { panic!("a file was read") });
        let error = stub.client().process_many(files, options).unwrap_err();
        assert_eq!(error.code, "INVALID_REQUEST");
    }
}

#[tokio::test]
async fn a_file_over_the_limit_fails_without_a_request() {
    let path = std::env::temp_dir().join(format!("shrinkee-huge-{}", std::process::id()));
    let file = std::fs::File::create(&path).unwrap();
    file.set_len(MAX_FILE_BYTES + 1).unwrap();
    let stub = Stub::start();
    let results = collect(&stub.client(), [File::path(&path)], ManyOptions::default()).await;
    std::fs::remove_file(path).unwrap();
    assert_eq!(results[0].result.as_ref().unwrap_err().code, "HTTP_LIMIT_EXCEEDED");
    assert!(stub.calls().is_empty());
}
