//! A loopback fixture for the production MausBot HTTP client.
use super::*;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    thread::JoinHandle,
    time::Duration,
};

pub(crate) fn serve(steps: Vec<(&str, u16, Value)>) -> (String, JoinHandle<Vec<Value>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let script: Vec<_> = steps
        .into_iter()
        .map(|(line, status, response)| (format!("{line} "), status, response.to_string()))
        .collect();
    let handle = std::thread::spawn(move || {
        script.into_iter().map(|(expected, status, response)| {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert!(line.starts_with(&expected), "expected {expected}, received {line}");
            let mut length = 0;
            loop {
                line.clear();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
            }
            let mut buffer = vec![0; length];
            reader.read_exact(&mut buffer).unwrap();
            write!(stream, "HTTP/1.1 {status} Fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).unwrap();
            if buffer.is_empty() { Value::Null } else { serde_json::from_slice(&buffer).unwrap() }
        }).collect()
    });
    (url, handle)
}
