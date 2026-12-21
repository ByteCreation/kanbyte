use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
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
            // Live spawn stays off in tests: the Go feature tests must never
            // reach a live OpenCode server from a developer .env (L5).
            ("KANBYTE_LIVE_SPAWN", "false"),
        ])
        .refresh_database()
}
