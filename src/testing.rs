use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    without_database().refresh_database()
}

/// The test application without `refresh_database`, which only runs with `APP_ENV=testing`: for the few tests that
/// need another environment, such as production's host check.
pub fn without_database() -> ApplicationBuilder {
    crate::configure().for_testing(env!("CARGO_MANIFEST_DIR")).with_envs([
        ("APP_ENV", "testing"),
        ("ACCESS_ALLOWED_EMAILS", "owner@example.com"),
        ("ACCESS_AUD", "test-audience"),
        ("ACCESS_DEV_BYPASS", "false"),
        ("ACCESS_TEAM_DOMAIN", "https://example-test.cloudflareaccess.com"),
        ("APP_DEBUG", "true"),
        ("BCRYPT_ROUNDS", "4"),
        (
            "BRAIN_PATH",
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/brain"),
        ),
        ("BRAIN_SHOW_PRIVATE", "false"),
        ("BROADCAST_CONNECTION", "discard"),
        ("CACHE_STORE", "memory"),
        ("DB_CONNECTION", "sqlite"),
        ("DATABASE_URL", "sqlite::memory:"),
        ("FEATURE_STORE", "memory"),
        ("INERTIA_SSR", "false"),
        ("MAIL_MAILER", "log"),
        ("OTEL_SDK_DISABLED", "true"),
        (
            "PUSH_KEYS_FILE",
            concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-vapid.json"),
        ),
        ("QUEUE_CONNECTION", "sync"),
        ("SEARCH_ENGINE", "database"),
        ("SESSION_DRIVER", "memory"),
        ("SMS_SENDER", "log"),
        ("WORKFLOW_STORE", "memory"),
    ])
}
