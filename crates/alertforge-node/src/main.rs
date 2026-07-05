//! Binary entry point for the AlertForge control plane.

use alertforge_node::config::{Cli, Command, ServeArgs};
use alertforge_node::{demo, startup, telemetry};
use clap::Parser;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    telemetry::init_tracing();

    let cli = Cli::parse();
    match cli.command {
        Some(Command::Demo) => demo::run().await,
        Some(Command::Serve(args)) => startup::serve(&args).await,
        None => startup::serve(&ServeArgs::default()).await,
    }
}
