//! The kanbyte.env file tier (add-file-driven-config D1–D3): the flat
//! `key = value` settings file — parser, discovery, the process-wide cache,
//! and the atomic write-through writer.
//!
//! kanbyte.env IS the settings storage (D4): the Settings UI, the parity API,
//! the wizard, and the CLI all read and write it through this module. The
//! format is deliberately flat (D1): `#` comment lines and blanks skipped, the
//! FIRST `=` splits key/value, the value is the raw remainder TRIMMED (no
//! quote stripping, no escapes — NOT shell-sourced, so the `.env` quoting
//! hazards do not apply; the loader is kanbyte's own). Unknown keys are
//! preserved on write and ignored on read (forward-compat).
//!
//! Discovery (D2): the CWD-relative `kanbyte.env` — active-dev runs from
//! `kanbyte/` (app root), the in-project wrapper cds to `.kanbyte/`, so one
//! rule serves both layouts with no mode flag. The `KANBYTE_CONF` env override
//! wins (the hermetic-test escape hatch + exotic launches); a missing file =
//! first start (D6), never an error.
//!
//! The cache (D3): parsed ONCE per path into a process-wide cache (read-once),
//! every save writes atomically (tmp file in the same dir + `rename`, 0644 —
//! the file carries NO secrets, so it is not tighter than `.env`) and refreshes
//! the cache (write-through), and the flush (`POST /api/settings/flush-cache`)
//! is the ONLY manual re-read path — no file watcher. Missing/corrupt handling
//! is lenient everywhere: unparseable lines warn + skip, a missing file reads
//! empty, nothing here panics or bricks the app.
//!
//! The cache is keyed by RESOLVED PATH (not a single global slot): parallel
//! test apps each carry their own `KANBYTE_CONF` scratch file and never share
//! entries; the single-process serve (+ in-process sweep) assumption means one
//! cache serves all consumers (D3).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

/// The CWD-relative default file (D2).
pub const DEFAULT_FILE: &str = "kanbyte.env";

/// The discovery override env var (D2).
pub const OVERRIDE_ENV: &str = "KANBYTE_CONF";

/// The header a brand-new kanbyte.env carries (the migration/wizard creation
/// path — an existing file is never re-headered).
const HEADER: &str = "# kanbyte.env — kanbyte's settings file (flat `key = value`; \
# comments survive saves). The single source of truth for every setting.\n";

/// One loaded view of the file: the resolved path, whether the file was
/// present, every parsed key/value (unknown keys included), and the corrupt
/// lines skipped at load (warned, never fatal — D3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Conf {
    pub path: PathBuf,
    /// The file was present when this view loaded. A missing file reads as
    /// empty — first start, never an error (D2/D6).
    pub present: bool,
    pub values: BTreeMap<String, String>,
    /// Corrupt lines skipped at load (D3 leniency), one human-readable note
    /// each — the flush endpoint reports them.
    pub warnings: Vec<String>,
}

/// The flush report (D3/D8): `{reloaded, warnings}` — flush NEVER hard-fails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlushReport {
    /// Whether the file was present and re-read into the cache.
    pub reloaded: bool,
    pub warnings: Vec<String>,
}

// --- The pure layer (D1): no filesystem, unit-testable anywhere ----------

/// Parses the flat format (D1): `#` comment lines and blanks skipped, the
/// FIRST `=` splits, the value is the raw remainder trimmed (no quote
/// stripping). A line without a usable `key =` shape is corrupt: warned +
/// skipped (D3 leniency). Duplicate keys: the last line wins. Unknown keys are
/// kept (forward-compat — the reader ignores what it does not know).
pub fn parse(text: &str) -> (BTreeMap<String, String>, Vec<String>) {
    let mut values = BTreeMap::new();
    let mut warnings = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        match trimmed.split_once('=') {
            Some((key, value)) if !key.trim().is_empty() => {
                values.insert(key.trim().to_string(), value.trim().to_string());
            }
            _ => warnings.push(format!("line {}: unparseable `key = value` — skipped", number + 1)),
        }
    }
    (values, warnings)
}

/// Discovery (D2): the `KANBYTE_CONF` override wins (trimmed, empty counts as
/// unset), else the CWD-relative `kanbyte.env`. Pure — the live override is
/// read by [`override_from_env`].
pub fn discover(override_path: Option<&str>) -> PathBuf {
    override_path
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_FILE))
}

/// The line-oriented write-back (D1): ONLY the key's line changes — comments,
/// unknown keys, and ordering survive every save (a UI save rewrites one line,
/// so hand-edited documentation survives). The key's first line is rewritten in
/// place (later duplicates dropped); a missing key appends.
pub fn render_set(text: &str, key: &str, value: &str) -> String {
    let mut out = String::with_capacity(text.len() + key.len() + value.len() + 4);
    let mut written = false;
    for line in text.lines() {
        let matches = trimmed_key(line).is_some_and(|line_key| line_key == key);
        if matches {
            if !written {
                out.push_str(&format!("{key} = {value}\n"));
                written = true;
            }
            // Later duplicates of the key are dropped (the rewrite covers them).
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !written {
        out.push_str(&format!("{key} = {value}\n"));
    }
    out
}

/// The delete path (D4): the key's lines are removed, everything else
/// survives. A missing key is a no-op.
pub fn render_remove(text: &str, key: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let matches = trimmed_key(line).is_some_and(|line_key| line_key == key);
        if !matches {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The line's key when it carries a usable `key =` shape (the same shape the
/// parser accepts), else `None` (comments, blanks, corrupt lines).
fn trimmed_key(line: &str) -> Option<&str> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    trimmed
        .split_once('=')
        .map(|(key, _)| key.trim())
        .filter(|key| !key.is_empty())
}

// --- The file layer: explicit paths, lenient reads ------------------------

/// Reads the file at `path` leniently (D3): missing = empty + `present:
/// false`; unparseable lines warned + skipped; an unreadable existing file
/// warns + reads empty (the app degrades to defaults, never bricks).
pub fn read_file(path: &Path) -> Conf {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let (values, warnings) = parse(&text);
            Conf {
                path: path.to_path_buf(),
                present: true,
                values,
                warnings,
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Conf {
            path: path.to_path_buf(),
            present: false,
            ..Conf::default()
        },
        Err(error) => Conf {
            path: path.to_path_buf(),
            present: false,
            values: BTreeMap::new(),
            warnings: vec![format!("{} — reading failed: {error}", path.display())],
        },
    }
}

/// The atomic writer (D3): a tmp file in the SAME directory + `rename`
/// (atomic on POSIX — a reader never sees a half-written file); permissions
/// 0644 (the file carries no secrets — secrets stay env-only, D5).
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;

    let dir = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "kanbyte.env".into());
    let tmp = dir.join(format!(".{name}.tmp-{}", std::process::id()));
    {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.flush()?;
    }
    set_owner_readable(&tmp)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(unix)]
fn set_owner_readable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644))
}

#[cfg(not(unix))]
fn set_owner_readable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

/// The bulk writer (the first-load migration + onboarding paths): folds the
/// entries through the line-oriented write-back as ONE atomic write — an
/// existing file keeps its comments/unknown keys; a brand-new file carries the
/// header.
pub fn write_file(path: &Path, entries: &BTreeMap<String, String>) -> std::io::Result<()> {
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let mut out = String::new();
    if existing.trim().is_empty() {
        out.push_str(HEADER);
    } else {
        out.push_str(&existing);
    }
    for (key, value) in entries {
        out = render_set(&out, key, value);
    }
    write_atomic(path, &out)
}

// --- The cache layer (D3): process-wide, keyed by resolved path -----------

#[derive(Clone, Debug, Default)]
struct Entry {
    /// Whether the file has been observed (the read-once load happened).
    observed: bool,
    view: Conf,
    /// The one-shot first-start migration ran (or was claimed) for this path
    /// — per path, per process (D4).
    first_start_handled: bool,
}

static CACHE: OnceLock<RwLock<BTreeMap<PathBuf, Entry>>> = OnceLock::new();

fn cache() -> &'static RwLock<BTreeMap<PathBuf, Entry>> {
    CACHE.get_or_init(Default::default)
}

/// The live `KANBYTE_CONF` override (D2): the APP's config wins — per-test
/// scratch paths ride the app Env, not the process env — guarded by
/// `Context::current()` (laravel::config() panics outside the app) so pure
/// unit tests and early bootstrap fall through to the process env. Outside the
/// app the process env is the source (the CLI's `Application::run` exports
/// `.env` to it).
fn override_from_env() -> Option<String> {
    if laravel::context::Context::current().is_some() {
        let path = laravel::config()
            .section::<crate::config::services::KanbyteConf>()
            .path
            .clone();
        if let Some(path) = path.filter(|value| !value.trim().is_empty()) {
            return Some(path);
        }
    }
    std::env::var(OVERRIDE_ENV)
        .ok()
        .filter(|value| !value.trim().is_empty())
}

/// The discovered conf path (D2).
pub fn path() -> PathBuf {
    discover(override_from_env().as_deref())
}

/// Read-once load (D3): the first access per path reads the file into the
/// cache; later accesses read the cache. Write-through operations keep the
/// entry mirroring the file.
pub fn load() -> Conf {
    load_at(path())
}

/// [`load`] for an explicit path — the unit-test seam (scratch dirs, no CWD
/// discovery).
pub fn load_at(path: PathBuf) -> Conf {
    {
        let cache = cache().read().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(entry) = cache.get(&path).filter(|entry| entry.observed) {
            return entry.view.clone();
        }
    }
    // First observation: read the file once, then claim the entry (a racing
    // observer may have loaded meanwhile — its view wins).
    let view = read_file(&path);
    let mut cache = cache().write().unwrap_or_else(|poisoned| poisoned.into_inner());
    let entry = cache.entry(path).or_default();
    if !entry.observed {
        entry.view = view;
        entry.observed = true;
    }
    entry.view.clone()
}

/// The manual re-read (D3/D8): re-reads the file into the cache — the ONLY
/// re-read path (no file watcher). Never hard-fails: a missing file reports
/// `reloaded: false` + a warning; corrupt lines warn and skip.
pub fn flush() -> FlushReport {
    flush_at(path())
}

/// [`flush`] for an explicit path — the unit-test seam.
pub fn flush_at(path: PathBuf) -> FlushReport {
    let view = read_file(&path);
    let mut warnings = view.warnings.clone();
    if !view.present {
        warnings.push(format!("{} not found — nothing to reload", path.display()));
    }
    let report = FlushReport {
        reloaded: view.present,
        warnings,
    };
    let mut cache = cache().write().unwrap_or_else(|poisoned| poisoned.into_inner());
    let entry = cache.entry(path).or_default();
    entry.view = view;
    entry.observed = true;
    report
}

/// Whether the conf file is present (the cached view — no syscall per call):
/// the first-start redirect gate and the migration guard read this.
pub fn present() -> bool {
    let path = path();
    let cache = cache().read().unwrap_or_else(|poisoned| poisoned.into_inner());
    cache
        .get(&path)
        .is_some_and(|entry| entry.observed && entry.view.present)
}

/// The one-shot first-start claim (D4): a per-path test-and-set — true for the
/// ONE caller that should run the migration (the file absent at first
/// observation), false for every later caller and whenever the file was
/// present (nothing to migrate).
pub fn claim_first_start() -> bool {
    let path = path();
    if load_at(path.clone()).present {
        return false;
    }
    let mut cache = cache().write().unwrap_or_else(|poisoned| poisoned.into_inner());
    let entry = cache.entry(path).or_default();
    !std::mem::replace(&mut entry.first_start_handled, true)
}

/// Write-through save (D3): render + atomic write + cache refresh (the cache
/// always mirrors the file after any operation).
pub fn set(key: &str, value: &str) -> std::io::Result<()> {
    set_at(path(), key, value)
}

/// [`set`] for an explicit path — the unit-test seam.
pub fn set_at(path: PathBuf, key: &str, value: &str) -> std::io::Result<()> {
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    write_atomic(&path, &render_set(&text, key, value))?;
    refresh(&path);
    Ok(())
}

/// Write-through delete (D4): the file entry goes, the cache mirrors.
pub fn remove(key: &str) -> std::io::Result<()> {
    remove_at(path(), key)
}

/// [`remove`] for an explicit path — the unit-test seam.
pub fn remove_at(path: PathBuf, key: &str) -> std::io::Result<()> {
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    write_atomic(&path, &render_remove(&text, key))?;
    refresh(&path);
    Ok(())
}

/// The bulk write-through (the migration + onboarding paths): one atomic
/// write, then the cache refresh.
pub fn write_entries(entries: &BTreeMap<String, String>) -> std::io::Result<()> {
    write_entries_at(path(), entries)
}

/// [`write_entries`] for an explicit path — the unit-test seam.
pub fn write_entries_at(path: PathBuf, entries: &BTreeMap<String, String>) -> std::io::Result<()> {
    write_file(&path, entries)?;
    refresh(&path);
    Ok(())
}

/// Re-reads the file into the cache entry (the write-through refresh).
fn refresh(path: &Path) {
    let view = read_file(path);
    let mut cache = cache().write().unwrap_or_else(|poisoned| poisoned.into_inner());
    let entry = cache.entry(path.to_path_buf()).or_default();
    entry.view = view;
    entry.observed = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unique scratch path (the unit tests never touch the CWD discovery —
    /// cargo test runs with CWD = the app root, where a stray kanbyte.env
    /// would be a hazard, D2).
    fn scratch(name: &str) -> PathBuf {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        std::env::temp_dir().join(format!("kanbyte-conf-test-{name}-{}-{seq}.env", std::process::id()))
    }

    #[test]
    fn the_parser_round_trips_comments_blanks_and_values() {
        let text = "# a comment\n\ntheme = dark\nlive_spawn = true\n";
        let (values, warnings) = parse(text);
        assert!(warnings.is_empty());
        assert_eq!(values.get("theme").map(String::as_str), Some("dark"));
        assert_eq!(values.get("live_spawn").map(String::as_str), Some("true"));

        // The write-back preserves the comments + order and rewrites one line.
        let rewritten = render_set(text, "theme", "light");
        assert!(rewritten.starts_with("# a comment\n\n"), "the comment survives");
        assert!(rewritten.contains("theme = light"));
        assert!(rewritten.contains("live_spawn = true"), "the other key survives");
    }

    #[test]
    fn the_parser_splits_on_the_first_equals_and_keeps_unknown_keys() {
        let (values, warnings) = parse("odd_key = a = b = c\nfuture_key = 1\n");
        assert!(warnings.is_empty());
        assert_eq!(
            values.get("odd_key").map(String::as_str),
            Some("a = b = c"),
            "first-= split"
        );
        assert_eq!(
            values.get("future_key").map(String::as_str),
            Some("1"),
            "unknown keys kept"
        );

        // Values are raw + trimmed: no quote stripping, no escapes.
        let (values, _) = parse("quoted = \"kept raw\"\nspaced =   x  \n");
        assert_eq!(values.get("quoted").map(String::as_str), Some("\"kept raw\""));
        assert_eq!(values.get("spaced").map(String::as_str), Some("x"));
    }

    #[test]
    fn corrupt_lines_warn_and_skip_empty_and_missing_files_are_empty() {
        let (values, warnings) = parse("nonsense line\ntheme = dark\n= orphan\n");
        assert_eq!(warnings.len(), 2, "both unparseable lines warned");
        assert_eq!(values.len(), 1);
        assert_eq!(values.get("theme").map(String::as_str), Some("dark"));

        // Empty/missing file = empty (first start, D2) — no warnings.
        let (values, warnings) = parse("");
        assert!(values.is_empty() && warnings.is_empty());
    }

    #[test]
    fn the_write_back_rewrites_duplicates_and_appends_missing_keys() {
        let text = "# header\ntheme = dark\ntheme = light\nherdr_bin = herdr\n";
        let rewritten = render_set(text, "theme", "light");
        assert_eq!(
            rewritten.matches("theme = ").count(),
            1,
            "the duplicate collapses to one line"
        );
        assert!(rewritten.contains("# header"));
        assert!(rewritten.contains("herdr_bin = herdr"));

        let appended = render_set(text, "project_dir", "/srv/app");
        assert!(appended.ends_with("project_dir = /srv/app\n"), "a missing key appends");

        let removed = render_remove(text, "theme");
        assert!(!removed.contains("theme"), "the key's lines go");
        assert!(removed.contains("herdr_bin = herdr"), "the rest survives");
    }

    #[test]
    fn discovery_prefers_the_override_and_falls_back_to_the_cwd_default() {
        assert_eq!(
            discover(Some("/scratch/kanbyte.env")),
            PathBuf::from("/scratch/kanbyte.env")
        );
        assert_eq!(
            discover(Some("  /scratch/other.env  ")),
            PathBuf::from("/scratch/other.env"),
            "trimmed"
        );
        assert_eq!(
            discover(Some("   ")),
            PathBuf::from(DEFAULT_FILE),
            "empty counts as unset"
        );
        assert_eq!(discover(None), PathBuf::from(DEFAULT_FILE), "CWD-relative default");
    }

    #[test]
    fn write_through_saves_mirror_the_file() {
        let path = scratch("write-through");
        let cleanup = |path: PathBuf| {
            let _ = std::fs::remove_file(path);
        };

        // A missing file: the save creates it (write-through, D3).
        set_at(path.clone(), "theme", "dark").unwrap();
        assert_eq!(read_file(&path).values.get("theme").map(String::as_str), Some("dark"));
        assert!(path.exists(), "the file was created");

        // The update rewrites the line; the cache mirrors without a re-read.
        set_at(path.clone(), "theme", "light").unwrap();
        assert_eq!(
            load_at(path.clone()).values.get("theme").map(String::as_str),
            Some("light")
        );
        assert_eq!(
            read_file(&path).values.get("theme").map(String::as_str),
            Some("light"),
            "the file mirrors"
        );

        // The delete removes the entry; the cache mirrors.
        remove_at(path.clone(), "theme").unwrap();
        assert!(!load_at(path.clone()).values.contains_key("theme"));
        cleanup(path);
    }

    #[test]
    fn flush_picks_up_hand_edits_and_reports_the_state() {
        let path = scratch("flush");
        set_at(path.clone(), "theme", "dark").unwrap();
        assert_eq!(
            load_at(path.clone()).values.get("theme").map(String::as_str),
            Some("dark")
        );

        // A hand edit reaches the running app only through the flush (D3 —
        // no watcher): the cache re-reads, the report says so.
        std::fs::write(&path, "theme = light\nproject_dir = /srv/app\n").unwrap();
        let report = flush_at(path.clone());
        assert!(report.reloaded);
        assert!(report.warnings.is_empty());
        assert_eq!(
            load_at(path.clone()).values.get("theme").map(String::as_str),
            Some("light")
        );
        assert_eq!(
            load_at(path.clone()).values.get("project_dir").map(String::as_str),
            Some("/srv/app")
        );

        // A missing file: reloaded false + a warning — never a hard failure.
        std::fs::remove_file(&path).unwrap();
        let report = flush_at(path.clone());
        assert!(!report.reloaded);
        assert!(!report.warnings.is_empty(), "the missing file is reported");
    }

    #[test]
    fn corrupt_files_degrade_leniently_at_load_and_flush() {
        let path = scratch("corrupt");
        std::fs::write(&path, "theme = dark\nbroken line\nlive_spawn = true\n").unwrap();

        // Startup: the corrupt line warns + skips, the rest loads (D3).
        let view = load_at(path.clone());
        assert!(view.present);
        assert_eq!(view.warnings.len(), 1);
        assert_eq!(view.values.get("theme").map(String::as_str), Some("dark"));
        assert_eq!(view.values.get("live_spawn").map(String::as_str), Some("true"));

        // Flush: the same leniency, reported.
        let report = flush_at(path.clone());
        assert!(report.reloaded);
        assert_eq!(report.warnings.len(), 1);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn the_bulk_writer_creates_with_a_header_and_merges_into_existing_files() {
        let path = scratch("bulk");
        let mut entries = BTreeMap::new();
        entries.insert("theme".to_string(), "dark".to_string());
        entries.insert("live_spawn".to_string(), "true".to_string());

        write_entries_at(path.clone(), &entries).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# kanbyte.env"), "a brand-new file carries the header");
        let view = load_at(path.clone());
        assert_eq!(view.values.get("theme").map(String::as_str), Some("dark"));
        assert_eq!(view.values.get("live_spawn").map(String::as_str), Some("true"));

        // Merging into an existing file keeps its comments + unknown keys.
        std::fs::write(&path, "# hand note\nfuture_key = 1\n").unwrap();
        refresh(&path);
        let mut entries = BTreeMap::new();
        entries.insert("theme".to_string(), "light".to_string());
        write_entries_at(path.clone(), &entries).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# hand note"), "the hand note survives");
        assert!(text.contains("future_key = 1"), "the unknown key survives");
        assert!(text.contains("theme = light"));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn the_first_start_claim_is_once_per_path_and_false_when_present() {
        // The file present: nothing to migrate — the claim is false.
        let present = scratch("claim-present");
        set_at(present.clone(), "theme", "dark").unwrap();
        assert!(!claim_for(present.clone()), "the file present ⇒ nothing to migrate");
        std::fs::remove_file(&present).unwrap();

        // The file absent: the first claim wins, later claims lose.
        let absent = scratch("claim-absent");
        assert!(claim_for(absent.clone()), "the first caller claims the one-shot");
        assert!(!claim_for(absent.clone()), "the claim is once per path (D4)");
        assert!(!claim_for(absent.clone()), "still claimed");
    }

    /// The claim mechanics for an explicit path (the live `claim_first_start`
    /// reads the discovered path — this pins the per-path test-and-set).
    fn claim_for(path: PathBuf) -> bool {
        if load_at(path.clone()).present {
            return false;
        }
        let mut cache = cache().write().unwrap_or_else(|poisoned| poisoned.into_inner());
        let entry = cache.entry(path).or_default();
        !std::mem::replace(&mut entry.first_start_handled, true)
    }
}
