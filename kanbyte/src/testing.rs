use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use laravel::Application;
use laravel::foundation::ApplicationBuilder;

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

/// A unique scratch kanbyte.env path (add-file-driven-config D2): one per test
/// app — parallel tests never share a settings file (the process-wide conf
/// cache keys by resolved path). cargo test runs with CWD = the app root, so
/// discovery WITHOUT the override would read (or create) the repo's own
/// kanbyte.env — every test app is pointed at its own scratch file instead.
fn scratch_conf_path() -> PathBuf {
    let seq = SCRATCH_SEQ.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!("kanbyte-test-conf-{}-{seq}.env", std::process::id()))
}

/// Create a fresh application for tests, reading `.env.testing` or `.env` with
/// the overrides below; kanbyte.env points at a pre-created EMPTY scratch file
/// (first start acknowledged — the file tier starts clean, the first-start
/// redirect never fires, and the retired env tier can't leak dev values in).
pub fn create() -> Application {
    configure().create()
}

/// Configure a fresh test app with a unique scratch kanbyte.env (pre-created
/// empty — see [`create`]).
pub fn configure() -> ApplicationBuilder {
    configure_with_conf("")
}

/// Like [`configure`], but the scratch kanbyte.env is PRE-WRITTEN with
/// `contents` before the app builds — for fixtures whose settings values must
/// exist at the first load (the hermetic shim endpoint, a dead herdr path…).
/// The settings env tier is retired (add-file-driven-config D4), so these ride
/// the FILE tier, not `with_env`.
pub fn configure_with_conf(contents: &str) -> ApplicationBuilder {
    let conf = scratch_conf_path();
    std::fs::write(&conf, contents).unwrap_or_else(|error| {
        panic!(
            "the scratch kanbyte.env {} could not be written: {error}",
            conf.display()
        )
    });
    configure_at(&conf)
}

/// Like [`configure`], but the scratch kanbyte.env is NOT pre-created — the
/// FIRST-START state (add-file-driven-config D6: the file is the marker; while
/// it is MISSING the web requests redirect to /setup). The path stays unique
/// per test app (the process-wide conf cache keys by resolved path); the
/// one-shot migration finds nothing to seed (fresh test db, no process-env
/// settings keys) so the first-start state stands.
pub fn configure_without_conf() -> ApplicationBuilder {
    configure_at(&scratch_conf_path())
}

/// The shared test-app builder: per-app Env (the isolated test database, the
/// retired-tier guard) + the unique scratch kanbyte.env via `KANBYTE_CONF`.
fn configure_at(conf: &std::path::Path) -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            // Isolated test database: `refresh_database()` builds numbered slot copies from the
            // migrations, so tests never read or write the development database.
            (
                "DATABASE_URL",
                "sqlite://storage/app/testing.sqlite?mode=rwc&journal_mode=wal&synchronous=normal",
            ),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        // The settings file tier (D2): this app's unique scratch kanbyte.env —
        // per-app Env, so parallel tests stay isolated (the conf cache keys by
        // path). Live spawn stays OFF by registry default (the cost gate); the
        // retired env tier no longer carries it.
        .with_env("KANBYTE_CONF", conf.to_string_lossy())
        .refresh_database()
}
