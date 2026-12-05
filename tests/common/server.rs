//! A local HTTP server on `127.0.0.1`, like `LocalHttpServer.php` with its `router.php`. It
//! logs every request and answers the same routes.

#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// One request the server received.
#[derive(Debug, Clone, Default)]
pub struct Logged {
    pub path: String,
    pub query: String,
    pub method: String,
    pub authorization: String,
    pub cookie: String,
    pub host: String,
    pub referer: String,
}

#[derive(Clone)]
pub struct LocalServer {
    port: u16,
    log: Arc<Mutex<Vec<Logged>>>,
}

impl LocalServer {
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let log = Arc::new(Mutex::new(Vec::new()));

        let server = Self { port, log: log.clone() };
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(answer(stream, log.clone()));
            }
        });

        server
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// A URL on the server through the `allowed.test` name.
    pub fn url(&self, path: &str) -> String {
        format!("http://allowed.test:{}{path}", self.port)
    }

    pub fn requests(&self) -> Vec<Logged> {
        self.log.lock().unwrap().clone()
    }

    pub fn paths(&self) -> Vec<String> {
        self.requests().into_iter().map(|row| row.path).collect()
    }

    pub fn queries(&self) -> Vec<String> {
        self.requests().into_iter().map(|row| row.query).collect()
    }

    pub fn clear(&self) {
        self.log.lock().unwrap().clear();
    }
}

async fn answer(mut stream: TcpStream, log: Arc<Mutex<Vec<Logged>>>) {
    let mut buffer = Vec::new();
    let mut chunk = [0; 4096];

    while !buffer.windows(4).any(|window| window == b"\r\n\r\n") {
        match stream.read(&mut chunk).await {
            Ok(0) | Err(_) => return,
            Ok(read) => buffer.extend_from_slice(&chunk[..read]),
        }
    }

    let head = String::from_utf8_lossy(&buffer).to_string();
    let mut lines = head.split("\r\n");
    let mut request_line = lines.next().unwrap_or_default().split(' ');
    let method = request_line.next().unwrap_or_default().to_owned();
    let target = request_line.next().unwrap_or("/").to_owned();
    let headers: HashMap<String, String> = lines
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_lowercase(), value.trim().to_owned()))
        .collect();
    let (path, query) = target
        .split_once('?')
        .map_or((target.clone(), String::new()), |(path, query)| {
            (path.to_owned(), query.to_owned())
        });
    let header = |name: &str| headers.get(name).cloned().unwrap_or_default();

    log.lock().unwrap().push(Logged {
        path: path.clone(),
        query: query.clone(),
        method,
        authorization: header("authorization"),
        cookie: header("cookie"),
        host: header("host"),
        referer: header("referer"),
    });

    let params: HashMap<String, String> = url::form_urlencoded::parse(query.as_bytes()).into_owned().collect();
    let param = |name: &str| params.get(name).cloned().unwrap_or_default();
    let number = |name: &str| param(name).parse::<i64>().unwrap_or(0);
    let redirect_code = || match number("code") {
        code @ (301 | 302 | 303 | 307 | 308) => code,
        _ => 302,
    };

    let (status, extra, body) = match path.as_str() {
        "/go" => {
            let to = params.get("to").cloned().unwrap_or_else(|| "/secret".to_owned());
            (redirect_code(), vec![format!("Location: {to}")], "redirect")
        }
        "/chain" if number("i") >= number("n") => (200, vec![], "done"),
        "/chain" => (
            302,
            vec![format!("Location: /chain?i={}&n={}", number("i") + 1, number("n"))],
            "redirect",
        ),
        "/set-cookie" => (
            302,
            vec![
                "Set-Cookie: consent=yes; Path=/".to_owned(),
                "Location: /read-cookie".to_owned(),
            ],
            "redirect",
        ),
        "/to-other" => (
            302,
            vec![format!("Location: http://other.test:{}/landed", param("port"))],
            "redirect",
        ),
        "/pause" => {
            let pause = number("ms").clamp(0, 5000) as u64;
            tokio::time::sleep(Duration::from_millis(pause)).await;
            match params.get("to").filter(|to| !to.is_empty()) {
                Some(to) => (302, vec![format!("Location: {to}")], "redirect"),
                None => (200, vec![], "ok"),
            }
        }
        "/secret" => (200, vec![], "LEAKED"),
        _ => (200, vec![], "ok"),
    };

    let mut response = format!(
        "HTTP/1.1 {status} X\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    for line in extra {
        response.push_str(&line);
        response.push_str("\r\n");
    }
    response.push_str("\r\n");
    response.push_str(body);

    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}
