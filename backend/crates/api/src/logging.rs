use tracing_subscriber::EnvFilter;

pub fn init(app_env: &str) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    // A second init (tests) is harmless; ignore the error.
    let _ = if app_env == "production" {
        builder.json().try_init()
    } else {
        builder.try_init()
    };
}
