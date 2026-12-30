use std::collections::HashMap;

use tokio::sync::mpsc::{channel, Receiver, Sender};
use tokio::task::JoinSet;

use crate::client::Client;
use crate::error::ApiError;
use crate::file::File;
use crate::job::Job;
use crate::limits::MAX_FILE_BYTES;
use crate::options::ManyOptions;
use crate::results::FileResult;

impl Client {
    /// Optimizes or resizes many images, one request each. Results come in the order the images finish.
    ///
    /// The input is read only to fill free slots, and a file over 50 MiB fails without a request.
    /// While results wait to be received, no further file is started.
    /// After a 401, 402, 403 or `DAILY_CAP_REACHED` no new files are started: the rest get
    /// `ABORTED_AFTER_FATAL`. Dropping the receiver ends the run and the requests that are running.
    ///
    /// # Errors
    ///
    /// When an option is refused. A file that fails is a [`FileResult`] of its own.
    ///
    /// # Panics
    ///
    /// When it is called outside a Tokio runtime.
    pub fn process_many<I>(&self, files: I, options: ManyOptions) -> Result<Receiver<FileResult>, ApiError>
    where
        I: IntoIterator<Item = File> + Send + 'static,
        I::IntoIter: Send + 'static,
    {
        let job = Job::many(&options)?;
        if !(1..=16).contains(&options.concurrency) {
            return Err(ApiError::invalid("concurrency must be an integer from 1 to 16"));
        }
        // Room for one result: a run that the caller does not keep up with stops starting files.
        let (results, receiver) = channel(1);
        let run = run(self.clone(), files.into_iter(), job, options.concurrency, results);
        tokio::spawn(run);
        Ok(receiver)
    }
}

async fn run(
    client: Client,
    files: impl Iterator<Item = File>,
    job: Job,
    concurrency: usize,
    results: Sender<FileResult>,
) {
    // Fused: an iterator that has ended is not asked again.
    let mut files = files.enumerate().fuse();
    // Dropping the set aborts the tasks that are still in it.
    let mut running = JoinSet::new();
    // A task that panics returns nothing, so its file's ID is kept here.
    let mut ids = HashMap::new();
    let mut fatal: Option<ApiError> = None;
    loop {
        while fatal.is_none() && running.len() < concurrency && !results.is_closed() {
            let Some((position, file)) = files.next() else {
                break;
            };
            let id = file.result_id(position);
            let task = running.spawn(send_one(client.clone(), job.clone(), file, id.clone()));
            ids.insert(task.id(), id);
        }
        let finished = tokio::select! {
            finished = running.join_next_with_id() => finished,
            () = results.closed() => return,
        };
        let Some(finished) = finished else {
            break;
        };
        let finished = match finished {
            Ok((task, finished)) => {
                ids.remove(&task);
                finished
            }
            Err(failed) => FileResult {
                id: ids.remove(&failed.id()).unwrap_or_default(),
                result: Err(ApiError::new(0, "PROCESSING_FAILED", failed.to_string())),
            },
        };
        if let Err(error) = &finished.result {
            if error.is_fatal() {
                fatal.get_or_insert_with(|| error.clone());
            }
        }
        if results.send(finished).await.is_err() {
            return;
        }
    }
    let Some(fatal) = fatal else {
        return;
    };
    for (position, file) in files {
        let skipped = FileResult {
            id: file.result_id(position),
            result: Err(ApiError::aborted_after(&fatal)),
        };
        if results.send(skipped).await.is_err() {
            return;
        }
    }
}

async fn send_one(client: Client, job: Job, file: File, id: String) -> FileResult {
    let retries = client.retries_of_many();
    let result = client.send(&job, file, None, retries, Some(MAX_FILE_BYTES)).await;
    FileResult { id, result }
}
