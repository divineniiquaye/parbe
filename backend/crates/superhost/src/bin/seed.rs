// CLI binary: stdout and stderr are its interface, not stray debug output.
#![allow(clippy::print_stdout, clippy::print_stderr)]

#[path = "../seed/mod.rs"]
mod seed;

use std::process::ExitCode;

use sqlx::postgres::PgPoolOptions;
use superhost::config::Config;

#[tokio::main]
async fn main() -> ExitCode {
    let options = match seed::Options::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(err) => {
            eprintln!("seed: {err}");
            return ExitCode::FAILURE;
        }
    };
    let guards = seed::Guards::from_env();
    if let Err(err) = seed::check_guards(&options, &guards) {
        eprintln!("seed: {err}");
        return ExitCode::FAILURE;
    }

    let config = Config::from_env();
    let Some(url) = config.database_url_preferred() else {
        eprintln!("seed: set DATABASE_URL_UNPOOLED (or DATABASE_URL) first");
        return ExitCode::FAILURE;
    };
    let pool = match PgPoolOptions::new().max_connections(1).connect(url).await {
        Ok(pool) => pool,
        Err(err) => {
            eprintln!("seed: cannot connect: {err}");
            return ExitCode::FAILURE;
        }
    };

    match seed::execute(&pool, &options, &guards).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("seed: {err}");
            ExitCode::FAILURE
        }
    }
}
