use super::*;
use super::{
    addresses::endpoints,
    events::{next_frame, Told},
    peers::peer_text,
};
use crate::{credentials::SecretStore, http::Parse};
use std::{
    io::{Read, Write},
    time::Instant,
};

#[derive(Clone, PartialEq, Serialize)]
struct Item(String);
impl Record for Item {
    fn id(&self) -> String {
        self.0.clone()
    }
    fn device_id(&self) -> &str {
        "fixture"
    }
    fn is_visible(&self, _: i64) -> bool {
        true
    }
    fn modified_at_ms(&self) -> i64 {
        0
    }
    fn same_content(&self, other: &Self) -> bool {
        self == other
    }
}

#[derive(Debug)]
struct NoCertificate;
impl rustls::server::ResolvesServerCert for NoCertificate {
    fn resolve(
        &self,
        _: rustls::server::ClientHello<'_>,
    ) -> Option<Arc<rustls::sign::CertifiedKey>> {
        panic!("address projection must not open TLS")
    }
}
#[derive(Default)]
struct Secrets(Mutex<BTreeMap<String, Vec<u8>>>);
impl SecretStore for Secrets {
    fn read(&self, _: &str, account: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.0.lock().unwrap().get(account).cloned())
    }
    fn write(&self, _: &str, account: &str, bytes: &[u8]) -> Result<()> {
        self.0
            .lock()
            .unwrap()
            .insert(account.to_owned(), bytes.to_vec());
        Ok(())
    }
}

fn fixture_server(device: &str, name: &str) -> LanServer<Item> {
    let directory = std::env::temp_dir().join(format!("lan-address-{}", uuid::Uuid::new_v4()));
    let credentials =
        Credentials::new(device, directory.clone(), Arc::new(Secrets::default())).unwrap();
    let tls = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_cert_resolver(Arc::new(NoCertificate));
    let identity = Identity {
        certificate: vec![],
        fingerprint: "fixture-certificate".into(),
        tls: Arc::new(tls),
    };
    LanServer::new(
        device.into(),
        name.into(),
        credentials,
        Arc::new(Mutex::new(
            SnapshotCache::<Item>::new(device.into(), name.into(), directory.join("cursor.json"))
                .unwrap(),
        )),
        identity,
        Arc::new(|_, _| Ok(None)),
    )
}

#[test]
fn connection_projection_follows_address_and_account_without_stale_cache() {
    let server = fixture_server("fixture", "Fixture");
    assert!(server.set_account(Some("first-account")).unwrap().is_none());
    assert!(server.set_endpoints(Some("https://192.0.2.1:1234".into()), vec![]));
    let first = server.local_connection().unwrap();
    assert!(first.get("alternateEndpoints").is_none());
    assert!(!server.set_endpoints(Some("https://192.0.2.1:1234".into()), vec![]));
    assert!(server.set_endpoints(Some("https://192.0.2.2:1234".into()), vec![]));
    let connection = server.local_connection().unwrap();
    assert_eq!(connection["endpoint"], "https://192.0.2.2:1234");
    assert_eq!(connection["token"], first["token"]);
    // An overlay address coming or going is a change of its own.
    let tailnet = vec!["https://100.64.0.1:1234".to_string()];
    assert!(server.set_endpoints(Some("https://192.0.2.2:1234".into()), tailnet.clone()));
    assert!(!server.set_endpoints(Some("https://192.0.2.2:1234".into()), tailnet.clone()));
    assert_eq!(
        server.local_connection().unwrap()["alternateEndpoints"],
        json!(["https://100.64.0.1:1234"])
    );
    assert_eq!(
        server.status()["alternateEndpoints"],
        json!(["https://100.64.0.1:1234"])
    );
    assert!(server.set_endpoints(Some("https://192.0.2.2:1234".into()), vec![]));
    assert!(server
        .local_connection()
        .unwrap()
        .get("alternateEndpoints")
        .is_none());
    assert!(server.set_endpoints(None, vec![]));
    assert!(server.local_connection().is_none());
    assert!(server.set_endpoints(Some("https://192.0.2.3:1234".into()), vec![]));
    assert_eq!(server.local_connection().unwrap()["token"], first["token"]);
    server.set_account(None).unwrap();
    assert!(server.local_connection().is_none());
    let other = server.set_account(Some("second-account")).unwrap().unwrap();
    assert_ne!(other["token"], first["token"]);
    assert_eq!(other["endpoint"], "https://192.0.2.3:1234");
}

#[test]
fn the_lan_address_leads_and_overlay_addresses_follow_once() {
    let lan = vec!["192.168.1.19".to_string(), "192.168.2.4".to_string()];
    let overlay = vec!["100.64.0.1".to_string()];
    assert_eq!(
        endpoints(&lan, &overlay, 52724),
        (
            Some("https://192.168.1.19:52724".into()),
            vec!["https://100.64.0.1:52724".into()]
        )
    );
    // Without a LAN address the overlay address leads; Windows lists it in both.
    assert_eq!(
        endpoints(&[], &overlay, 52724),
        (Some("https://100.64.0.1:52724".into()), vec![])
    );
    assert_eq!(
        endpoints(&overlay, &overlay, 52724),
        (Some("https://100.64.0.1:52724".into()), vec![])
    );
    assert_eq!(endpoints(&lan, &[], 52724).1, Vec::<String>::new());
    // A self-assigned address (a cable to a display) is passed over.
    let cabled = vec!["169.254.114.7".to_string(), "192.168.50.220".to_string()];
    assert_eq!(
        endpoints(&cabled, &[], 52724).0,
        Some("https://192.168.50.220:52724".into())
    );
    assert_eq!(endpoints(&cabled[..1], &[], 52724), (None, vec![]));
    assert_eq!(endpoints(&[], &[], 52724), (None, vec![]));
}

#[test]
fn an_event_stream_carries_changes_from_where_it_stands() {
    let folder = std::env::temp_dir().join(format!("lan-stream-{}", std::process::id()));
    crate::fs::private_dir(&folder).unwrap();
    let mut cache =
        SnapshotCache::<Item>::new("fixture".into(), "Mac".into(), folder.join("cursor.json"))
            .unwrap();
    let text = |frame: Option<Vec<u8>>| frame.map(|f| String::from_utf8(f).unwrap());
    let signal = cache.signal();
    let before = signal.current();
    cache.update(&[Item("a".into())], 1_000).unwrap();
    assert!(signal.current() > before, "a commit wakes the streams");
    let start = cache.head().unwrap().cursor.clone();

    // A stream told this cursor gets nothing until the next commit, and then its change set.
    let mut told = Told {
        revision: String::new(),
        cursor: Some(start.clone()),
    };
    let first = text(next_frame(&cache, true, &mut told)).unwrap();
    assert!(first.starts_with("event: revision\n"), "{first}");
    assert!(next_frame(&cache, true, &mut told).is_none());
    cache
        .update(&[Item("a".into()), Item("b".into())], 2_000)
        .unwrap();
    let head = cache.head().unwrap().cursor.clone();
    let frame = text(next_frame(&cache, true, &mut told)).unwrap();
    let (header, data) = frame.trim_end().split_once("\ndata: ").unwrap();
    assert_eq!(
        header,
        format!("id: {}\nevent: changes", head.query_value())
    );
    let range: Value = serde_json::from_str(data).unwrap();
    assert_eq!(range["fromCursor"], json!(start));
    assert_eq!(range["toCursor"], json!(head));
    assert_eq!(range["records"], json!(["b"]));
    assert_eq!(told.cursor.as_ref(), Some(&head));

    // A stream that does not take changes keeps getting the revision notice.
    let mut old = Told {
        revision: String::new(),
        cursor: Some(start.clone()),
    };
    assert!(text(next_frame(&cache, false, &mut old))
        .unwrap()
        .starts_with("event: revision\n"));

    // A cursor the cache cannot go on from asks the phone for a whole reading.
    let mut lost = Told {
        revision: String::new(),
        cursor: crate::Cursor::new(500, 3),
    };
    assert!(text(next_frame(&cache, true, &mut lost))
        .unwrap()
        .starts_with("event: reset\n"));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn an_event_stream_may_ask_from_a_cursor() {
    let ask = |head: &str| {
        let Parse::Request(request) = Request::parse(head.as_bytes()) else {
            panic!("{head}")
        };
        request
    };
    let request = ask("GET /v1/events?since=2026-10-25T00:00:00.000Z,4 HTTP/1.1\r\nX-AgentHUD-Stream: changes\r\n\r\n");
    assert!(request.streams_changes());
    assert_eq!(request.cursor().unwrap().change_sequence, 4);
    assert!(!ask("GET /v1/events HTTP/1.1\r\n\r\n").streams_changes());
    assert!(matches!(
        Request::parse(b"GET /v1/snapshot?since=x HTTP/1.1\r\n\r\n"),
        Parse::Invalid
    ));
}

/// Accepts the fixture's throwaway certificate: the test is about the stream, not the pin.
#[derive(Debug)]
struct AnyCertificate;
impl rustls::client::danger::ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &[rustls::pki_types::CertificateDer<'_>],
        _: &rustls::pki_types::ServerName<'_>,
        _: &[u8],
        _: rustls::pki_types::UnixTime,
    ) -> std::result::Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &rustls::DigitallySignedStruct,
    ) -> std::result::Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }
    fn verify_tls13_signature(
        &self,
        _: &[u8],
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &rustls::DigitallySignedStruct,
    ) -> std::result::Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        vec![rustls::SignatureScheme::ECDSA_NISTP256_SHA256]
    }
}

#[test]
fn a_commit_reaches_an_open_stream_at_once() {
    use ring::signature::{EcdsaKeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
    let directory = std::env::temp_dir().join(format!("lan-live-{}", uuid::Uuid::new_v4()));
    let credentials =
        Credentials::new("fixture", directory.clone(), Arc::new(Secrets::default())).unwrap();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(
        &ECDSA_P256_SHA256_ASN1_SIGNING,
        &ring::rand::SystemRandom::new(),
    )
    .unwrap();
    let key = rustls::crypto::ring::sign::any_ecdsa_type(&rustls::pki_types::PrivateKeyDer::Pkcs8(
        pkcs8.as_ref().to_vec().into(),
    ))
    .unwrap();
    let identity = Identity::from_signer(vec![0x30, 0x00], key).unwrap();
    let cache = Arc::new(Mutex::new(
        SnapshotCache::<Item>::new(
            "fixture".into(),
            "Fixture".into(),
            directory.join("cursor.json"),
        )
        .unwrap(),
    ));
    cache
        .lock()
        .unwrap()
        .update(&[Item("a".into())], 1_000)
        .unwrap();
    let since = cache.lock().unwrap().head().unwrap().cursor.clone();
    let mut server = LanServer::new(
        "fixture".into(),
        "Fixture".into(),
        credentials,
        cache.clone(),
        identity,
        Arc::new(|_, _| Ok(None)),
    );
    let port = server
        .start_at(SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, 0)))
        .unwrap();
    server.set_account(Some("account")).unwrap();
    let token = server
        .shared
        .credentials
        .lock()
        .unwrap()
        .automatic_credential()
        .unwrap()
        .to_owned();

    let client = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .dangerous()
    .with_custom_certificate_verifier(Arc::new(AnyCertificate))
    .with_no_client_auth();
    let socket = TcpStream::connect(("127.0.0.1", port)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let session =
        rustls::ClientConnection::new(Arc::new(client), "localhost".try_into().unwrap()).unwrap();
    let mut stream = rustls::StreamOwned::new(session, socket);
    write!(
        stream,
        "GET /v1/events?since={} HTTP/1.1\r\nHost: fixture\r\nAuthorization: Bearer {token}\r\nX-AgentHUD-Stream: changes\r\n\r\n",
        since.query_value()
    )
    .unwrap();
    stream.flush().unwrap();
    let mut received = String::new();
    let mut next_event = |stream: &mut rustls::StreamOwned<_, _>| -> String {
        loop {
            if let Some(end) = received.find("\n\n") {
                let event: String = received.drain(..end + 2).collect();
                if event.starts_with("HTTP/1.1") {
                    continue;
                }
                return event;
            }
            let mut chunk = [0u8; 4096];
            let size = stream.read(&mut chunk).expect("a frame within 3 s");
            received.push_str(std::str::from_utf8(&chunk[..size]).unwrap());
            if let Some(start) = received.find("\r\n\r\n") {
                received.drain(..start + 4);
            }
        }
    };
    // Connected at the head: the revision, as a heartbeat would say.
    assert!(next_event(&mut stream).starts_with("event: revision\n"));

    let committed = Instant::now();
    cache
        .lock()
        .unwrap()
        .update(&[Item("a".into()), Item("b".into())], 2_000)
        .unwrap();
    let event = next_event(&mut stream);
    assert!(
        committed.elapsed() < Duration::from_millis(500),
        "waited {:?}",
        committed.elapsed()
    );
    assert!(event.contains("\nevent: changes\n"), "{event}");
    assert!(event.contains("\"records\":[\"b\"]"), "{event}");
    server.stop(false).unwrap();
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn what_a_peer_says_of_itself_is_trimmed_and_bounded() {
    let request = |value: &str| Request {
        method: "GET".into(),
        path: "/".into(),
        query: None,
        headers: BTreeMap::from([("x-agenthud-client-version".into(), value.into())]),
        body: Vec::new(),
        nearby: false,
    };
    let said = |value: &str| peer_text(&request(value), "x-agenthud-client-version");
    assert_eq!(said(" 1.7.4 (96) ").as_deref(), Some("1.7.4 (96)"));
    assert_eq!(said("   "), None);
    assert_eq!(said("1.7\n(96)"), None);
    assert_eq!(said(&"9".repeat(41)), None);
    assert_eq!(said(&"9".repeat(40)).map(|v| v.len()), Some(40));
}

#[test]
fn a_host_route_may_answer_with_json() {
    use ring::signature::{EcdsaKeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
    let directory = std::env::temp_dir().join(format!("lan-route-{}", uuid::Uuid::new_v4()));
    let credentials =
        Credentials::new("fixture", directory.clone(), Arc::new(Secrets::default())).unwrap();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(
        &ECDSA_P256_SHA256_ASN1_SIGNING,
        &ring::rand::SystemRandom::new(),
    )
    .unwrap();
    let key = rustls::crypto::ring::sign::any_ecdsa_type(&rustls::pki_types::PrivateKeyDer::Pkcs8(
        pkcs8.as_ref().to_vec().into(),
    ))
    .unwrap();
    let identity = Identity::from_signer(vec![0x30, 0x00], key).unwrap();
    let cache = Arc::new(Mutex::new(
        SnapshotCache::<Item>::new(
            "fixture".into(),
            "Fixture".into(),
            directory.join("cursor.json"),
        )
        .unwrap(),
    ));
    let mut server = LanServer::new(
        "fixture".into(),
        "Fixture".into(),
        credentials,
        cache,
        identity,
        Arc::new(|request, _| {
            Ok((request.path == "/v1/echo").then(|| Handled {
                status: 200,
                remember: false,
                body: Some(serde_json::json!({
                    "echo": String::from_utf8_lossy(&request.body),
                    "nearby": request.nearby,
                })),
            }))
        }),
    );
    let port = server
        .start_at(SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, 0)))
        .unwrap();
    server.set_account(Some("account")).unwrap();
    let token = server
        .shared
        .credentials
        .lock()
        .unwrap()
        .automatic_credential()
        .unwrap()
        .to_owned();
    let client = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .dangerous()
    .with_custom_certificate_verifier(Arc::new(AnyCertificate))
    .with_no_client_auth();
    let socket = TcpStream::connect(("127.0.0.1", port)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let session =
        rustls::ClientConnection::new(Arc::new(client), "localhost".try_into().unwrap()).unwrap();
    let mut stream = rustls::StreamOwned::new(session, socket);
    write!(
        stream,
        "POST /v1/echo HTTP/1.1\r\nHost: fixture\r\nAuthorization: Bearer {token}\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi"
    )
    .unwrap();
    stream.flush().unwrap();
    let mut response = Vec::new();
    let _ = stream.read_to_end(&mut response);
    let response = String::from_utf8_lossy(&response);
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(
        response
            .to_ascii_lowercase()
            .contains("content-type: application/json"),
        "{response}"
    );
    // A caller on this computer itself counts as on its network.
    assert!(
        response.ends_with("{\"echo\":\"hi\",\"nearby\":true}"),
        "{response}"
    );
    server.stop(false).unwrap();
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_link_answers_requests_pushes_changes_and_reaches_the_host() {
    use ring::signature::{EcdsaKeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
    use tungstenite::Message;
    let directory = std::env::temp_dir().join(format!("lan-link-{}", uuid::Uuid::new_v4()));
    let credentials =
        Credentials::new("fixture", directory.clone(), Arc::new(Secrets::default())).unwrap();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(
        &ECDSA_P256_SHA256_ASN1_SIGNING,
        &ring::rand::SystemRandom::new(),
    )
    .unwrap();
    let key = rustls::crypto::ring::sign::any_ecdsa_type(&rustls::pki_types::PrivateKeyDer::Pkcs8(
        pkcs8.as_ref().to_vec().into(),
    ))
    .unwrap();
    let identity = Identity::from_signer(vec![0x30, 0x00], key).unwrap();
    let cache = Arc::new(Mutex::new(
        SnapshotCache::<Item>::new(
            "fixture".into(),
            "Fixture".into(),
            directory.join("cursor.json"),
        )
        .unwrap(),
    ));
    cache
        .lock()
        .unwrap()
        .update(&[Item("a".into())], 1_000)
        .unwrap();
    let mut server = LanServer::new(
        "fixture".into(),
        "Fixture".into(),
        credentials,
        cache.clone(),
        identity,
        Arc::new(|request, _| {
            Ok((request.path == "/v1/echo").then(|| Handled {
                status: 202,
                remember: false,
                body: Some(serde_json::json!({
                    "echo": String::from_utf8_lossy(&request.body),
                    "nearby": request.nearby,
                })),
            }))
        }),
    );
    let port = server
        .start_at(SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, 0)))
        .unwrap();
    server.set_account(Some("account")).unwrap();
    let token = server
        .shared
        .credentials
        .lock()
        .unwrap()
        .automatic_credential()
        .unwrap()
        .to_owned();
    let client = Arc::new(
        rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AnyCertificate))
        .with_no_client_auth(),
    );
    let open = |token: &str| {
        let socket = TcpStream::connect(("127.0.0.1", port)).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let session =
            rustls::ClientConnection::new(client.clone(), "localhost".try_into().unwrap()).unwrap();
        let request = tungstenite::http::Request::builder()
            .uri("wss://localhost/v1/link")
            .header("Host", "fixture")
            .header("Authorization", format!("Bearer {token}"))
            .header("Connection", "Upgrade")
            .header("Upgrade", "websocket")
            .header("Sec-WebSocket-Version", "13")
            .header(
                "Sec-WebSocket-Key",
                tungstenite::handshake::client::generate_key(),
            )
            .body(())
            .unwrap();
        tungstenite::client::client(request, rustls::StreamOwned::new(session, socket))
            .ok()
            .map(|(link, _)| link)
    };
    // Without the credential there is no link.
    assert!(open("0000").is_none());

    let mut link = open(&token).unwrap();
    let ask = |link: &mut tungstenite::WebSocket<_>, message: Value| -> Value {
        link.send(Message::Text(message.to_string().into()))
            .unwrap();
        match link.read().expect("an answer within 3 s") {
            Message::Text(text) => serde_json::from_str(text.as_str()).unwrap(),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(ask(&mut link, json!({"ping":7})), json!({"pong":7}));
    let snapshot = ask(
        &mut link,
        json!({"id":1,"method":"GET","path":"/v1/snapshot"}),
    );
    assert_eq!(snapshot["status"], 200);
    assert_eq!(snapshot["body"]["records"], json!(["a"]));
    // The host's routes answer here as they do a request of its own.
    let echo = ask(
        &mut link,
        json!({"id":2,"method":"POST","path":"/v1/echo","body":{"text":"hi"}}),
    );
    assert_eq!(
        echo,
        json!({"id":2,"status":202,"body":{"echo":"{\"text\":\"hi\"}","nearby":true}})
    );
    assert_eq!(
        ask(
            &mut link,
            json!({"id":3,"method":"POST","path":"/v1/unknown"})
        )["status"],
        404
    );

    // A feed from where the reader stands: where the computer is, then each
    // change as it is committed.
    let subscribed = ask(
        &mut link,
        json!({"id":"feed","method":"GET","path":"/v1/events","cursor":snapshot["body"]["cursor"]}),
    );
    assert_eq!(subscribed["status"], 200);
    let next = |link: &mut tungstenite::WebSocket<_>| -> Value {
        match link.read().expect("an event within 3 s") {
            Message::Text(text) => serde_json::from_str(text.as_str()).unwrap(),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(next(&mut link)["event"], "revision");
    let committed = Instant::now();
    cache
        .lock()
        .unwrap()
        .update(&[Item("a".into()), Item("b".into())], 2_000)
        .unwrap();
    let event = next(&mut link);
    assert!(
        committed.elapsed() < Duration::from_millis(500),
        "waited {:?}",
        committed.elapsed()
    );
    assert_eq!(
        (&event["id"], &event["event"]),
        (&json!("feed"), &json!("changes"))
    );
    assert_eq!(event["data"]["records"], json!(["b"]));
    assert_eq!(server.status()["peers"][0]["online"], true);
    server.stop(false).unwrap();
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_request_may_carry_a_megabyte_and_no_more() {
    let request = |size: usize| {
        let body = "a".repeat(size);
        format!("POST /v1/prompt HTTP/1.1\r\nContent-Length: {size}\r\n\r\n{body}")
    };
    assert!(matches!(
        Request::parse(request(1024 * 1024).as_bytes()),
        Parse::Request(_)
    ));
    assert!(matches!(
        Request::parse(request(1024 * 1024 + 32 * 1024).as_bytes()),
        Parse::Invalid
    ));
}

/// The side, in modules, of the QR code in a pairing picture.
fn modules(image: &Value) -> u32 {
    use base64::Engine;
    let svg = image
        .as_str()
        .unwrap()
        .strip_prefix("data:image/svg+xml;base64,")
        .and_then(|b64| base64::engine::general_purpose::STANDARD.decode(b64).ok())
        .map(|bytes| String::from_utf8(bytes).unwrap())
        .unwrap();
    let side: u32 = svg
        .split("viewBox=\"0 0 ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|side| side.parse().ok())
        .unwrap();
    // Four pixels a module, four modules of white margin on each side.
    side / 4 - 8
}

/// The pairing codes of a computer with a LAN and a Tailscale address: the
/// full one at error correction L with a 128-bit token is at most 97 modules
/// across (version 20; it was 113, version 24, at M with a 256-bit token and
/// the relay named), the short one 29 (version 3). Neither names a relay.
#[test]
fn the_pairing_codes_stay_scannable() {
    let server = fixture_server(
        "8C1F3E2A-5B7D-4E9F-A0B1-C2D3E4F5A6B7",
        "Someone's MacBook Pro",
    );
    // As if started, without opening a port.
    server.shared.stop.store(false, Ordering::Release);
    server.set_endpoints(
        Some("https://192.168.50.220:52486".into()),
        vec!["https://100.69.88.16:52486".into()],
    );
    let made = server.invitation(1_765_100_000_000).unwrap();
    let token = made["invitation"]["token"].as_str().unwrap();
    assert_eq!(token.len(), 32);
    assert!(token.bytes().all(|b| b.is_ascii_hexdigit()));
    assert!(made["invitation"].get("relay").is_none());
    assert!(modules(&made["image"]) <= 97);
    assert_eq!(modules(&made["short"]["image"]), 29);
    let (_, ip, port) = crate::handoff::parse(made["short"]["uri"].as_str().unwrap()).unwrap();
    assert_eq!((ip.to_string(), port), ("192.168.50.220".into(), 52486));
    // A computer reached only at an IPv6 address has no short code.
    server.set_endpoints(Some("https://[fd7a:115c:a1e0::1]:52486".into()), vec![]);
    assert!(server.invitation(1_765_100_000_000).unwrap()["short"].is_null());
}

/// A phone that scanned the short code fetches the full link once, sealed for
/// it, before it holds any credential; then no more, and never with another
/// name. A new code, or the full one used, closes the hand-off.
#[test]
fn the_short_code_hands_over_the_full_link_once() {
    use ring::signature::{EcdsaKeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
    let directory = std::env::temp_dir().join(format!("lan-handoff-{}", uuid::Uuid::new_v4()));
    let credentials =
        Credentials::new("fixture", directory.clone(), Arc::new(Secrets::default())).unwrap();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(
        &ECDSA_P256_SHA256_ASN1_SIGNING,
        &ring::rand::SystemRandom::new(),
    )
    .unwrap();
    let key = rustls::crypto::ring::sign::any_ecdsa_type(&rustls::pki_types::PrivateKeyDer::Pkcs8(
        pkcs8.as_ref().to_vec().into(),
    ))
    .unwrap();
    let identity = Identity::from_signer(vec![0x30, 0x00], key).unwrap();
    let cache = Arc::new(Mutex::new(
        SnapshotCache::<Item>::new(
            "fixture".into(),
            "Fixture".into(),
            directory.join("cursor.json"),
        )
        .unwrap(),
    ));
    let mut server = LanServer::new(
        "fixture".into(),
        "Fixture".into(),
        credentials,
        cache,
        identity,
        Arc::new(|_, _| Ok(None)),
    );
    let port = server
        .start_at(SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, 0)))
        .unwrap();
    server.set_endpoints(Some(format!("https://127.0.0.1:{port}")), vec![]);
    let ask = |method: &str, path: &str, body: &str| -> (String, Vec<u8>) {
        let client = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AnyCertificate))
        .with_no_client_auth();
        let socket = TcpStream::connect(("127.0.0.1", port)).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let session =
            rustls::ClientConnection::new(Arc::new(client), "localhost".try_into().unwrap())
                .unwrap();
        let mut stream = rustls::StreamOwned::new(session, socket);
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: fixture\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        stream.flush().unwrap();
        let mut response = Vec::new();
        let _ = stream.read_to_end(&mut response);
        let at = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&response[..at]).into_owned();
        (head, response[at + 4..].to_vec())
    };
    let get = |path: &str| ask("GET", path, "");
    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let now = chrono::Utc::now().timestamp_millis();

    let made = server.invitation(now).unwrap();
    let (secret, ip, at) = crate::handoff::parse(made["short"]["uri"].as_str().unwrap()).unwrap();
    assert_eq!((ip, at), (std::net::Ipv4Addr::LOCALHOST, port));
    let (id, key) = crate::handoff::derive(&secret);
    let path = format!("/v1/handoff/{}", hex(&id));
    // Another name gets nothing, and does not close the hand-off.
    assert!(get(&format!("/v1/handoff/{}", hex(&[0u8; 16])))
        .0
        .starts_with("HTTP/1.1 404"));
    let (head, sealed) = get(&path);
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    let link = crate::handoff::open(&id, &key, &sealed).unwrap();
    assert_eq!(
        String::from_utf8(link).unwrap(),
        made["uri"].as_str().unwrap()
    );
    // Sealed for this name and key only.
    assert!(crate::handoff::open(&[0u8; 16], &key, &sealed).is_none());
    assert!(get(&path).0.starts_with("HTTP/1.1 404"));

    // A new code closes the last one's hand-off.
    let first = server.invitation(now).unwrap();
    let (secret, _, _) = crate::handoff::parse(first["short"]["uri"].as_str().unwrap()).unwrap();
    server.invitation(now).unwrap();
    assert!(get(&format!(
        "/v1/handoff/{}",
        hex(&crate::handoff::derive(&secret).0)
    ))
    .0
    .starts_with("HTTP/1.1 404"));

    // The full code used closes the short one's.
    let made = server.invitation(now).unwrap();
    let (secret, _, _) = crate::handoff::parse(made["short"]["uri"].as_str().unwrap()).unwrap();
    let token = made["invitation"]["token"].as_str().unwrap();
    let pair = json!({"token":token,"clientID":"8C1F3E2A-5B7D-4E9F-A0B1-C2D3E4F5A6B7"});
    assert!(ask("POST", "/v1/pair", &pair.to_string())
        .0
        .starts_with("HTTP/1.1 200"));
    assert!(get(&format!(
        "/v1/handoff/{}",
        hex(&crate::handoff::derive(&secret).0)
    ))
    .0
    .starts_with("HTTP/1.1 404"));
    server.stop(false).unwrap();
    let _ = std::fs::remove_dir_all(&directory);
}
