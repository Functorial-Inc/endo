//! Run the actual binary with fake `claude`, `codex` and `nix` programs, and no account or network.
use serde_json::{json, Value};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Output},
};

struct Machine(tempfile::TempDir);

impl Machine {
    fn new() -> Self {
        let m = Self(tempfile::tempdir().unwrap());
        for d in ["bin", "home", "work"] {
            fs::create_dir(m.path().join(d)).unwrap();
        }
        m
    }
    fn path(&self) -> &Path {
        self.0.path()
    }
    fn program(&self, name: &str, script: &str) {
        let path = self.path().join("bin").join(name);
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fn endo(&self, inference: &str, args: &[&str]) -> Output {
        self.endo_reading(inference, args, "")
    }
    fn endo_reading(&self, inference: &str, args: &[&str], input: &str) -> Output {
        self.command(inference, args, input).output().unwrap()
    }
    fn command(&self, inference: &str, args: &[&str], input: &str) -> Command {
        let file = self.path().join("stdin");
        fs::write(&file, input).unwrap();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_endo"));
        cmd.args(args)
            .current_dir(self.path().join("work"))
            .env_clear()
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.path().join("bin").display()),
            )
            .env("HOME", self.path().join("home"))
            .env("SEEN", self.path())
            .env("ENDO_CREDENTIALS_FILE", self.path().join("creds.json"))
            .env("ENDO_LEDGER", self.path().join("spend.jsonl"))
            // Any request to Functorial would fail.
            .env("FUNCTORIAL_ID_URL", "http://127.0.0.1:1")
            .env("ENDO_INFERENCE", inference)
            .env("ENDO_LEAN", "local")
            .stdin(fs::File::open(file).unwrap());
        cmd
    }
    fn seen(&self, name: &str) -> String {
        fs::read_to_string(self.path().join(name)).unwrap_or_default()
    }
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Print one JSON value per line from a script, without the shell reading it.
fn lines(values: &[Value]) -> String {
    let body: Vec<_> = values.iter().map(Value::to_string).collect();
    format!("cat <<'END'\n{}\nEND", body.join("\n"))
}

fn claude(answer: &str) -> String {
    let half = answer.len() / 2;
    let delta = |s: &str| json!({"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":s}}});
    lines(&[
        json!({"type":"system"}),
        delta(&answer[..half]),
        delta(&answer[half..]),
        json!({"type":"result","subtype":"success","is_error":false,"stop_reason":"end_turn",
            "usage":{"input_tokens":3,"cache_read_input_tokens":50,"cache_creation_input_tokens":7,"output_tokens":11}}),
    ])
}

#[test]
fn claude_code_runs_endos_tools_without_an_account() {
    let m = Machine::new();
    fs::write(m.path().join("work/notes.txt"), "the answer is 42").unwrap();
    let call = "I will look.\n<tool_call name=\"read_file\">\n{\"path\":\"notes.txt\"}\n</tool_call>\nIt says 41.";
    m.program(
        "claude",
        &format!(
            "pwd > $SEEN/cwd; echo \"$@\" > $SEEN/args; cat > $SEEN/input\n\
            if grep -q 'the answer is 42' $SEEN/input; then\n{}\nelse\n{}\nfi",
            claude("It says 42."),
            claude(call)
        ),
    );
    let out = m.endo("claude", &["run", "what is in notes.txt?"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let shown = text(&out.stdout);
    assert!(shown.contains("I will look.") && shown.contains("It says 42."));
    // Neither the call nor the result that the model made up is shown.
    assert!(!shown.contains("tool_call") && !shown.contains("41"));
    let args = m.seen("args");
    assert!(args.contains("--safe-mode") && args.contains("--no-session-persistence"));
    assert!(!args.contains("notes.txt"));
    // It cannot see the project except through Endo's tools.
    assert!(!m.seen("cwd").contains("/work"));
    let ledger = m.seen("spend.jsonl");
    assert_eq!(ledger.lines().count(), 2);
    assert!(ledger.contains("claude-code"));
}

#[test]
fn codex_answers_and_unknown_features_are_not_named() {
    let m = Machine::new();
    m.program(
        "codex",
        &format!(
            "if [ \"$1\" = features ]; then echo 'shell_tool stable true'; exit; fi\n\
            echo \"$@\" > $SEEN/args; cat > /dev/null\n{}",
            lines(&[
                json!({"type":"thread.started"}),
                json!({"type":"item.completed","item":{"type":"agent_message","text":"Hello ∀"}}),
                json!({"type":"turn.completed","usage":{"input_tokens":9,"cached_input_tokens":4,"output_tokens":2}}),
            ])
        ),
    );
    let out = m.endo("codex", &["run", "hi"]);
    assert_eq!(text(&out.stdout), "Hello ∀\n", "{}", text(&out.stderr));
    let args = m.seen("args");
    assert!(args.contains("--disable shell_tool") && !args.contains("unified_exec"));
    assert!(args.contains("-s read-only"));
}

#[test]
fn an_added_agent_uses_endos_tools_and_reports_its_own_failure() {
    let m = Machine::new();
    fs::write(m.path().join("work/notes.txt"), "the answer is 42").unwrap();
    fs::create_dir_all(m.path().join("home/.endo")).unwrap();
    fs::write(
        m.path().join("home/.endo/agents.json"),
        r#"{"mine":{"command":["my-llm","--system","{system}"]},"plain":{"command":["my-llm"]}}"#,
    )
    .unwrap();
    m.program(
        "my-llm",
        "pwd > $SEEN/cwd; cat > $SEEN/input; [ -n \"$2\" ] && cp \"$2\" $SEEN/system\n\
        if grep -q FAIL $SEEN/input; then echo 'model not loaded' >&2; exit 3; fi\n\
        if grep -q 'the answer is 42' $SEEN/input; then printf 'It says \\033[1m42\\033[0m.\\n\\n'; else\n\
        printf 'Looking.\\n<tool_call name=\"read_file\">\\n{\"path\":\"notes.txt\"}\\n</tool_call>\\n'; fi",
    );
    for agent in ["mine", "plain"] {
        let out = m.endo(agent, &["run", "what is in notes.txt?"]);
        assert!(out.status.success(), "{}", text(&out.stderr));
        let shown = text(&out.stdout);
        assert!(
            shown.contains("Looking.") && shown.contains("It says 42."),
            "{shown:?}"
        );
        assert!(!shown.contains("tool_call") && !shown.contains('\u{1b}'));
        assert!(!text(&out.stderr).contains("Gateway"));
        // The instructions arrive once: in the file if the command asks for it, else on stdin.
        assert_eq!(m.seen("input").contains("# Tools"), agent == "plain");
    }
    assert!(m.seen("system").contains("# Tools"));
    assert!(!m.seen("cwd").contains("/work"));
    let err = text(&m.endo("mine", &["run", "FAIL"]).stderr);
    assert!(err.contains("mine: model not loaded"), "{err}");
}

#[test]
fn a_failure_says_what_to_do() {
    let m = Machine::new();
    let out = m.endo("claude", &["run", "hi"]);
    assert!(!out.status.success());
    let err = text(&out.stderr);
    assert!(
        err.contains("Claude Code is not installed") && err.contains("endo setup"),
        "{err}"
    );
    m.program("codex", "echo 'Not logged in' >&2; exit 1");
    let err = text(&m.endo("codex", &["run", "hi"]).stderr);
    assert!(
        err.contains("Not logged in") && err.contains("codex login"),
        "{err}"
    );
    let err = text(&m.endo("gpt", &["run", "hi"]).stderr);
    assert!(
        err.contains("ENDO_INFERENCE is functorial, claude, codex or a name"),
        "{err}"
    );
}

#[test]
fn local_lean_reports_verdicts_and_running_out_of_memory() {
    let m = Machine::new();
    let home = m.path().join("home/.endo");
    let dir = home.join("lean/v4.35.0-56a005855ea1");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(".ready"), "").unwrap();
    let bin = home.join("elan/toolchains/leanprover--lean4---v4.35.0/bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("lean"), "").unwrap();
    // Stands for Nix, elan and Lake: the last argument is the file to check.
    m.program(
        "nix",
        r#"for f; do :; done
if grep -q HUGE "$f"; then
  echo "uncaught exception: excessive memory consumption detected at 'interpreter'" >&2; exit 134
elif grep -q WRONG "$f"; then
  echo '{"severity":"error","data":"type mismatch","pos":{"line":2,"column":4}}'; exit 1
fi
echo '{"severity":"information","data":"fine","pos":{"line":2,"column":0}}'"#,
    );
    let lean = |code| m.endo("claude", &["lean", code]);
    let good = lean("#check 1");
    assert!(good.status.success(), "{}", text(&good.stderr));
    assert_eq!(text(&good.stdout), "1:0: info: fine\n");
    let wrong = text(&lean("WRONG").stderr);
    assert!(
        wrong.contains("Lean failed") && wrong.contains("1:4: error: type mismatch"),
        "{wrong}"
    );
    let huge = text(&lean("HUGE").stderr);
    assert!(huge.contains("more memory than this computer"), "{huge}");
    assert!(
        huge.contains("no verdict") && huge.contains("endo auth login"),
        "{huge}"
    );
    assert!(!huge.contains("Lean failed"));
}

/// Stands for Nix and every program it runs: Git, elan, Lake, and Lean with the REPL program.
const TOOLS: &str = r#"while [ $# -gt 0 ]; do
  case "$1" in build) exit 0;; --command) shift; break;; esac
  shift
done
case "$*" in
  *"lean --run"*)
    while [ "$1" != --run ]; do shift; done
    mark="$3"; shift 3; modules="$*"; n=0
    echo "printed while importing"
    echo "$mark{\"env\":0}"
    while read -r line; do
      case "$line" in
        *HUGE*) echo "excessive memory consumption detected" >&2; exit 134;;
        *SLOW*) : > slow; sleep 60;;
        *WRONG*) echo "$mark{\"failed\":true,\"end\":\"done\",\"messages\":[]}"; continue;;
      esac
      on="${line##*\"env\":}"; n=$((n+1))
      echo "$mark{\"env\":$n,\"failed\":false,\"messages\":[{\"severity\":\"info\",\"text\":\"$modules on ${on%\}}\"}]}"
    done;;
  "sh -c"*) mkdir -p src; echo "$5 $6" >> src/fetched; : > src/lakefile.toml
    echo leanprover/lean4:v4.30.0 > src/lean-toolchain;;
  "lake build"*)
    echo "[1/2] Built A"
    case "$*" in *Slow*) sleep 60;; *Bad*) echo "error: no such target"; exit 1;; esac
    mkdir -p .lake/build/lib/lean/Cli; : > .lake/build/lib/lean/Cli.olean; : > .lake/build/lib/lean/Cli/B.olean;;
esac"#;

fn with_lean() -> Machine {
    let m = Machine::new();
    let home = m.path().join("home/.endo");
    let dir = home.join("lean/v4.35.0-56a005855ea1");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(".ready"), "").unwrap();
    let bin = home.join("elan/toolchains/leanprover--lean4---v4.35.0/bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("lean"), "").unwrap();
    m.program("nix", TOOLS);
    m
}

#[test]
fn a_local_repl_keeps_environments_and_survives_losing_lean() {
    let m = with_lean();
    let input = "def a := 1\ndef b := 2\nWRONG\n#eval b\n:env\nHUGE\n#eval a\n:env nope\n";
    let o = m.endo_reading("claude", &["lean", "repl"], input);
    let (out, err) = (text(&o.stdout), text(&o.stderr));
    assert_eq!(o.status.code(), Some(1), "{out}{err}");
    let said: Vec<_> = out
        .lines()
        .filter(|l| !l.starts_with("ok") && !l.starts_with("failed"))
        .map(|l| l.trim_start_matches("info: "))
        .collect();
    // Each input runs where the last good one left off, also in the process that replaces the first.
    assert_eq!(said[..3], ["Mathlib on 0", "Mathlib on 1", "Mathlib on 2"]);
    assert!(
        said[3].starts_with("local-v4.35.0-56a005855ea1 · 3 inputs"),
        "{out}"
    );
    assert!(
        out.contains("more memory than this computer") && out.contains("ended: memory"),
        "{out}"
    );
    assert!(out.contains("Mathlib on 3"), "{out}");
    assert!(err.contains("ran 3 earlier inputs again"), "{err}");
    assert!(
        err.contains("nope is not an environment on this computer"),
        "{err}"
    );
}

#[test]
fn ctrl_c_stops_a_local_input_and_the_repl_goes_on() {
    let m = with_lean();
    let seen = m.path().join("work/slow");
    let child = m
        .command("claude", &["lean", "repl"], "def a := 1\nSLOW\n#eval a\n")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    for _ in 0..200 {
        if seen.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    // SAFETY: the child has not been waited for, so the process ID is still its own.
    unsafe { libc::kill(child.id() as i32, libc::SIGINT) };
    let o = child.wait_with_output().unwrap();
    let (out, err) = (text(&o.stdout), text(&o.stderr));
    assert!(err.contains("cancelled"), "{out}{err}");
    assert!(err.contains("ran 1 earlier input again"), "{err}");
    assert!(out.contains("Mathlib on 1"), "{out}");
}

#[test]
fn local_builds_start_finish_fail_stop_and_open_a_repl() {
    let m = with_lean();
    let lean = |args: &[&str]| m.endo("claude", &[&["lean", "build"], args].concat());
    assert_eq!(text(&lean(&["list"]).stdout), "No builds.\n");
    let rev = "0123456789abcdef0123456789abcdef01234567";
    let url = "https://example.com/a/cli";
    let start = |more: &[&str]| lean(&[&[url, "--rev", rev], more].concat());
    let id = |o: &Output| {
        let out = text(&o.stdout);
        let first = out.lines().next().unwrap_or_default();
        first.trim_start_matches("build").trim().to_owned()
    };

    let o = start(&["--watch"]);
    let (out, err) = (text(&o.stdout), text(&o.stderr));
    assert!(o.status.success(), "{out}{err}");
    assert!(err.contains("runs with your permissions"), "{err}");
    let good = id(&o);
    let key = format!("local-{good}");
    assert!(
        out.contains(&format!("endo lean repl --env {key}")) && out.contains("v4.30.0"),
        "{out}"
    );
    let o = m.endo_reading("claude", &["lean", "repl", "--env", &key], "#eval 1\n");
    assert!(
        text(&o.stdout).contains("Cli on 0"),
        "{}{}",
        text(&o.stdout),
        text(&o.stderr)
    );
    assert!(text(&lean(&["log", &good]).stdout).contains("[1/2] Built A"));
    // The same build is already there.
    assert!(text(&start(&[]).stdout).contains("state     ok"));
    let fetched = m
        .path()
        .join(format!("home/.endo/builds/{good}/src/fetched"));
    assert_eq!(
        fs::read_to_string(fetched).unwrap(),
        format!("{url} {rev}\n")
    );

    let o = start(&["--target", "Bad", "--watch"]);
    assert_eq!(o.status.code(), Some(1));
    let out = text(&o.stdout);
    assert!(
        out.contains("Lake could not build") && out.contains("error: no such target"),
        "{out}"
    );

    let slow = id(&start(&["--target", "Slow"]));
    let status = || text(&lean(&["status", &slow]).stdout);
    for _ in 0..100 {
        if status().contains("1/2") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(status().contains("running · build"), "{}", status());
    let o = lean(&["cancel", &slow]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(status().contains("canceled"), "{}", status());
    assert!(text(&lean(&["cancel", &slow]).stderr).contains("is not running"));

    assert_eq!(text(&lean(&["list"]).stdout).lines().count(), 3);
    assert!(text(&start(&["--size", "xlarge"]).stderr).contains("on Functorial"));
    assert!(text(&lean(&["status", "b3f9"]).stderr).contains("no build b3f9 on this computer"));
    assert!(text(&lean(&["run", &good]).stderr).contains("starts this itself"));
}
