//! Command-line and environment configuration.

use clap::{Args, Parser, Subcommand};

/// AlertForge — a resilient, observable alert-rule evaluation and incident
/// management control plane.
#[derive(Debug, Parser)]
#[command(name = "alertforge-node", version, about)]
pub struct Cli {
    /// Subcommand to run. Defaults to `serve` when omitted.
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Supported subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Run the GraphQL server.
    Serve(ServeArgs),
    /// Run a self-contained demo scenario and exit.
    Demo,
}

/// Arguments for the `serve` subcommand.
#[derive(Debug, Clone, Args)]
pub struct ServeArgs {
    /// Address to bind the HTTP server to.
    #[arg(long, env = "AF_BIND_ADDR", default_value = "0.0.0.0:8080")]
    pub bind_addr: String,

    /// Boundary rate limit for mutations, in requests per second.
    #[arg(long, env = "AF_RATE_LIMIT_RPS", default_value_t = 100)]
    pub rate_limit_rps: u32,

    /// Whether a recovering sample auto-resolves its active incident.
    #[arg(long, env = "AF_AUTO_RESOLVE", default_value_t = true)]
    pub auto_resolve: bool,
}

impl Default for ServeArgs {
    fn default() -> Self {
        Self {
            bind_addr: "0.0.0.0:8080".to_string(),
            rate_limit_rps: 100,
            auto_resolve: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let a = ServeArgs::default();
        assert_eq!(a.rate_limit_rps, 100);
        assert!(a.auto_resolve);
        assert!(a.bind_addr.ends_with(":8080"));
    }

    #[test]
    fn cli_parses_serve() {
        let cli = Cli::parse_from(["alertforge-node", "serve", "--rate-limit-rps", "5"]);
        match cli.command {
            Some(Command::Serve(a)) => assert_eq!(a.rate_limit_rps, 5),
            _ => panic!("expected serve"),
        }
    }
}
