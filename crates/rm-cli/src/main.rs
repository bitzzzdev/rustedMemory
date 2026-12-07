//! rustedMemory CLI client.
//!
//! Connects to the daemon's Unix domain socket and issues commands.

use anyhow::{Context, Result};
use clap::Parser;
use std::path::PathBuf;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

const DEFAULT_SOCKET: &str = "/run/user/1000/rm/daemon.sock";

#[derive(Parser, Debug)]
#[command(name = "rm", about = "rustedMemory CLI client", long_about = None)]
struct Args {
    #[arg(long, default_value = DEFAULT_SOCKET)]
    socket: PathBuf,

    #[command(subcommand)]
    command: Commands,
}

#[derive(clap::Subcommand, Debug)]
enum Commands {
    /// Show the daemon's current observed state.
    Status,
    /// Show available commands.
    Help,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    match args.command {
        Commands::Status => run_status(&args.socket).await,
        Commands::Help => run_help(&args.socket).await,
    }
}

async fn send_request(socket: &PathBuf, request: &str) -> Result<String> {
    let stream = UnixStream::connect(socket)
        .await
        .with_context(|| format!("connect to daemon socket {}", socket.display()))?;
    let (mut read_half, mut write_half) = stream.into_split();

    write_half
        .write_all(format!("{}\n", request).as_bytes())
        .await
        .context("send request")?;

    let mut buf = String::new();
    read_half
        .read_to_string(&mut buf)
        .await
        .context("read response")?;

    Ok(buf.trim().to_string())
}

async fn run_status(socket: &PathBuf) -> Result<()> {
    let response = send_request(socket, "status").await?;
    // Try to pretty-print JSON; fall back to raw text.
    match serde_json::to_string_pretty(&serde_json::from_str::<serde_json::Value>(&response)?) {
        Ok(pretty) => println!("{}", pretty),
        Err(_) => println!("{}", response),
    }
    Ok(())
}

async fn run_help(socket: &PathBuf) -> Result<()> {
    let response = send_request(socket, "help").await?;
    println!("{}", response);
    Ok(())
}
