//! End-to-end protocol tests: simulator → pipeline → server → WebSocket.
//! These run on every OS (no Raw Input involved), including CI.

use std::time::Duration;

use futures_util::StreamExt;
use inputviz_app::{start, InputSource};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;

async fn local_listener() -> TcpListener {
    TcpListener::bind("127.0.0.1:0").await.unwrap()
}

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

async fn next_json(ws: &mut Ws) -> Value {
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(10), ws.next())
            .await
            .expect("timed out waiting for a message")
            .expect("stream ended")
            .expect("websocket error");
        if let Message::Text(t) = msg {
            return serde_json::from_str(&t).unwrap();
        }
    }
}

#[tokio::test]
async fn simulated_input_reaches_websocket_clients() {
    let core = start(local_listener().await, InputSource::Simulated, false).unwrap();
    let url = format!("ws://{}/ws", core.addr);
    let (mut ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();

    let hello = next_json(&mut ws).await;
    assert_eq!(hello["type"], "hello");
    assert_eq!(hello["app"], "inputviz");
    assert_eq!(hello["protocol"], shared::PROTOCOL_VERSION);
    assert_eq!(hello["paused"], false);

    let (mut saw_key, mut saw_motion) = (false, false);
    while !(saw_key && saw_motion) {
        let m = next_json(&mut ws).await;
        match m["type"].as_str().unwrap() {
            "key" => {
                assert!(m["key"].is_string());
                assert!(m["down"].is_boolean());
                saw_key = true;
            }
            "motion" => {
                assert!(m["dx"].is_i64() && m["dy"].is_i64());
                assert!(m["wheelX"].is_i64() && m["wheelY"].is_i64());
                saw_motion = true;
            }
            "button" | "paused" => {}
            other => panic!("unexpected message type {other}"),
        }
    }

    // Pausing is announced, and nothing but the announcement arrives.
    core.pause.send(true).unwrap();
    loop {
        let m = next_json(&mut ws).await;
        if m["type"] == "paused" {
            assert_eq!(m["paused"], true);
            break;
        }
    }
    let quiet = tokio::time::timeout(Duration::from_millis(500), ws.next()).await;
    assert!(
        quiet.is_err(),
        "no input may be sent while paused: {quiet:?}"
    );

    // A client connecting during the pause is told so in its hello.
    let (mut ws2, _) = tokio_tungstenite::connect_async(format!("ws://{}/ws", core.addr))
        .await
        .unwrap();
    assert_eq!(next_json(&mut ws2).await["paused"], true);

    core.shutdown();
}

#[tokio::test]
async fn websocket_from_another_website_is_refused() {
    let core = start(local_listener().await, InputSource::Simulated, false).unwrap();
    let mut req = format!("ws://{}/ws", core.addr)
        .into_client_request()
        .unwrap();
    req.headers_mut()
        .insert("Origin", "https://evil.example".parse().unwrap());
    let err = tokio_tungstenite::connect_async(req)
        .await
        .expect_err("foreign origin must be rejected");
    match err {
        tokio_tungstenite::tungstenite::Error::Http(resp) => {
            assert_eq!(resp.status(), 403);
        }
        other => panic!("expected HTTP 403, got {other:?}"),
    }
    core.shutdown();
}

async fn raw_get(addr: std::net::SocketAddr, path: &str, host: &str) -> String {
    let mut s = TcpStream::connect(addr).await.unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).await.unwrap();
    let mut buf = String::new();
    s.read_to_string(&mut buf).await.unwrap();
    buf
}

#[tokio::test]
async fn pages_and_health_are_served() {
    let core = start(local_listener().await, InputSource::None, false).unwrap();
    let host = format!("127.0.0.1:{}", core.addr.port());

    let health = raw_get(core.addr, "/api/health", &host).await;
    assert!(health.starts_with("HTTP/1.1 200"), "{health}");
    assert!(health.contains(r#""app":"inputviz""#));

    for page in ["/overlay", "/settings"] {
        let resp = raw_get(core.addr, page, &host).await;
        assert!(resp.starts_with("HTTP/1.1 200"), "{page}: {resp}");
        assert!(resp
            .to_ascii_lowercase()
            .contains("content-type: text/html"));
    }

    let missing = raw_get(core.addr, "/nope.js", &host).await;
    assert!(missing.starts_with("HTTP/1.1 404"));

    // DNS rebinding: right IP, wrong Host header.
    let rebound = raw_get(core.addr, "/overlay", "evil.example").await;
    assert!(rebound.starts_with("HTTP/1.1 403"), "{rebound}");

    core.shutdown();
}

#[tokio::test]
async fn second_instance_is_detected() {
    let core = start(local_listener().await, InputSource::None, false).unwrap();
    let outcome = inputviz_app::single_instance::bind_or_detect(core.addr)
        .await
        .unwrap();
    assert!(matches!(
        outcome,
        inputviz_app::single_instance::BindOutcome::AlreadyRunning
    ));
    core.shutdown();
}

#[tokio::test]
async fn devices_endpoint_reports_simulated_devices() {
    let core = start(local_listener().await, InputSource::Simulated, false).unwrap();
    let host = format!("127.0.0.1:{}", core.addr.port());
    let resp = raw_get(core.addr, "/api/devices", &host).await;
    assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
    let body = resp.split("\r\n\r\n").nth(1).unwrap();
    let json: Value = serde_json::from_str(body).unwrap();
    assert_eq!(json["source"], "simulated");
    assert_eq!(json["activeKeyboard"], "SIMULATED_KEYBOARD");
    let kb = &json["devices"][0];
    assert_eq!(kb["kind"], "keyboard");
    assert_eq!(kb["keyboard"]["totalKeys"], 104);
    assert_eq!(kb["suggestedLayout"]["layout"], "full-104-ansi");
    core.shutdown();
}
