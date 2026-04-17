use clap::Parser;
use std::panic;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "mech-comm", version, about = "Voice-controlled game input")]
struct Cli {
    #[arg(long, default_value = "config.yaml")]
    config: String,

    #[arg(long)]
    log_level: Option<String>,
}

fn main() {
    let cli = Cli::parse();

    let env_filter = match cli.log_level.as_deref() {
        Some(lvl) => EnvFilter::try_new(lvl).unwrap_or_else(|e| {
            eprintln!("invalid --log-level: {e}; falling back to info");
            EnvFilter::try_new("info").unwrap()
        }),
        None => EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| EnvFilter::try_new("info").unwrap()),
    };

    let file_appender = tracing_appender::rolling::daily("var/log", "mech-comm.log");
    let (file_writer, _guard) = tracing_appender::non_blocking(file_appender);

    let fmt_layer = tracing_subscriber::fmt::layer().with_writer(std::io::stdout);
    let file_layer = tracing_subscriber::fmt::layer().with_writer(file_writer);

    tracing_subscriber::registry()
        .with(env_filter)
        .with(fmt_layer)
        .with(file_layer)
        .init();

    panic::set_hook(Box::new(|info| {
        let backtrace = std::backtrace::Backtrace::capture();
        tracing::error!(
            panic_message = %info,
            backtrace = %backtrace,
            "thread panicked"
        );
    }));

    tracing::info!(
        config_path = %cli.config,
        "mech-comm bootstrap ready"
    );
}
