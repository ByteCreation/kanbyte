//! Model discovery parity tests (add-file-driven-config D8): the `GET
//! /api/models` proxy — the pinned envelope read, the graceful ladder (the
//! unreachable endpoint → empty list + a warning, never an error), and the
//! empty-for-entered-dir warning. The fake OpenCode endpoint is an ephemeral-
//! port shim (the same hermetic pattern as the session-recovery tests): the
//! wizard passes the endpoint as a query param, so the test never touches the
//! resolved settings.

use std::io::{Read, Write};
use std::net::TcpListener;

use laravel::Application;
use laravel::testing::prelude::*;

/// Boots a routing shim: answers `/api/model/default` with `default_body` and
/// everything else with `model_body` (the pinned `{location, data}` envelope).
/// Serves connections until the test process exits (orphan threads never block
/// it).
fn model_shim(model_body: &str, default_body: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("the shim binds an ephemeral port");
    let addr = listener.local_addr().expect("the shim's local address");
    let model_body = model_body.to_string();
    let default_body = default_body.to_string();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut head = Vec::new();
            let mut chunk = [0u8; 512];
            loop {
                match stream.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(read) => {
                        head.extend_from_slice(&chunk[..read]);
                        if head.windows(4).any(|window| window == b"\r\n\r\n") || head.len() > 65_536 {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            let head = String::from_utf8_lossy(&head).into_owned();
            let path = head
                .lines()
                .next()
                .and_then(|line| line.split(' ').nth(1))
                .unwrap_or_default()
                .to_string();
            let body = if path.starts_with("/api/model/default") {
                default_body.clone()
            } else {
                model_body.clone()
            };
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        }
    });
    format!("http://{addr}")
}

#[laravel::test]
async fn the_models_endpoint_reads_the_pinned_envelope(app: Application) {
    let api_url = model_shim(
        r#"{"location":{"directory":"/srv"},"data":[{"providerID":"llama-local","modelID":"qwen4","name":"Qwen4"}]}"#,
        r#"{"location":{},"data":{"providerID":"llama-local","modelID":"default"}}"#,
    );
    let body = app
        .get(format!("/api/models?api_url={api_url}"))
        .await
        .assert_ok()
        .json();

    let models = body["models"].as_array().expect("the models array");
    assert_eq!(models.len(), 1);
    assert_eq!(models[0]["providerID"], "llama-local");
    assert_eq!(models[0]["modelID"], "qwen4");
    assert_eq!(models[0]["name"], "Qwen4");
    assert_eq!(body["default"]["modelID"], "default", "the default is read from `data`");
    assert_eq!(body["location"]["directory"], "/srv");
    assert!(body["warning"].is_null(), "a healthy listing carries no warning");
}

#[laravel::test]
async fn the_models_endpoint_degrades_gracefully_when_unreachable(app: Application) {
    // Port 1: nothing listens — the proxy must NOT error (the graceful ladder).
    let body = app
        .get("/api/models?api_url=http://127.0.0.1:1")
        .await
        .assert_ok()
        .json();

    assert_eq!(body["models"].as_array().expect("the models array").len(), 0);
    assert!(body["default"].is_null(), "the default is readable-only");
    assert!(
        body["warning"].as_str().is_some(),
        "the unreachable endpoint is reported"
    );
}

#[laravel::test]
async fn the_models_endpoint_warns_on_an_empty_listing_for_the_entered_dir(app: Application) {
    let api_url = model_shim(r#"{"location":{},"data":[]}"#, r#"{"location":{},"data":null}"#);
    let body = app
        .get(format!("/api/models?api_url={api_url}&directory=/no/such/dir"))
        .await
        .assert_ok()
        .json();

    assert_eq!(body["models"].as_array().expect("the models array").len(), 0);
    let warning = body["warning"].as_str().expect("the empty-for-entered-dir warning");
    assert!(
        warning.contains("The model list cannot be retrieved"),
        "the warning is the GENERAL copy (Batch 2 decision 10 — every degradation mode carries the one string; the full-copy pin rides the e2e general-copy leg): {warning}"
    );
}
