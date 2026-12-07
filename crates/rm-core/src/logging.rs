//! Logging setup using tracing.
//!
//! Log level is controlled by the RUST_LOG environment variable or the
//! configured log_level, falling back to "info".

use tracing_subscriber::{EnvFilter, FmtSubscriber};

/// Initialize the tracing subscriber.
pub fn init(log_level: Option<&str>) {
    let filter = match log_level {
        Some(level) => EnvFilter::try_new(level).unwrap_or_else(|_| EnvFilter::new("info")),
        None => EnvFilter::from_default_env(),
    };

    FmtSubscriber::builder()
        .with_env_filter(filter)
        .with_target(false)
        .with_thread_ids(true)
        .with_file(true)
        .with_line_number(true)
        .init();
}
