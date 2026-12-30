//! The directory-picker adapter (enforce-config-dependencies Batch F): the
//! server-side NATIVE OS directory dialog behind the folder-icon button beside
//! the project_dir inputs. Browser-first is NOT POSSIBLE (a universal security
//! limitation — design.md §Batch F records the tried-then-rejected verdict):
//! `<input type="file" webkitdirectory>`, `showDirectoryPicker()`, and
//! drag-and-drop never expose the ABSOLUTE path `project_dir` needs — so the
//! picker spawns the platform's own dialog utility and returns the chosen
//! path (the owner still presses Save — populate, NOT auto-save).
//!
//! CROSS-PLATFORM ladder (decision 18 — dispatch via `std::env::consts::OS`):
//! - LINUX: `zenity --file-selection --directory` (GTK — works across window
//!   managers given a display) → `kdialog --getexistingdirectory` (KDE) →
//!   `yad --file-selection --directory` (lightweight, any WM) — a missing-tool
//!   ladder ending in graceful degradation;
//! - MACOS: `osascript 'choose folder'` (built into every macOS — native
//!   dialog, no dependencies);
//! - WINDOWS: PowerShell `System.Windows.Forms.FolderBrowserDialog` (built
//!   into Windows 10/11 via PowerShell 5.1; `SelectedPath` is the ABSOLUTE
//!   path — drive letters/backslashes populate the input AS-IS).
//!
//! SECURITY FRAMING (decision 22): kanbyte is localhost-only and ALREADY
//! spawns real processes (herdr's `Command::new`); the picker spawns a FIXED
//! dialog utility with FIXED flags — NO arbitrary-command surface (only the
//! owner's selection varies); the result is a STRING that rides
//! `PUT /api/settings/project_dir` + the existing validation — an input
//! convenience, never a security gate. LOCAL-BROWSING PREMISE (decision 22):
//! the dialog appears on the SERVER HOST's display — faithful when browser +
//! server share a host (the dev/local deployment); a remote browser gets
//! nothing useful (the manual input remains the universal fallback).
//!
//! UX (decision 19): BLOCKING request + the frontend's pending state + a
//! SERVER-SIDE timeout (the platform-agnostic bound — `zenity --timeout` is a
//! Linux convenience; the mac/win tools have NO built-in timeout) + graceful
//! cancellation. The orphan wrinkle (the tab closed mid-pick → the OS dialog
//! orphaned, bounded by the server-side bound) is recorded + accepted for a
//! localhost dev tool.
//!
//! TESTABILITY (decision 23 + the reviewer's NOTE 2): a real dialog can't
//! complete in a runner — [`pick_directory_with`] takes the ladder + the bound
//! as parameters, so the unit tests drive a FAKE picker binary (the herdr
//! shim's hermetic doctrine) through every observable (success / cancel /
//! missing tool / dialog failure / timeout). The e2e suite runs its server
//! with a sanitized PATH (every rung missing → the graceful ladder) and never
//! drives a real dialog.

use std::io::Read;
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// The server-side bound (decision 19 — the platform-agnostic timeout): the
/// generous end for a human picking a folder; the orphaned-dialog wrinkle ends
/// here (the child is killed when the bound expires).
pub const PICKER_TIMEOUT: Duration = Duration::from_secs(120);

/// What the picker resolved to — the four graceful outcomes (the wire rides
/// [`outcome_json`]; NONE is an error status: cancel/unavailable/timed-out are
/// outcomes, not failures — decision 23's graceful doctrine).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerOutcome {
    /// The owner selected a directory — the ABSOLUTE path (trimmed; Windows
    /// drive letters/backslashes ride AS-IS; the existing input validation
    /// applies to the populated value).
    Selected(String),
    /// The owner dismissed the dialog (cancel/close/escape) — deliberate: no
    /// error, the input unchanged.
    Cancelled,
    /// The picker is unavailable (every ladder rung's tool missing/unreachable
    /// or its dialog failed) — the graceful degradation the manual input
    /// covers ("the picker is a convenience, never the only door").
    Unavailable(String),
    /// The server-side bound expired — the gentle timeout (decision 23's
    /// builder's call: its own outcome, not folded into cancel).
    TimedOut,
}

/// One dialog rung: a fixed program + fixed args (the NO-arbitrary-command
/// surface — decision 22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogTool {
    pub program: String,
    pub args: Vec<String>,
}

/// The platform's ladder (decision 18 — `std::env::consts::OS` dispatch).
/// Non-Linux/macOS/Windows unixes fall through to the Linux rung set (the
/// same GTK/KDE/lightweight utilities — graceful where they're missing).
pub fn platform_ladder() -> Vec<DialogTool> {
    match std::env::consts::OS {
        "macos" => macos_ladder(),
        "windows" => windows_ladder(),
        _ => linux_ladder(),
    }
}

/// LINUX (GTK/KDE/lightweight — the missing-tool ladder, decision 18):
/// zenity → kdialog → yad.
pub fn linux_ladder() -> Vec<DialogTool> {
    vec![
        DialogTool {
            program: "zenity".to_string(),
            args: vec![
                "--file-selection".to_string(),
                "--directory".to_string(),
                "--title".to_string(),
                "Select project directory".to_string(),
            ],
        },
        DialogTool {
            program: "kdialog".to_string(),
            args: vec!["--getexistingdirectory".to_string()],
        },
        DialogTool {
            program: "yad".to_string(),
            args: vec![
                "--file-selection".to_string(),
                "--directory".to_string(),
                "--title".to_string(),
                "Select project directory".to_string(),
            ],
        },
    ]
}

/// MACOS: `choose folder` (built into every macOS — the native AppleScript
/// dialog prints the POSIX path on success; cancel is error -128).
pub fn macos_ladder() -> Vec<DialogTool> {
    vec![DialogTool {
        program: "osascript".to_string(),
        args: vec![
            "-e".to_string(),
            "choose folder with prompt \"Select the project directory\"".to_string(),
        ],
    }]
}

/// WINDOWS: PowerShell `FolderBrowserDialog` (built into Win 10/11 PS 5.1);
/// the script prints `SelectedPath` (the ABSOLUTE path) on OK and exits 2 on
/// cancel (the distinguishable cancel rung — decision 23).
pub fn windows_ladder() -> Vec<DialogTool> {
    vec![DialogTool {
        program: "powershell".to_string(),
        args: vec![
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-Command".to_string(),
            "Add-Type -AssemblyName System.Windows.Forms; $dialog = New-Object System.Windows.Forms.FolderBrowserDialog; $dialog.Description = 'Select the project directory'; if ($dialog.ShowDialog() -eq 'OK') { Write-Output $dialog.SelectedPath; exit 0 } else { exit 2 }".to_string(),
        ],
    }]
}

/// The production door: the platform's ladder + the server-side bound.
pub fn pick_directory() -> PickerOutcome {
    pick_directory_with(&platform_ladder(), PICKER_TIMEOUT)
}

/// The testable core (the hermetic seam): walk the ladder — a rung the USER
/// responded to (selected / cancelled) or the bound ending (timed out) is
/// FINAL (falling through after a dialog opened would nag with a second); a
/// rung whose tool is missing/unreachable or whose dialog failed falls through
/// to the next; the ladder exhausted ends in the graceful degradation the
/// manual input covers.
pub fn pick_directory_with(ladder: &[DialogTool], timeout: Duration) -> PickerOutcome {
    let mut failures: Vec<String> = Vec::new();
    for tool in ladder {
        match run_dialog(tool, timeout) {
            PickerOutcome::Unavailable(message) => {
                tracing::debug!(program = %tool.program, reason = %message, "a picker rung is unavailable");
                failures.push(message);
            }
            outcome => return outcome,
        }
    }
    let detail = failures
        .last()
        .map(String::as_str)
        .unwrap_or("no picker rung was configured");
    tracing::warn!(detail = %detail, "the directory-picker ladder degraded — every rung unavailable");
    PickerOutcome::Unavailable(
        "The directory picker is unavailable on this host — type the path manually (the picker is a convenience, never the only door)".to_string(),
    )
}

/// Spawn one rung + bound it with the server-side timeout (decision 19). The
/// dialog tools print ONE line (the path / nothing) — the pipes are read AFTER
/// the child exits (a one-line writer can never fill the pipe buffer; the
/// bound kills any pathological case).
fn run_dialog(tool: &DialogTool, timeout: Duration) -> PickerOutcome {
    let mut child = match Command::new(&tool.program)
        .args(&tool.args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        // The missing-tool rung (the ladder's fall-through — decision 23).
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return PickerOutcome::Unavailable(format!("{} is not available", tool.program));
        }
        Err(error) => {
            return PickerOutcome::Unavailable(format!("{} could not be launched: {error}", tool.program));
        }
    };
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let mut stderr = child.stderr.take().expect("stderr is piped");

    // The server-side bound: poll until the child exits; on expiry, KILL it
    // (the mac/win tools have no built-in timeout — this is the universal
    // mechanism; the orphaned dialog ends here).
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if started.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return PickerOutcome::TimedOut;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => return PickerOutcome::Unavailable(format!("the dialog could not be watched: {error}")),
        }
    };

    // The child exited — the pipes are closed; read what it printed.
    let mut out = String::new();
    let mut err = String::new();
    let _ = stdout.read_to_string(&mut out);
    let _ = stderr.read_to_string(&mut err);
    parse_outcome(&tool.program, status, &out, &err)
}

/// The outcome parsing (decision 23's observables, per platform):
/// - exit 0 + a path → Selected (trimmed — spaces/newlines ride, the interior
///   is the owner's path);
/// - exit 0 + nothing → Cancelled (cancel-shaped — our scripts print the path
///   on success, so an empty success is graceful-silent);
/// - exit 1 + EMPTY stdout/stderr → Cancelled (the zenity/kdialog/yad cancel
///   convention); exit 1 + stderr → the dialog failed (Unavailable — e.g.
///   zenity's "cannot open display");
/// - exit 2 → Cancelled (the PowerShell rung's cancel);
/// - osascript's cancel (error -128 "User canceled") → Cancelled;
/// - anything else → Unavailable (the first stderr line — the honest reason).
fn parse_outcome(program: &str, status: ExitStatus, stdout: &str, stderr: &str) -> PickerOutcome {
    let out = stdout.trim();
    let err = stderr.trim();
    if status.success() {
        return if out.is_empty() {
            PickerOutcome::Cancelled
        } else {
            PickerOutcome::Selected(out.to_string())
        };
    }
    let code = status.code();
    if code == Some(1) && out.is_empty() && err.is_empty() {
        return PickerOutcome::Cancelled;
    }
    if code == Some(2) {
        return PickerOutcome::Cancelled;
    }
    if err.contains("User canceled") || err.contains("-128") {
        return PickerOutcome::Cancelled;
    }
    let reason = err.lines().next().unwrap_or(err);
    if reason.is_empty() {
        PickerOutcome::Unavailable(format!("the {program} directory dialog could not be opened"))
    } else {
        PickerOutcome::Unavailable(format!("{program}: {reason}"))
    }
}

/// The wire shape (the handler maps it verbatim — all 200; the graceful
/// doctrine): `{outcome: "selected", path}` / `{outcome: "cancelled"}` /
/// `{outcome: "unavailable", message}` / `{outcome: "timed_out", message}`.
pub fn outcome_json(outcome: &PickerOutcome) -> Value {
    match outcome {
        PickerOutcome::Selected(path) => json!({ "outcome": "selected", "path": path }),
        PickerOutcome::Cancelled => json!({ "outcome": "cancelled" }),
        PickerOutcome::Unavailable(message) => json!({ "outcome": "unavailable", "message": message }),
        PickerOutcome::TimedOut => json!({
            "outcome": "timed_out",
            "message": "The picker timed out — no directory was selected.",
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake picker binary (the herdr shim's hermetic doctrine): a shell
    /// script with the given body, executable — the unit tests drive every
    /// observable through it (a real dialog can't complete in a runner).
    #[cfg(unix)]
    fn fake_tool(dir: &std::path::Path, name: &str, body: &str) -> DialogTool {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("the fake tool is written");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("the fake tool is executable");
        DialogTool {
            program: path.to_string_lossy().into_owned(),
            args: vec![],
        }
    }

    #[test]
    fn a_selected_directory_populates_from_a_successful_dialog() {
        let dir = std::env::temp_dir().join(format!("kanbyte-picker-ok-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("the temp dir is created");
        // The path carries a SPACE — the trim keeps the interior (the owner's
        // path rides AS-IS; the existing validation applies downstream).
        let tool = fake_tool(&dir, "picker-ok.sh", "echo '/tmp/my project dir'");
        assert_eq!(
            pick_directory_with(&[tool], Duration::from_secs(5)),
            PickerOutcome::Selected("/tmp/my project dir".to_string())
        );
    }

    #[test]
    fn cancelling_is_graceful_on_every_platform_convention() {
        let dir = std::env::temp_dir().join(format!("kanbyte-picker-cancel-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("the temp dir is created");
        // zenity/kdialog/yad: exit 1, nothing printed.
        let zenity_cancel = fake_tool(&dir, "picker-zenity-cancel.sh", "exit 1");
        // The PowerShell rung: exit 2.
        let ps_cancel = fake_tool(&dir, "picker-ps-cancel.sh", "exit 2");
        // osascript: error -128 ("User canceled").
        let osascript_cancel = fake_tool(
            &dir,
            "picker-osascript-cancel.sh",
            "echo 'User canceled. (-128)' >&2; exit 1",
        );
        for tool in [zenity_cancel, ps_cancel, osascript_cancel] {
            let program = tool.program.clone();
            assert_eq!(
                pick_directory_with(&[tool], Duration::from_secs(5)),
                PickerOutcome::Cancelled,
                "{program} cancels gracefully (no error)"
            );
        }
    }

    #[test]
    fn a_missing_tool_falls_through_the_ladder_to_the_next_rung() {
        let dir = std::env::temp_dir().join(format!("kanbyte-picker-ladder-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("the temp dir is created");
        let missing = DialogTool {
            program: format!("{}/definitely-not-a-picker-{}", dir.display(), std::process::id()),
            args: vec![],
        };
        let ok = fake_tool(&dir, "picker-ok.sh", "echo /tmp/picked");
        // The missing rung falls through; the second rung's selection wins.
        assert_eq!(
            pick_directory_with(&[missing, ok], Duration::from_secs(5)),
            PickerOutcome::Selected("/tmp/picked".to_string())
        );
    }

    #[test]
    fn a_dialog_that_fails_degrades_gracefully_after_the_ladder_exhausts() {
        let dir = std::env::temp_dir().join(format!("kanbyte-picker-fail-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("the temp dir is created");
        // zenity exists but fails (the no-display shape) — the ladder tries the
        // remaining rungs (also missing) and ends in the graceful degradation
        // (a manual-input sign-post, never a crash / 5xx).
        let broken = fake_tool(&dir, "picker-broken.sh", "echo 'Cannot open display.' >&2; exit 1");
        let missing = DialogTool {
            program: format!("{}/also-missing-{}", dir.display(), std::process::id()),
            args: vec![],
        };
        let outcome = pick_directory_with(&[broken, missing], Duration::from_secs(5));
        match outcome {
            PickerOutcome::Unavailable(message) => {
                assert!(
                    message.to_lowercase().contains("manually"),
                    "the degraded outcome sign-posts the manual input: {message}"
                );
            }
            other => panic!("the ladder degrades gracefully, got {other:?}"),
        }
    }

    #[test]
    fn the_server_side_bound_kills_a_dialog_that_runs_past_it() {
        let dir = std::env::temp_dir().join(format!("kanbyte-picker-timeout-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("the temp dir is created");
        // The orphaned-dialog wrinkle ends here: the bound expires → the child
        // is KILLED → TimedOut (the platform-agnostic mechanism).
        let slow = fake_tool(&dir, "picker-slow.sh", "sleep 30");
        let started = Instant::now();
        let outcome = pick_directory_with(&[slow], Duration::from_millis(300));
        assert_eq!(outcome, PickerOutcome::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(5), "the bound kills promptly");
    }

    #[test]
    fn the_ladders_pin_the_cross_platform_matrix() {
        // LINUX: zenity → kdialog → yad (the missing-tool ladder, decision 18).
        let linux = linux_ladder();
        assert_eq!(linux.len(), 3);
        assert_eq!(linux[0].program, "zenity");
        assert!(
            linux[0].args.iter().any(|arg| arg == "--file-selection")
                && linux[0].args.iter().any(|arg| arg == "--directory")
        );
        assert_eq!(linux[1].program, "kdialog");
        assert!(linux[1].args.iter().any(|arg| arg == "--getexistingdirectory"));
        assert_eq!(linux[2].program, "yad");
        // MACOS: the built-in AppleScript choose-folder.
        let macos = macos_ladder();
        assert_eq!(macos.len(), 1);
        assert_eq!(macos[0].program, "osascript");
        assert!(macos[0].args.iter().any(|arg| arg.contains("choose folder")));
        // WINDOWS: the built-in PowerShell folder dialog (SelectedPath = the
        // ABSOLUTE path; exit 2 = the cancel rung).
        let windows = windows_ladder();
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].program, "powershell");
        assert!(windows[0].args.iter().any(|arg| arg.contains("FolderBrowserDialog")));
        assert!(windows[0].args.iter().any(|arg| arg.contains("SelectedPath")));
    }

    #[test]
    fn the_platform_dispatch_follows_the_host_os() {
        // The dispatch is the host's ladder (the cross-platform pin — mac/win
        // legs are unit-level dispatch tests, NOT e2e, per task 7.7).
        let ladder = platform_ladder();
        match std::env::consts::OS {
            "macos" => assert_eq!(ladder[0].program, "osascript"),
            "windows" => assert_eq!(ladder[0].program, "powershell"),
            _ => assert_eq!(ladder[0].program, "zenity"),
        }
    }

    #[test]
    fn the_outcome_json_pins_the_wire_shape() {
        assert_eq!(
            outcome_json(&PickerOutcome::Selected("/tmp/p".to_string())),
            json!({ "outcome": "selected", "path": "/tmp/p" })
        );
        assert_eq!(
            outcome_json(&PickerOutcome::Cancelled),
            json!({ "outcome": "cancelled" })
        );
        assert_eq!(
            outcome_json(&PickerOutcome::Unavailable("no tools".to_string())),
            json!({ "outcome": "unavailable", "message": "no tools" })
        );
        assert_eq!(outcome_json(&PickerOutcome::TimedOut)["outcome"], json!("timed_out"));
        assert!(outcome_json(&PickerOutcome::TimedOut)["message"].is_string());
    }
}
