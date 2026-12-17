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
        Command::new(env!("CARGO_BIN_EXE_endo"))
            .args(args)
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
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap()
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
