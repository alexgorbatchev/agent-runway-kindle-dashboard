use agent_runway_kindle_dashboard::{
    auth::TokenVerifier,
    model::Dashboard,
    render::Renderer,
    server::{self, ServerConfig},
};
use anyhow::{Context, Result, bail};
use chrono_tz::Tz;
use clap::{Parser, Subcommand};
use std::{fs, net::SocketAddr, path::PathBuf, time::Duration};

#[derive(Debug, Parser)]
#[command(
    name = "agent-runway-kindle-dashboard",
    version,
    about = "Render Agent Runway usage forecasts as 1072x1448 e-ink PNGs for Kindle"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Run the HTTP server that fetches Agent Runway data and serves /dashboard.png
    Serve {
        /// Address and port to listen on
        #[arg(long, env = "LISTEN", default_value = "127.0.0.1:7888")]
        listen: SocketAddr,

        /// Base URL of the upstream Agent Runway service
        #[arg(long, env = "RUNWAY_URL", default_value = "http://127.0.0.1:7869")]
        runway_url: String,

        /// Optional Host header override sent to Agent Runway
        #[arg(long, env = "RUNWAY_HOST")]
        runway_host: Option<String>,

        /// Optional trusted user header name expected by Agent Runway
        #[arg(long, env = "RUNWAY_TRUSTED_USER_HEADER")]
        runway_trusted_user_header: Option<String>,

        /// Optional trusted user header value sent to Agent Runway
        #[arg(long, env = "RUNWAY_TRUSTED_USER")]
        runway_trusted_user: Option<String>,

        /// SHA-256 hex digest (`sha256:<hex>`) of the required Bearer token
        #[arg(long, env = "AUTH_TOKEN_SHA256")]
        auth_token_sha256: Option<String>,

        /// Allow unauthenticated /dashboard.png requests (for loopback development only)
        #[arg(long, env = "ALLOW_UNAUTHENTICATED", default_value_t = false)]
        allow_unauthenticated: bool,

        /// Default IANA timezone for formatted timestamps and chart day ticks
        #[arg(long, env = "TIMEZONE", default_value = "UTC")]
        timezone: String,

        /// Upstream HTTP request timeout in seconds
        #[arg(long, env = "UPSTREAM_TIMEOUT_SECS", default_value_t = 10)]
        upstream_timeout_secs: u64,
    },

    /// Render a local /dashboard.json file directly to an 8-bit grayscale PNG
    Render {
        /// Path to a saved Agent Runway /dashboard.json file
        #[arg(long)]
        input: PathBuf,

        /// Output PNG file path
        #[arg(long)]
        output: PathBuf,

        /// IANA timezone for formatted timestamps and chart day ticks
        #[arg(long, env = "TIMEZONE", default_value = "UTC")]
        timezone: String,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    run_cli(cli).await
}

async fn run_cli(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Serve {
            listen,
            runway_url,
            runway_host,
            runway_trusted_user_header,
            runway_trusted_user,
            auth_token_sha256,
            allow_unauthenticated,
            timezone,
            upstream_timeout_secs,
        } => {
            let default_tz = parse_tz(&timezone)?;
            let auth = match auth_token_sha256 {
                Some(spec) => Some(TokenVerifier::from_sha256_spec(&spec)?),
                None if allow_unauthenticated => None,
                None => bail!(
                    "AUTH_TOKEN_SHA256 (--auth-token-sha256) is required unless --allow-unauthenticated is set"
                ),
            };
            let config = ServerConfig {
                listen,
                runway_url,
                runway_host,
                runway_trusted_user_header,
                runway_trusted_user,
                auth,
                default_tz,
                upstream_timeout: Duration::from_secs(upstream_timeout_secs),
            };
            server::run(config).await
        }
        Command::Render {
            input,
            output,
            timezone,
        } => {
            let tz = parse_tz(&timezone)?;
            let raw = fs::read_to_string(&input)
                .with_context(|| format!("failed to read {}", input.display()))?;
            let dashboard: Dashboard = serde_json::from_str(&raw)
                .with_context(|| format!("failed to parse JSON in {}", input.display()))?;
            let bytes = Renderer::new().render_png(&dashboard, tz)?;
            fs::write(&output, bytes)
                .with_context(|| format!("failed to write {}", output.display()))?;
            Ok(())
        }
    }
}

fn parse_tz(raw: &str) -> Result<Tz> {
    raw.parse::<Tz>()
        .map_err(|_| anyhow::anyhow!("unknown IANA timezone: {raw}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::tempdir;

    #[tokio::test]
    async fn render_subcommand_writes_png_file() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("dashboard.json");
        let output = dir.path().join("out.png");
        fs::write(
            &input,
            json!({ "generated_at": "2026-12-28T22:48:00Z", "providers": [] }).to_string(),
        )
        .unwrap();

        let cli = Cli::try_parse_from([
            "agent-runway-kindle-dashboard",
            "render",
            "--input",
            input.to_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
            "--timezone",
            "America/Los_Angeles",
        ])
        .unwrap();
        run_cli(cli).await.unwrap();

        let bytes = fs::read(&output).unwrap();
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
    }

    #[tokio::test]
    async fn serve_subcommand_refuses_to_start_without_auth_unless_opted_out() {
        let cli = Cli::try_parse_from(["agent-runway-kindle-dashboard", "serve"]).unwrap();
        let err = run_cli(cli).await.unwrap_err();
        assert!(err.to_string().contains("AUTH_TOKEN_SHA256"));

        let bad_hash_cli = Cli::try_parse_from([
            "agent-runway-kindle-dashboard",
            "serve",
            "--auth-token-sha256",
            "not-hex",
        ])
        .unwrap();
        assert!(run_cli(bad_hash_cli).await.is_err());
    }

    #[tokio::test]
    async fn render_subcommand_reports_missing_input_file() {
        let dir = tempdir().unwrap();
        let cli = Cli::try_parse_from([
            "agent-runway-kindle-dashboard",
            "render",
            "--input",
            dir.path().join("missing.json").to_str().unwrap(),
            "--output",
            dir.path().join("out.png").to_str().unwrap(),
        ])
        .unwrap();
        assert!(run_cli(cli).await.is_err());
    }

    #[test]
    fn parse_tz_rejects_unknown_zone() {
        assert!(parse_tz("UTC").is_ok());
        assert!(parse_tz("Not/A_Zone").is_err());
    }
}
