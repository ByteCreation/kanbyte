//! E-gate coverage check (Phase E-2; task 5.2; api-parity R1): the parity
//! matrix stays TRUTHFUL against the real route surface.
//!
//! - every route in `src/routes/api.rs` appears in `docs/parity-matrix.md`
//!   (forward matrix AND the reverse-coverage section),
//! - the matrix carries no phantom endpoints (every backtick-quoted
//!   `METHOD /api/...` token is a real route),
//! - every board-ui control family (R1–R7 + the F9 stall badge) is mapped,
//!   and the one control without a parity endpoint yet is FLAGGED, not
//!   hidden (E2-FLAG-1: the board-ui R3 Update control),
//! - the documented route tally matches the parsed routes.
//!
//! No regex dependency: the route file is parsed line-wise (its routes are
//! written one call per line; comment lines are skipped) and the matrix
//! tokens are backtick-quoted `METHOD /api/path` strings — the same tokens
//! the matrix pins.

use std::fs;

const ROUTE_METHOD_NEEDLES: [(&str, &str); 4] = [
    ("GET", ".get(\""),
    ("POST", ".post(\""),
    ("PATCH", ".patch(\""),
    ("DELETE", ".delete(\""),
];

fn manifest_path(relative: &str) -> String {
    format!("{}/{}", env!("CARGO_MANIFEST_DIR"), relative)
}

fn matrix_doc() -> String {
    fs::read_to_string(manifest_path("docs/parity-matrix.md")).expect("docs/parity-matrix.md is readable")
}

/// The route surface: `(METHOD, /api/path)` for every route registered in
/// `src/routes/api.rs`. The API group is mounted under `/api`
/// (`src/app.rs` — `.api(routes::api::routes)`), including the auth-group-
/// exempt `/version`.
fn route_surface() -> Vec<(String, String)> {
    let source = fs::read_to_string(manifest_path("src/routes/api.rs")).expect("src/routes/api.rs is readable");
    let mut routes = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") {
            continue;
        }
        for (method, needle) in ROUTE_METHOD_NEEDLES {
            if let Some(start) = line.find(needle) {
                let path = &line[start + needle.len()..];
                if let Some(end) = path.find('"') {
                    routes.push((method.to_string(), format!("/api{}", &path[..end])));
                }
            }
        }
    }
    routes
}

/// Every backtick-quoted `METHOD /api/...` token in a document.
fn endpoint_tokens(document: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    for method in ["GET", "POST", "PATCH", "DELETE"] {
        let needle = format!("`{method} /api");
        let mut rest = document;
        while let Some(start) = rest.find(&needle) {
            let after = &rest[start + 1..];
            if let Some(end) = after.find('`') {
                tokens.push(after[..end].to_string());
                rest = &after[end..];
            } else {
                break;
            }
        }
    }
    tokens
}

#[test]
fn every_route_in_api_rs_appears_in_the_parity_matrix() {
    let matrix = matrix_doc();
    let routes = route_surface();
    assert!(
        !routes.is_empty(),
        "the route surface parsed empty — the parser drifted"
    );
    for (method, path) in &routes {
        assert!(
            matrix.contains(&format!("{method} {path}")),
            "the parity matrix is missing the route {method} {path} ({} routes parsed)",
            routes.len()
        );
    }
}

#[test]
fn the_parity_matrix_documents_no_phantom_endpoints() {
    let matrix = matrix_doc();
    let routes = route_surface();
    let tokens = endpoint_tokens(&matrix);
    assert!(
        !tokens.is_empty(),
        "the matrix carries no endpoint tokens — the format drifted"
    );
    for token in &tokens {
        let (method, path) = token
            .split_once(' ')
            .unwrap_or_else(|| panic!("the matrix token {token} is not `METHOD /api/...`"));
        assert!(
            routes
                .iter()
                .any(|(route_method, route_path)| route_method == method && route_path == path),
            "the parity matrix documents the phantom endpoint `{token}` (not in src/routes/api.rs)"
        );
    }
}

#[test]
fn every_board_ui_control_is_mapped() {
    let matrix = matrix_doc();
    const CONTROL_MARKERS: [&str; 8] = [
        "board-ui R1",
        "board-ui R2",
        "board-ui R3",
        "board-ui R4",
        "board-ui R5",
        "board-ui R6",
        "board-ui R7",
        "F9",
    ];
    for control in CONTROL_MARKERS {
        assert!(
            matrix.contains(control),
            "the parity matrix does not map the {control} control"
        );
    }
    // The one control without a parity endpoint yet is FLAGGED, not hidden
    // (E2-FLAG-1: the board-ui R3 Update control — see the matrix's flagged
    // row and the Phase E-2 report).
    assert!(
        matrix.contains("E2-FLAG-1"),
        "the parity matrix does not flag the unmapped Update control (E2-FLAG-1)"
    );
}

#[test]
fn every_endpoint_maps_to_its_trigger_in_the_reverse_coverage_section() {
    let matrix = matrix_doc();
    let routes = route_surface();
    let section = matrix
        .split("## Reverse coverage")
        .nth(1)
        .expect("the matrix carries a `## Reverse coverage` section");
    for (method, path) in &routes {
        assert!(
            section.contains(&format!("{method} {path}")),
            "the reverse-coverage section is missing the trigger for {method} {path}"
        );
    }
}

#[test]
fn the_documented_route_tally_matches_the_route_surface() {
    let matrix = matrix_doc();
    let marker = "Verified route count:";
    let documented: usize = matrix
        .lines()
        .find(|line| line.contains(marker))
        .and_then(|line| line.split_once(marker).map(|(_, value)| value.trim()))
        .and_then(|value| value.parse().ok())
        .expect("the matrix documents its route tally (`Verified route count: N`)");
    assert_eq!(
        documented,
        route_surface().len(),
        "the documented route tally drifted from the parsed route surface"
    );
}
