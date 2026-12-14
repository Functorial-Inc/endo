mod accounting;
mod agent;
mod auth;
mod inference;
mod kernel;
mod lean;
mod mention;
mod shell;
mod tools;
mod tui;
mod update;

use agent::{Agent, Update};
use anyhow::{ensure, Result};
use auth::Gateway;
use clap::{Parser, Subcommand};
use std::io::{self, IsTerminal, Read, Write};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    version,
    about = "Endo · a Lean 4 agent. Run without arguments to chat."
)]
struct Cli {
    #[arg(long, hide = true)]
    resume: Option<String>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Ask once. Reads stdin if no prompt is given
    Run { prompt: Vec<String> },
    /// Sign in, check the account, or sign out
    #[command(subcommand)]
    Auth(Auth),
    /// Show cumulative inference usage and estimated spend
    Accounting,
    /// Update this executable from the published releases
    Update {
        /// Get the latest release from staging.endo.sh
        #[arg(long)]
        staging: bool,
    },
    /// Check Lean code from an argument or stdin without asking the model
    Lean { code: Option<String> },
}

#[derive(Subcommand)]
enum Auth {
    /// Sign in with a Functorial account
    Login {
        /// Print the sign-in URL without opening it
        #[arg(long)]
        no_browser: bool,
        /// Explicitly use Functorial staging
        #[arg(long)]
        staging: bool,
    },
    /// Show the signed-in account
    Status,
    /// Revoke the sign-in and remove the local credential
    Logout,
}

fn input(mut s: String) -> Result<String> {
    if s.is_empty() && !io::stdin().is_terminal() {
        io::stdin().read_to_string(&mut s)?;
    }
    ensure!(
        !s.trim().is_empty(),
        "pass text as an argument or pipe it to stdin"
    );
    Ok(s)
}

async fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Some(Command::Auth(cmd)) => match cmd {
            Auth::Login {
                staging,
                no_browser,
            } => {
                let message = Gateway::open(staging)?
                    .login(no_browser, |url| {
                        println!("Open this address to sign in\n{url}")
                    })
                    .await?;
                println!("{message}");
                Ok(())
            }
            Auth::Status => Gateway::open(false)?.status().await,
            Auth::Logout => Gateway::open(false)?.logout().await,
        },
        Some(Command::Accounting) => accounting::report(),
        Some(Command::Update { staging }) => update::run(staging).await,
        Some(Command::Lean { code }) => {
            println!(
                "{}",
                lean::check(&Gateway::open(false)?, &input(code.unwrap_or_default())?).await?
            );
            Ok(())
        }
        None if io::stdin().is_terminal() && io::stdout().is_terminal() => {
            tui::run(Agent::new()?, cli.resume).await
        }
        cmd => {
            let prompt = match cmd {
                Some(Command::Run { prompt }) => prompt.join(" "),
                _ => String::new(),
            };
            let mut agent = Agent::new()?;
            let mut printing = false;
            let result = agent
                .turn(input(prompt)?, "", |event| match event {
                    Update::Meter(..) => (),
                    Update::Notice(s) | Update::Login(s) => eprintln!("{s}"),
                    Update::Text(s) => {
                        print!("{s}");
                        let _ = io::stdout().flush();
                        printing = true;
                    }
                    Update::Tool(name) => {
                        if printing {
                            println!();
                            printing = false;
                        }
                        eprint!("{name} … ");
                    }
                    Update::Result { ok: true, .. } => eprintln!("ok"),
                    Update::Result { text, .. } => eprintln!("{text}"),
                })
                .await;
            if printing {
                println!();
            }
            let meter = agent.session.meter;
            if meter.total.output > 0 || meter.total.input > 0 {
                eprintln!(
                    "ctx {}/{} · {}",
                    meter.ctx,
                    agent.session.window,
                    meter.total.summary()
                );
            }
            result?;
            Ok(())
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let exit = tokio::select! {
        result = run(cli) => match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {}", auth::clean(&format!("{e:#}")));
                ExitCode::FAILURE
            }
        },
        _ = tokio::signal::ctrl_c() => ExitCode::from(130),
    };
    auth::finish_refresh().await;
    exit
}
