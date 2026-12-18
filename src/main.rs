// @arch module entry: Parse the command line and pick a mode
mod accounting;
mod agent;
mod auth;
mod backend;
mod build;
mod changelog;
mod inference;
mod kernel;
mod lean;
mod memory;
mod mention;
mod nix;
mod repl;
mod session;
mod shell;
mod spec;
mod toolchain;
mod tools;
mod tui;
mod update;

use agent::{Agent, Update};
use anyhow::{ensure, Result};
use auth::Gateway;
use clap::{Args, Parser, Subcommand};
use std::io::{self, IsTerminal, Read};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    version,
    about = "Endo · a Lean 4 agent. Run without arguments to open the spec editor.",
    args_conflicts_with_subcommands = true,
    override_usage = "endo [OPTIONS] [FILE.spec.json]\n       endo <COMMAND>"
)]
struct Cli {
    #[arg(long, hide = true)]
    resume: Option<String>,
    #[command(flatten)]
    spec: Spec,
    #[command(subcommand)]
    command: Option<Command>,
}

// @arch node: The spec to open, and what to do with it instead of editing it
#[derive(Args, Default)]
struct Spec {
    /// A specification to open in the editor. A new draft when omitted, or endo.spec.json with
    /// --sync, --export, --build or --lower
    #[arg(value_name = "FILE.spec.json", value_parser = spec_file)]
    file: Option<PathBuf>,
    /// Refine a document from stdin and print a JSON report
    #[arg(long, conflicts_with = "file")]
    batch: bool,
    /// Write the current intent-to-Lean links into the file and exit
    #[arg(long, conflicts_with = "batch")]
    sync: bool,
    /// Check the saved program and its linked theorems and create a new Lean source file
    #[arg(long, conflicts_with_all = ["batch", "sync"], value_name = "MAIN.lean")]
    export: Option<PathBuf>,
    /// Audit and build a reviewed standalone Lean CLI locally for this machine
    #[arg(long, conflicts_with_all = ["batch", "sync", "export"])]
    build: bool,
    /// Lower reviewed Lean definitions to C using the local Lean compiler
    #[arg(long, conflicts_with_all = ["batch", "sync", "export", "build"])]
    lower: bool,
}

// A misspelled command must not open an editor on a new file of that name.
fn spec_file(s: &str) -> Result<PathBuf, String> {
    if s.ends_with(".spec.json") {
        Ok(s.into())
    } else {
        Err("not a command, and not a .spec.json file. Run endo --help for the commands".into())
    }
}

impl Spec {
    fn requested(&self) -> bool {
        self.file.is_some()
            || self.batch
            || self.sync
            || self.export.is_some()
            || self.build
            || self.lower
    }
}

#[derive(Subcommand)]
enum Command {
    /// Run a tool from the pinned nixpkgs, with the Nix installed here or a private one on Linux
    Package {
        package: String,
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Open the standalone agent chat
    Agent,
    /// Choose what answers model calls and where Lean runs
    Setup {
        /// Skip the dialog: functorial, claude or codex
        #[arg(long, value_name = "PROVIDER")]
        inference: Option<String>,
        /// Skip the dialog: functorial or local. Local downloads Lean and Mathlib now
        #[arg(long, value_name = "PLACE")]
        lean: Option<String>,
    },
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
    /// Check Lean code from an argument or stdin, where `endo setup` put Lean
    #[command(args_conflicts_with_subcommands = true)]
    Lean {
        #[command(subcommand)]
        command: Option<LeanCommand>,
        code: Option<String>,
    },
}

#[derive(Subcommand)]
enum LeanCommand {
    /// Run Lean inputs one after another, each on the environment the last one left
    Repl {
        /// The Lean environment: a toolchain key, or a finished build's key
        #[arg(long)]
        env: Option<String>,
    },
    /// Build a Lake project from a git repository, where `endo setup` put Lean
    Build(BuildArgs),
}

#[derive(Args)]
#[command(args_conflicts_with_subcommands = true, arg_required_else_help = true)]
struct BuildArgs {
    #[command(subcommand)]
    command: Option<BuildCommand>,
    /// An https:// git repository, such as https://github.com/AxiomMath/CFSG
    git: Option<String>,
    /// A branch, tag or commit. The remote's HEAD when omitted
    #[arg(long)]
    rev: Option<String>,
    /// A Lake target to build. Repeat for more; the lakefile's defaults when omitted
    #[arg(long = "target", value_name = "TARGET")]
    targets: Vec<String>,
    /// A build size your account may use. Only for builds on Functorial
    #[arg(long)]
    size: Option<String>,
    /// Follow the build until it ends
    #[arg(long)]
    watch: bool,
}

#[derive(Subcommand)]
enum BuildCommand {
    /// Show a build
    Status {
        id: String,
        /// Follow the build until it ends
        #[arg(long)]
        watch: bool,
    },
    /// Print the end of a build's log
    Log { id: String },
    /// List your builds
    List,
    /// Stop a running build. Its files are kept, so the same build resumes
    Cancel { id: String },
    /// Run a local build inside the process that `endo lean build` detached
    #[command(hide = true)]
    Run { id: String },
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

// @arch node: Route `endo lean build` and its subcommands
async fn lean_build(args: BuildArgs) -> Result<ExitCode> {
    let on = build::Builder::current()?;
    match (args.command, args.git) {
        (Some(BuildCommand::Status { id, watch }), _) => build::status(&on, &id, watch).await,
        (Some(BuildCommand::Log { id }), _) => build::log(&on, &id).await,
        (Some(BuildCommand::List), _) => build::list(&on).await,
        (Some(BuildCommand::Cancel { id }), _) => build::cancel(&on, &id).await,
        (Some(BuildCommand::Run { id }), _) => {
            lean::project::run(&id).await.map(|()| ExitCode::SUCCESS)
        }
        (None, Some(git)) => {
            // @arch step lean-build 10: main -> build: start(git, rev, targets)
            build::start(
                &on,
                build::Start {
                    git,
                    rev: args.rev,
                    targets: args.targets,
                    size: args.size,
                    watch: args.watch,
                },
            )
            .await
        }
        (None, None) => anyhow::bail!("give a git repository, or status, log, list or cancel"),
    }
}

// @arch node: Route the Lean REPL and builds, which choose their own exit code
async fn run(cli: Cli) -> Result<ExitCode> {
    match cli.command {
        Some(Command::Lean {
            command: Some(LeanCommand::Build(args)),
            ..
        }) => lean_build(args).await,
        Some(Command::Lean {
            command: Some(LeanCommand::Repl { env }),
            ..
        }) => repl::run(&Gateway::open(false)?, env).await,
        cmd => run_once(Cli {
            command: cmd,
            ..cli
        })
        .await
        .map(|()| ExitCode::SUCCESS),
    }
}

async fn open_spec(s: Spec) -> Result<()> {
    spec::run(s.file, s.batch, s.sync, s.export, s.build, s.lower).await
}

// @arch node: Choose providers in a dialog, or from flags without a terminal
async fn setup(inference: Option<String>, lean: Option<String>) -> Result<()> {
    if inference.is_none() && lean.is_none() {
        ensure!(
            io::stdin().is_terminal() && io::stdout().is_terminal(),
            "without a terminal, use --inference and --lean"
        );
        println!("{}", tui::setup::run().await?);
        return Ok(());
    }
    let choice = backend::choose(inference.as_deref(), lean.as_deref())?;
    backend::save(choice)?;
    println!(
        "Saved. Models: {}. Lean: {}.",
        choice.inference.name(),
        choice.lean.name()
    );
    if choice.lean == backend::Lean::Local {
        let dir = lean::local::prepare().await?;
        println!("Lean and Mathlib are ready in {}", dir.display());
    }
    if choice.account() && !Gateway::open(false)?.signed_in()? {
        println!("Run `endo auth login` to sign in to Functorial.");
    }
    Ok(())
}

// @arch node: Dispatch Spec editing, checking, native builds and export with the same document format
// @arch external user: Person · Types in the terminal, or pipes text into Endo
// @arch io user: Arguments and stdin in, the answer on stdout and progress on stderr
async fn run_once(cli: Cli) -> Result<()> {
    match cli.command {
        Some(Command::Package { package, args }) => toolchain::package(package, args).await,
        Some(Command::Setup { inference, lean }) => setup(inference, lean).await,
        None if cli.spec.requested() => open_spec(cli.spec).await,
        Some(Command::Auth(cmd)) => match cmd {
            Auth::Login {
                staging,
                no_browser,
            } => {
                // @arch step login 10: user -> main: endo auth login
                // @arch step login 15: main -> auth: login
                let message = Gateway::open(staging)?
                    .login(no_browser, |url| {
                        println!("Open this address to sign in\n{url}")
                    })
                    .await?;
                println!("{}", tui::setup::switched(&message));
                Ok(())
            }
            Auth::Status => Gateway::open(false)?.status().await,
            Auth::Logout => Gateway::open(false)?.logout().await,
        },
        Some(Command::Accounting) => accounting::report(),
        Some(Command::Update { staging }) => {
            update::run(staging, |s| println!("{s}")).await.map(|_| ())
        }
        Some(Command::Lean { code, .. }) => {
            println!(
                "{}",
                lean::check(&Gateway::open(false)?, &input(code.unwrap_or_default())?).await?
            );
            Ok(())
        }
        None if cli.resume.is_none() && io::stdin().is_terminal() && io::stdout().is_terminal() => {
            open_spec(Spec::default()).await
        }
        None | Some(Command::Agent) if io::stdin().is_terminal() && io::stdout().is_terminal() => {
            tui::run(Agent::new()?, cli.resume).await
        }
        cmd => {
            let prompt = match cmd {
                Some(Command::Run { prompt }) => prompt.join(" "),
                _ => String::new(),
            };
            let mut agent = Agent::new()?;
            let mut answer = tui::print::Printer::new();
            let result = agent
                .turn(input(prompt)?, "", |event| match event {
                    Update::Meter(..) => (),
                    Update::Notice(s) | Update::Login(s) => {
                        answer.finish();
                        eprintln!("{s}");
                    }
                    Update::Text(s) => answer.push(&s),
                    Update::Tool(name) => {
                        answer.finish();
                        eprint!("{name} … ");
                    }
                    Update::Result { ok: true, .. } => eprintln!("ok"),
                    Update::Result { text, .. } => eprintln!("{text}"),
                })
                .await;
            answer.finish();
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

fn failed(e: anyhow::Error) -> ExitCode {
    eprintln!("error: {}", auth::clean(&format!("{e:#}")));
    ExitCode::FAILURE
}

// @arch node: Run one command, stop it on Ctrl+C, and let a token refresh finish
#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Err(e) = backend::validate() {
        return failed(e);
    }
    // Ctrl-C in the REPL stops the running input, and the REPL ends its session itself.
    let repl = matches!(
        cli.command,
        Some(Command::Lean {
            command: Some(LeanCommand::Repl { .. }),
            ..
        })
    );
    let exit = if repl {
        run(cli).await.unwrap_or_else(failed)
    } else {
        tokio::select! {
            result = run(cli) => result.unwrap_or_else(failed),
            _ = tokio::signal::ctrl_c() => ExitCode::from(130),
        }
    };
    auth::finish_refresh().await;
    exit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spec_file_opens_without_a_subcommand_and_a_typo_does_not() {
        let parse = |args: &[&str]| Cli::try_parse_from([&["endo"], args].concat());
        let cli = parse(&["dir/filename.spec.json"]).unwrap();
        assert!(cli.command.is_none() && cli.spec.requested());
        assert_eq!(
            cli.spec.file.unwrap(),
            PathBuf::from("dir/filename.spec.json")
        );
        assert!(parse(&["a.spec.json", "--build"]).unwrap().spec.build);
        assert!(parse(&["--batch"]).unwrap().spec.batch);
        assert!(!parse(&[]).unwrap().spec.requested());
        assert!(matches!(
            parse(&["agent"]).unwrap().command,
            Some(Command::Agent)
        ));
        for bad in [
            &["spec"][..],
            &["lena"],
            &["a.spec.json", "--batch"],
            &["a.spec.json", "agent"],
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }
}
