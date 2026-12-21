//! herdr tab lifecycle adapter (gap G3 — real adapter; design L8): drives the
//! herdr CLI (`HERDR_BIN`, default `herdr`) behind the domain
//! [`Herdr`](crate::domain::herdr::Herdr) port — `tab create --label <name>
//! --no-focus` / `tab close <tab_id>`; `archive_session` closes every tab
//! whose label matches the session, STATELESSLY via `herdr tab list`.
//!
//! herdr tab ids are strings (`w7:t2`) while [`HerdrTabId`] is a `u64` — the
//! registry maps this instance's handles to ids for `close_tab`; it lives
//! here (stateful `&mut self`), never in the domain. Archival never trusts
//! it: an instance is built fresh per spawn, so the previous request's tabs
//! exist only in herdr — `archive_session` asks `tab list` and closes by
//! label (review finding round 2). Fail-soft throughout (the trait cannot
//! return errors): a missing binary, a down server, a non-zero exit, or an
//! unparseable reply warns and degrades to a synthetic handle / no-op — the
//! app stays runnable without herdr (design decision 7). The stub in
//! `tests/herdr_adapter_swap.rs` stays as the test double.

use std::collections::HashMap;
use std::process::Command;

use serde_json::Value;

use crate::config::services::Herdr as HerdrConfig;
use crate::domain::herdr::{Herdr, HerdrTabId};

/// The real [`Herdr`] adapter: herdr CLI calls + the `u64`↔tab-id registry.
pub struct RealHerdr {
    /// The herdr binary (`HERDR_BIN`, default `herdr` on PATH).
    bin: String,
    /// This instance's open tabs per handle (the herdr id) — `close_tab`'s
    /// lookup. Archival goes through `tab list`, not this registry: tabs
    /// from an earlier request are registered nowhere here yet still close.
    registry: HashMap<u64, String>,
    next_id: u64,
}

impl RealHerdr {
    /// Production construction: the binary from the `Herdr` config section.
    pub fn from_config() -> Self {
        Self::new(laravel::config().section::<HerdrConfig>().bin.clone())
    }

    /// Explicit construction (tests, custom wiring).
    pub fn new(bin: impl Into<String>) -> Self {
        Self {
            bin: bin.into(),
            registry: HashMap::new(),
            next_id: 1,
        }
    }

    /// Runs the herdr binary, returning its stdout on a successful exit. Any
    /// failure (missing binary, non-zero exit) warns and yields `None` — the
    /// port is infallible, so callers degrade instead of propagating (L8).
    fn run(&self, args: &[&str]) -> Option<String> {
        match Command::new(&self.bin).args(args).output() {
            Ok(output) if output.status.success() => Some(String::from_utf8_lossy(&output.stdout).into_owned()),
            Ok(output) => {
                tracing::warn!(
                    bin = %self.bin,
                    args = ?args,
                    status = %output.status,
                    stderr = %String::from_utf8_lossy(&output.stderr).trim(),
                    "herdr command failed"
                );
                None
            }
            Err(error) => {
                tracing::warn!(bin = %self.bin, args = ?args, "herdr command could not run: {error}");
                None
            }
        }
    }
}

impl Herdr for RealHerdr {
    /// `herdr tab create --label <session_name> --no-focus`; the reply's
    /// `result.tab.tab_id` registers under the next handle. A failed or
    /// unparseable create warns and returns a synthetic (unregistered)
    /// handle — a later close of it is the unknown-tab no-op below.
    fn open_tab(&mut self, session_name: &str) -> HerdrTabId {
        let handle = HerdrTabId::new(self.next_id);
        self.next_id += 1;

        let Some(stdout) = self.run(&["tab", "create", "--label", session_name, "--no-focus"]) else {
            return handle;
        };
        let tab_id = serde_json::from_str::<Value>(&stdout).ok().and_then(|reply| {
            reply
                .pointer("/result/tab/tab_id")
                .and_then(Value::as_str)
                .map(str::to_string)
        });
        match tab_id {
            Some(tab_id) => {
                self.registry.insert(handle.as_u64(), tab_id);
                handle
            }
            None => {
                tracing::warn!(
                    handle = handle.as_u64(),
                    "herdr tab create reply carried no result.tab.tab_id — synthetic handle"
                );
                handle
            }
        }
    }

    /// Registry lookup → `herdr tab close <tab_id>` → deregister. An unknown
    /// or already-closed handle (archive_previous_stage calls archive_session
    /// AND close_tab on the same tab) warns and no-ops (L8).
    fn close_tab(&mut self, tab: HerdrTabId) {
        let Some(tab_id) = self.registry.remove(&tab.as_u64()) else {
            tracing::warn!(
                tab = tab.as_u64(),
                "herdr tab close skipped — unknown or already closed tab"
            );
            return;
        };
        self.run(&["tab", "close", &tab_id]);
    }

    /// Close every tab whose label equals the session name (L8: archival is
    /// tab closure for the session's sub-agents) — STATELESSLY: `herdr tab
    /// list` is the source of truth, not this instance's registry, so tabs
    /// opened by an earlier request (a fresh instance per spawn knows
    /// nothing of them) still close. Fail-soft: a failed or unparseable
    /// list warns and no-ops.
    fn archive_session(&mut self, session_name: &str) {
        let Some(stdout) = self.run(&["tab", "list"]) else {
            return; // run() warned — the port is infallible.
        };
        let Some(tabs) = serde_json::from_str::<Value>(&stdout)
            .ok()
            .and_then(|reply| reply.pointer("/result/tabs").and_then(Value::as_array).cloned())
        else {
            tracing::warn!(
                session = session_name,
                "herdr tab list reply carried no result.tabs — archival skipped"
            );
            return;
        };
        for tab in tabs {
            if tab.get("label").and_then(Value::as_str) != Some(session_name) {
                continue;
            }
            match tab.get("tab_id").and_then(Value::as_str) {
                Some(tab_id) => {
                    self.run(&["tab", "close", tab_id]);
                }
                None => tracing::warn!(
                    session = session_name,
                    "herdr tab list entry carried no tab_id — tab skipped"
                ),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fake herdr CLI: logs its arguments (space-joined) next to itself
    /// and tracks open tabs in a `tabs` file — `tab create` mints an
    /// incrementing `w7:t<N>` id (recorded with its label), `tab list`
    /// answers the real CLI's `result.tabs` shape from the file, `tab close`
    /// drops the tab from it, anything else succeeds. `KANBYTE_SHIM_QUIET`
    /// exits immediately without logging or touching state — the exec
    /// warm-up in `shim_dir` runs quiet so it stays out of both.
    const SHIM: &str = r#"#!/bin/sh
if [ -n "$KANBYTE_SHIM_QUIET" ]; then
    exit 0
fi
DIR="$(dirname "$0")"
echo "$@" >> "$DIR/calls.log"
if [ "$1" = "tab" ] && [ "$2" = "create" ]; then
    N=$(cat "$DIR/count" 2>/dev/null || echo 0)
    N=$((N + 1))
    echo "$N" > "$DIR/count"
    echo "w7:t$N|$4" >> "$DIR/tabs"
    echo "{\"result\":{\"tab\":{\"tab_id\":\"w7:t$N\"}}}"
elif [ "$1" = "tab" ] && [ "$2" = "list" ]; then
    printf '{"result":{"tabs":['
    if [ -f "$DIR/tabs" ]; then
        FIRST=1
        while IFS='|' read -r TID LABEL; do
            [ -n "$TID" ] || continue
            if [ "$FIRST" = 1 ]; then FIRST=0; else printf ','; fi
            printf '{"tab_id":"%s","label":"%s"}' "$TID" "$LABEL"
        done < "$DIR/tabs"
    fi
    printf ']}}'
elif [ "$1" = "tab" ] && [ "$2" = "close" ]; then
    if [ -f "$DIR/tabs" ]; then
        grep -v "^$3|" "$DIR/tabs" > "$DIR/tabs.tmp" || true
        mv "$DIR/tabs.tmp" "$DIR/tabs"
    fi
    echo '{"result":{"closed":true}}'
fi
"#;

    /// A per-test temp dir holding the shim; its path doubles as `bin`.
    ///
    /// The warm-up exec matters: on this kernel, exec-ing a file moments
    /// after `fs::write` can transiently fail with `ETXTBSY` ("Text file
    /// busy") — retrying until the shim is provably exec-able keeps the
    /// test body's spawns deterministic (the real `herdr` binary, never
    /// freshly written, is unaffected).
    fn shim_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kanbyte-herdr-test-{}-{}", std::process::id(), name));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("herdr-shim");
        std::fs::write(&script, SHIM).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        let mut last_error = None;
        for _ in 0..200 {
            match std::process::Command::new(&script)
                .env("KANBYTE_SHIM_QUIET", "1")
                .output()
            {
                Ok(_) => return dir,
                Err(error) => {
                    last_error = Some(error);
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
            }
        }
        panic!("the herdr shim never became exec-able: {last_error:?}");
    }

    /// The herdr calls the shim recorded, in order.
    fn calls(dir: &std::path::Path) -> Vec<String> {
        std::fs::read_to_string(dir.join("calls.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn open_registers_the_created_tab_and_returns_a_handle() {
        let dir = shim_dir("open");
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());

        let first = herdr.open_tab("KB-1 KanByte agent");
        let second = herdr.open_tab("KB-1 TASK-BUILDER ada");

        assert_eq!(first.as_u64(), 1, "handles start at 1 and increment");
        assert_eq!(second.as_u64(), 2);
        assert_eq!(
            calls(&dir),
            [
                "tab create --label KB-1 KanByte agent --no-focus",
                "tab create --label KB-1 TASK-BUILDER ada --no-focus",
            ]
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn close_closes_the_tab_and_deregisters_it() {
        let dir = shim_dir("close");
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());
        let first = herdr.open_tab("KB-1 KanByte agent");
        let second = herdr.open_tab("KB-1 SPEC-WRITER ada");
        assert_eq!(second.as_u64(), 2);

        herdr.close_tab(first);

        let logged = calls(&dir);
        assert_eq!(
            logged.last().map(String::as_str),
            Some("tab close w7:t1"),
            "the registry's herdr id drives the close"
        );
        assert_eq!(logged.len(), 3);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn double_close_is_a_no_op() {
        let dir = shim_dir("double-close");
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());
        let tab = herdr.open_tab("KB-1 TASK-BUILDER ada");

        herdr.close_tab(tab);
        herdr.close_tab(tab); // archive_previous_stage closes the same tab twice

        let logged = calls(&dir);
        assert_eq!(
            logged.iter().filter(|call| call.starts_with("tab close")).count(),
            1,
            "the second close finds no registry entry — warn + no-op"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn archive_session_closes_matching_labels_only() {
        let dir = shim_dir("archive");
        let mut herdr = RealHerdr::new(dir.join("herdr-shim").to_string_lossy().into_owned());
        herdr.open_tab("KB-1 TASK-BUILDER ada");
        herdr.open_tab("KB-1 TASK-REVIEWER bo");

        herdr.archive_session("KB-1 TASK-REVIEWER bo");

        let logged = calls(&dir);
        assert_eq!(
            logged.last().map(String::as_str),
            Some("tab close w7:t2"),
            "only the session's tab closes"
        );
        assert_eq!(
            logged,
            [
                "tab create --label KB-1 TASK-BUILDER ada --no-focus",
                "tab create --label KB-1 TASK-REVIEWER bo --no-focus",
                "tab list",
                "tab close w7:t2",
            ],
            "archival asks the tab list, then closes by id"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn archive_session_closes_tabs_a_previous_instance_opened() {
        // The cross-request case (review finding round 2): each spawn builds
        // a FRESH RealHerdr, so the next stage's archival knows nothing of
        // the previous instance's registry — `tab list` is the source of
        // truth and must still close the predecessor's tabs (R4).
        let dir = shim_dir("cross-instance");
        let shim = dir.join("herdr-shim").to_string_lossy().into_owned();

        let mut instance_a = RealHerdr::new(shim.clone());
        instance_a.open_tab("KB-1 KanByte agent");
        instance_a.open_tab("KB-1 TASK-BUILDER ada");

        // A fresh instance (instance B's registry is empty) archives one of
        // the sessions A opened.
        let mut instance_b = RealHerdr::new(shim);
        instance_b.archive_session("KB-1 TASK-BUILDER ada");

        let logged = calls(&dir);
        assert_eq!(
            logged.iter().filter(|call| call.starts_with("tab close")).count(),
            1,
            "exactly one tab closes"
        );
        assert_eq!(
            logged.last().map(String::as_str),
            Some("tab close w7:t2"),
            "the label match closes, not the owner's tab"
        );
        let remaining = std::fs::read_to_string(dir.join("tabs")).unwrap();
        assert!(remaining.contains("KB-1 KanByte agent"), "the owner's tab survives");
        assert!(!remaining.contains("TASK-BUILDER"), "the archived tab is gone");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn herdr_down_warns_and_no_ops() {
        // A missing binary: every call degrades — no panic, no error path.
        let mut herdr = RealHerdr::new("/nonexistent/herdr-shim-kanbyte-test");

        let tab = herdr.open_tab("KB-1 KanByte agent");
        assert_eq!(tab.as_u64(), 1, "a synthetic handle keeps the contract");
        herdr.close_tab(tab);
        herdr.archive_session("KB-1 KanByte agent");
    }
}
