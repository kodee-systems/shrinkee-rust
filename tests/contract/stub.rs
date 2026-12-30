//! A stand-in for the API on a local port: it records each request and answers as scripted.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use shrinkee::{Client, File, FileResult, ManyOptions};

pub struct Call {
    pub method: String,
    pub path: String,
    headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Call {
    pub fn header(&self, name: &str) -> &str {
        let found = self.headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value.as_str()).unwrap_or_default()
    }

    /// The body as text, for looking at the multipart form.
    pub fn form(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// The value of one text field of the form.
    pub fn field(&self, name: &str) -> Option<String> {
        let start = format!("name=\"{name}\"\r\n\r\n");
        let form = self.form();
        let (_, rest) = form.split_once(&start)?;
        rest.split("\r\n").next().map(str::to_string)
    }
}

#[derive(Clone)]
pub struct Reply {
    status: u16,
    body: Vec<u8>,
    headers: Vec<(&'static str, String)>,
}

impl Reply {
    pub fn image() -> Self {
        Self {
            status: 200,
            body: b"ok-image".to_vec(),
            headers: vec![("Content-Type", "image/webp".into())],
        }
    }

    pub fn json(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            body: body.into().into_bytes(),
            headers: vec![("Content-Type", "application/json".into())],
        }
    }

    pub fn error(status: u16, code: &str) -> Self {
        let body = format!(r#"{{"error":{{"code":"{code}","message":"{code} happened","details":{{}}}}}}"#);
        Self::json(status, body)
    }

    pub fn header(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }
}

#[derive(Default)]
struct State {
    calls: Mutex<Vec<Call>>,
    replies: Mutex<VecDeque<Reply>>,
    delay: Mutex<Duration>,
    running: Mutex<usize>,
    most_running: Mutex<usize>,
}

/// Requests beyond the scripted replies get an image.
pub struct Stub {
    pub url: String,
    state: Arc<State>,
}

impl Stub {
    pub fn start() -> Self {
        Self::replying([])
    }

    pub fn replying(replies: impl IntoIterator<Item = Reply>) -> Self {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let address = server.server_addr().to_ip().expect("an IP address");
        let state = Arc::new(State::default());
        state.replies.lock().unwrap().extend(replies);
        let shared = state.clone();
        std::thread::spawn(move || {
            for request in server.incoming_requests() {
                let shared = shared.clone();
                std::thread::spawn(move || answer(&shared, request));
            }
        });
        Self {
            url: format!("http://{address}"),
            state,
        }
    }

    pub fn slow(self, delay: Duration) -> Self {
        *self.state.delay.lock().unwrap() = delay;
        self
    }

    pub fn client(&self) -> Client {
        Client::builder("test-key").base_url(&self.url).build().unwrap()
    }

    pub fn calls(&self) -> std::sync::MutexGuard<'_, Vec<Call>> {
        self.state.calls.lock().unwrap()
    }

    pub fn most_running(&self) -> usize {
        *self.state.most_running.lock().unwrap()
    }
}

fn answer(state: &State, mut request: tiny_http::Request) {
    let mut body = Vec::new();
    request.as_reader().read_to_end(&mut body).unwrap();
    {
        let mut running = state.running.lock().unwrap();
        *running += 1;
        let mut most = state.most_running.lock().unwrap();
        *most = (*most).max(*running);
    }
    let headers = request.headers().iter();
    let call = Call {
        method: request.method().to_string(),
        path: request.url().to_string(),
        headers: headers.map(|h| (h.field.to_string(), h.value.to_string())).collect(),
        body,
    };
    state.calls.lock().unwrap().push(call);
    let reply = state.replies.lock().unwrap().pop_front().unwrap_or_else(Reply::image);
    let delay = *state.delay.lock().unwrap();
    std::thread::sleep(delay);
    let mut response = tiny_http::Response::from_data(reply.body).with_status_code(reply.status);
    for (name, value) in reply.headers {
        response.add_header(tiny_http::Header::from_bytes(name, value).unwrap());
    }
    *state.running.lock().unwrap() -= 1;
    // The caller may have gone away, which some tests do on purpose.
    let _ = request.respond(response);
}

pub fn small_file() -> File {
    File::bytes(b"img".to_vec())
}

/// Runs `process_many` to its end.
pub async fn collect<I>(client: &Client, files: I, options: ManyOptions) -> Vec<FileResult>
where
    I: IntoIterator<Item = File> + Send + 'static,
    I::IntoIter: Send + 'static,
{
    let mut receiver = client.process_many(files, options).unwrap();
    let mut results = Vec::new();
    while let Some(result) = receiver.recv().await {
        results.push(result);
    }
    results
}
