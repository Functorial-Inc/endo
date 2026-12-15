//! `endo lean repl` and `endo lean build` against a loopback gateway that plays the Lean service:
//! sessions whose environments are sets of names, and a build service with scripted answers.
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::Router;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Output, Stdio};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use tokio::process::Command;

const DEFAULT_ENV: &str = "v4.35.0-56a005855ea1";
const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

#[derive(Default)]
struct Session {
    key: String,
    lost: bool,
}

#[derive(Default)]
struct Lean {
    sessions: HashMap<String, Session>,
    /// Every environment any session made: the names defined in it.
    envs: Vec<Vec<String>>,
    creates: Vec<String>,
    deletes: Vec<String>,
    /// (session, command, env) for every command that reached a session.
    commands: Vec<(String, String, u64)>,
    evicted: bool,
    busy: u32,
    builds_deployed: bool,
    build_polls: u32,
    started: Vec<Value>,
    canceled: Vec<String>,
    slow: u32,
}

fn reply(status: StatusCode, body: Value) -> Response {
    (status, body.to_string()).into_response()
}

fn running() -> Value {
    json!({"build":"brun","git":"https://github.com/AxiomMath/CFSG","rev":SHA,"targets":["CFSG"],
        "size":"xlarge","state":"running","phase":"build","progress":{"done":1234,"total":61000},
        "created_at":1765756800,"started_at":1765756900,"finished_at":null,"seconds":5321,
        "toolchain":"v4.36.0","message":"building CFSG.Sylow","log_tail":"",
        "cost":{"usd":12.71,"usd_per_hour":8.568,"node":"c7i.48xlarge","vcpu":192,"volume_gb":1000,"projected_usd":240.0}})
}

fn finished_ok() -> Value {
    json!({"build":"bok","git":"https://github.com/AxiomMath/CFSG","rev":SHA,"targets":[],
        "size":"small","state":"ok","phase":"seal","progress":{"done":61000,"total":61000},
        "started_at":1765756900,"finished_at":1765760500,"seconds":3600,"toolchain":"v4.36.0",
        "env_key":"cfsg-0123456789ab","message":"done"})
}

impl Lean {
    fn session_env(&mut self) -> u64 {
        self.envs.push(Vec::new());
        (self.envs.len() - 1) as u64
    }

    fn respond(&mut self, method: Method, uri: Uri, headers: HeaderMap, body: String) -> Response {
        assert_eq!(headers["authorization"], "Bearer tok");
        let req: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        let path = uri.path().to_owned();
        let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
        match (method.as_str(), parts.as_slice()) {
            ("POST", ["lean", "v1", "sessions"]) => {
                let key = req["env"].as_str().unwrap().to_owned();
                if key == "nope" {
                    return reply(
                        StatusCode::BAD_REQUEST,
                        json!({"error":{"code":"bad_request","message":"no environment nope"}}),
                    );
                }
                self.creates.push(key.clone());
                let id = format!("s{}", self.creates.len());
                let env = self.session_env();
                self.sessions
                    .insert(id.clone(), Session { key, lost: false });
                reply(
                    StatusCode::OK,
                    json!({"session":id,"env_key":"k","env":env,"restored":false}),
                )
            }
            ("DELETE", ["lean", "v1", "sessions", id]) => {
                self.deletes.push(id.to_string());
                self.sessions.remove(*id);
                StatusCode::NO_CONTENT.into_response()
            }
            ("POST", ["lean", "v1", "sessions", id, "commands"]) => {
                let id = id.to_string();
                let cmd = req["cmd"].as_str().unwrap().to_owned();
                let env = req["env"].as_u64().unwrap();
                self.commands.push((id.clone(), cmd.clone(), env));
                if cmd.contains("-- busy") && self.busy == 0 {
                    self.busy += 1;
                    return (
                        StatusCode::SERVICE_UNAVAILABLE,
                        [("retry-after", "0")],
                        json!({"error":{"code":"lean_busy","message":"busy"}}).to_string(),
                    )
                        .into_response();
                }
                let Some(s) = self.sessions.get_mut(&id) else {
                    return reply(
                        StatusCode::NOT_FOUND,
                        json!({"error":{"code":"session_not_found"}}),
                    );
                };
                if s.lost || (cmd.contains("-- evict") && !self.evicted) {
                    self.evicted = true;
                    s.lost = true;
                    return reply(
                        StatusCode::GONE,
                        json!({"error":{"code":"session_lost","message":"gone","reason":"evicted"}}),
                    );
                }
                assert!(!s.key.is_empty());
                let names = self.envs[env as usize].clone();
                let word = cmd.split_whitespace().nth(1).unwrap_or("").to_owned();
                let (failed, messages, sorries, next) = if cmd.starts_with("def ") {
                    let mut n = names.clone();
                    n.push(word);
                    (false, json!([]), json!([]), Some(n))
                } else if cmd.starts_with("#eval") && names.contains(&word) {
                    (
                        false,
                        json!([{"line":1,"col":0,"severity":"info","text":format!("{word} : Nat")}]),
                        json!([]),
                        Some(names),
                    )
                } else if cmd.starts_with("example") {
                    (
                        false,
                        json!([{"line":1,"col":8,"severity":"warning","text":"declaration uses 'sorry'"}]),
                        json!([{"line":1,"col":20,"goal":"x : ℕ\n⊢ x = 2"}]),
                        Some(names),
                    )
                } else {
                    (
                        true,
                        json!([{"line":1,"col":6,"severity":"error","text":format!("unknown identifier '{word}'\u{1b}[31m")}]),
                        json!([]),
                        None,
                    )
                };
                let env = next.map(|n| {
                    self.envs.push(n);
                    self.envs.len() - 1
                });
                reply(
                    StatusCode::OK,
                    json!({"env":env,"messages":messages,"sorries":sorries,"failed":failed,
                        "end":"done","cpu_ms":3,"ms":7,"request_id":"r","env_key":"k"}),
                )
            }
            ("POST", ["lean", "v1", "eval"]) => {
                self.commands
                    .push(("eval".into(), req["code"].as_str().unwrap().into(), 0));
                assert_eq!(req["env"], DEFAULT_ENV);
                reply(
                    StatusCode::OK,
                    json!({"failed":false,"end":"done","messages":[{"line":1,"col":0,"severity":"info","text":"2"}]}),
                )
            }
            (_, ["lean", "v1", "builds", ..]) if !self.builds_deployed => {
                reply(StatusCode::NOT_FOUND, json!({"error":"not found"}))
            }
            ("POST", ["lean", "v1", "builds"]) => {
                self.started.push(req);
                reply(StatusCode::OK, running())
            }
            ("GET", ["lean", "v1", "builds"]) => {
                let mut free = finished_ok();
                free.as_object_mut().unwrap().remove("cost");
                reply(StatusCode::OK, json!({"builds":[running(), free]}))
            }
            ("GET", ["lean", "v1", "builds", "bok"]) => reply(StatusCode::OK, finished_ok()),
            ("GET", ["lean", "v1", "builds", "brun"]) => reply(StatusCode::OK, running()),
            ("GET", ["lean", "v1", "builds", "bwatch"]) => {
                self.build_polls += 1;
                let mut v = match self.build_polls {
                    1 => running(),
                    2 => {
                        let mut v = running();
                        v["seconds"] = json!(5400);
                        v
                    }
                    3 => {
                        let mut v = running();
                        v["progress"]["done"] = json!(60000);
                        v
                    }
                    _ => finished_ok(),
                };
                v["build"] = json!("bwatch");
                reply(StatusCode::OK, v)
            }
            ("GET", ["lean", "v1", "builds", "brun", "log"]) => {
                assert_eq!(uri.query(), Some("tail=262144"));
                reply(
                    StatusCode::OK,
                    json!({"build":"brun","log":"::phase build\n[1234/61000] Building CFSG.Sylow\u{1b}[2J\n"}),
                )
            }
            ("DELETE", ["lean", "v1", "builds", id]) => {
                self.canceled.push(id.to_string());
                StatusCode::NO_CONTENT.into_response()
            }
            ("GET", ["lean", "v1", "builds", _]) => reply(
                StatusCode::NOT_FOUND,
                json!({"error":{"code":"build_not_found","message":"no such build"}}),
            ),
            _ => panic!("unexpected {method} {uri}"),
        }
    }
}

struct Gateway {
    base: String,
    state: Arc<Mutex<Lean>>,
    dir: tempfile::TempDir,
}

async fn gateway() -> Gateway {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let state = Arc::new(Mutex::new(Lean::default()));
    let server = state.clone();
    let app = Router::new().fallback(
        move |method: Method, uri: Uri, headers: HeaderMap, body: String| {
            let server = server.clone();
            async move {
                // A command that runs for longer than anyone waits, to be stopped with Ctrl-C.
                if body.contains("-- slow") {
                    server.lock().unwrap().slow += 1;
                    tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                }
                server.lock().unwrap().respond(method, uri, headers, body)
            }
        },
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let dir = tempfile::tempdir().unwrap();
    let auth = dir.path().join("auth");
    std::fs::create_dir(&auth).unwrap();
    std::fs::set_permissions(&auth, std::fs::Permissions::from_mode(0o700)).unwrap();
    let creds = auth.join("creds.json");
    let entry = json!({"entries":{&base:{"access_token":"tok","refresh_token":"ref",
        "expires_at":4102444800i64,"email":"ada@example.com"}}});
    std::fs::write(&creds, entry.to_string()).unwrap();
    std::fs::set_permissions(&creds, std::fs::Permissions::from_mode(0o600)).unwrap();
    Gateway { base, state, dir }
}

impl Gateway {
    fn path(&self) -> &Path {
        self.dir.path()
    }

    async fn endo(&self, args: &[&str], stdin: &str) -> Output {
        let mut child = self.spawn(args);
        let mut input = child.stdin.take().unwrap();
        input.write_all(stdin.as_bytes()).await.unwrap();
        drop(input);
        finish(child).await
    }

    fn spawn(&self, args: &[&str]) -> tokio::process::Child {
        Command::new(env!("CARGO_BIN_EXE_endo"))
            .current_dir(self.path())
            .args(args)
            .env("HOME", self.path())
            .env("FUNCTORIAL_ID_URL", &self.base)
            .env("ENDO_CREDENTIALS_FILE", self.path().join("auth/creds.json"))
            .env("ENDO_BUILD_POLL_S", "0")
            .env_remove("LEAN_ENV")
            .env_remove("NO_COLOR")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap()
    }

    /// Wait until the gateway has seen `what`.
    async fn until(&self, what: impl Fn(&Lean) -> bool) {
        for _ in 0..200 {
            if what(&self.state.lock().unwrap()) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        panic!("the gateway never saw it");
    }
}

async fn finish(child: tokio::process::Child) -> Output {
    tokio::time::timeout(std::time::Duration::from_secs(60), child.wait_with_output())
        .await
        .expect("endo finished")
        .unwrap()
}

fn interrupt(child: &tokio::process::Child) {
    unsafe { libc::kill(child.id().unwrap() as i32, libc::SIGINT) };
}

fn text(o: &Output) -> (String, String) {
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn each_input_runs_where_the_last_good_one_left_off() {
    let g = gateway().await;
    std::fs::write(g.path().join("Extra.lean"), "def c := 3").unwrap();
    let input = "def a := 2\n#eval a\n#eval missing\nexample : x = 2 := sorry\ndef b := a -- evict\n#eval b -- busy\n#eval a\n:env\n:load Extra.lean\n#eval c\n:reset\n#eval a\n:env\n:env cfsg-0123456789ab\n#eval a\n:env nope\ndef long := \\\n  1\n:q\n#eval never\n";
    let o = g.endo(&["lean", "repl"], input).await;
    let (out, err) = text(&o);
    // Some input failed, so a pipe hears it.
    assert_eq!(o.status.code(), Some(1), "{out}\n{err}");
    // No prompts and no colours on a pipe.
    assert!(
        !out.contains("lean>") && !out.contains('\u{1b}') && !err.contains('\u{1b}'),
        "{out}{err}"
    );
    let lines: Vec<&str> = out.lines().collect();
    let status = |l: &str| l.starts_with("ok · ") || l.starts_with("failed · ");
    let shown: Vec<String> = lines
        .iter()
        .map(|l| {
            if status(l) {
                l.split(" · ").next().unwrap().to_owned() + " ·"
            } else {
                l.to_string()
            }
        })
        .collect();
    assert_eq!(
        shown,
        [
            "ok ·",
            "1:0: info: a : Nat",
            "ok ·",
            "1:6: error: unknown identifier 'missing'[31m",
            "failed ·",
            "1:8: warning: declaration uses 'sorry'",
            "1:20: sorry",
            "  x : ℕ",
            "  ⊢ x = 2",
            "ok ·",
            "ok ·",
            "1:0: info: b : Nat",
            "ok ·",
            "1:0: info: a : Nat",
            "ok ·",
            &format!("{DEFAULT_ENV} · 6 inputs since the base"),
            "ok ·",
            "1:0: info: c : Nat",
            "ok ·",
            &format!("Back to the base environment of {DEFAULT_ENV}."),
            "1:6: error: unknown identifier 'a'[31m",
            "failed ·",
            &format!("{DEFAULT_ENV} · 0 inputs since the base"),
            "Now on cfsg-0123456789ab, from its base environment.",
            "1:6: error: unknown identifier 'a'[31m",
            "failed ·",
            "ok ·",
        ]
        .map(String::from),
        "{out}\n{err}"
    );
    assert!(
        lines
            .iter()
            .all(|l| !status(l) || l.contains(" s · Lean 7 ms")),
        "{out}"
    );
    assert!(err.contains("The Lean session was lost (evicted). endo opened a new one and ran 3 earlier inputs again."), "{err}");
    assert!(err.contains("no environment nope"), "{err}");

    let s = g.state.lock().unwrap();
    // The first session, the one that replaced it, and the one on the build's key.
    assert_eq!(s.creates, [DEFAULT_ENV, DEFAULT_ENV, "cfsg-0123456789ab"]);
    // The lost one when it was replaced, the second on :env, and the last on :q.
    assert_eq!(s.deletes, ["s1", "s2", "s3"]);
    let cmds: Vec<(&str, &str, u64)> = s
        .commands
        .iter()
        .map(|(id, c, e)| (id.as_str(), c.as_str(), *e))
        .collect();
    // Every input that succeeds leaves a new environment, as Lean's do: 0 is s1's base, and 4
    // the base of s2, the session that replaced it.
    assert_eq!(
        cmds,
        [
            ("s1", "def a := 2", 0),
            ("s1", "#eval a", 1),
            // A failed input leaves the environment as it was.
            ("s1", "#eval missing", 2),
            ("s1", "example : x = 2 := sorry", 2),
            ("s1", "def b := a -- evict", 3),
            // Restored: the new session runs the inputs that succeeded, then the one that was lost.
            ("s2", "def a := 2", 4),
            ("s2", "#eval a", 5),
            ("s2", "example : x = 2 := sorry", 6),
            ("s2", "def b := a -- evict", 7),
            // Busy once, then asked again.
            ("s2", "#eval b -- busy", 8),
            ("s2", "#eval b -- busy", 8),
            ("s2", "#eval a", 9),
            ("s2", "def c := 3", 10),
            ("s2", "#eval c", 11),
            // :reset goes back to the base.
            ("s2", "#eval a", 4),
            ("s3", "#eval a", 13),
            ("s3", "def long := \n  1", 13),
        ],
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pipe_that_passes_exits_zero_and_closes_its_session_at_eof() {
    let g = gateway().await;
    let o = g
        .endo(
            &["lean", "repl", "--env", "cfsg-0123456789ab"],
            "def x := 2\n#eval x\n:help\n",
        )
        .await;
    let (out, err) = text(&o);
    assert!(o.status.success(), "{out}\n{err}");
    assert!(
        out.contains("\n  :reset       back to the base environment\n"),
        "{out}"
    );
    assert!(out.contains("1:0: info: x : Nat"), "{out}");
    let s = g.state.lock().unwrap();
    assert_eq!(s.creates, ["cfsg-0123456789ab"]);
    assert_eq!(s.deletes, ["s1"]);
    assert_eq!(s.commands[1].2, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn ctrl_c_stops_the_running_input_and_the_repl_goes_on() {
    let g = gateway().await;
    let mut child = g.spawn(&["lean", "repl"]);
    let mut input = child.stdin.take().unwrap();
    input
        .write_all(b"def a := 1\n#eval a -- slow\n#eval a\n")
        .await
        .unwrap();
    g.until(|s| s.slow == 1).await;
    interrupt(&child);
    // The input after the stopped one runs. Once its answer is out, the REPL waits at its prompt.
    let mut out = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
    let mut seen = Vec::new();
    while let Some(l) = out.next_line().await.unwrap() {
        let done = l.starts_with("ok · ") && seen.iter().any(|s: &String| s.contains("a : Nat"));
        seen.push(l);
        if done {
            break;
        }
    }
    // Ctrl-C at the prompt of a pipe ends the REPL, and its session with it.
    interrupt(&child);
    let o = finish(child).await;
    drop(input);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(130), "{seen:?}\n{err}");
    assert!(err.contains("cancelled"), "{err}");
    assert_eq!(seen[1], "1:0: info: a : Nat", "{seen:?}");
    let s = g.state.lock().unwrap();
    assert_eq!(s.deletes, ["s1"]);
    assert_eq!(
        s.commands.last().unwrap().2,
        1,
        "the cancelled input left nothing"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_the_service_refuses_is_said_at_once() {
    let g = gateway().await;
    let o = g
        .endo(&["lean", "repl", "--env", "nope"], "#eval 1\n")
        .await;
    let (_, err) = text(&o);
    assert_eq!(o.status.code(), Some(1));
    assert!(err.contains("no environment nope"), "{err}");
    assert!(g.state.lock().unwrap().commands.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_one_shot_check_is_unchanged() {
    let g = gateway().await;
    let o = g.endo(&["lean", "#eval 1 + 1"], "").await;
    assert_eq!(text(&o).0, "1:0: info: 2\n");
    let o = g.endo(&["lean"], "#eval 2\n").await;
    assert_eq!(text(&o).0, "1:0: info: 2\n");
    let s = g.state.lock().unwrap();
    let codes: Vec<&str> = s.commands.iter().map(|c| c.1.as_str()).collect();
    assert_eq!(codes, ["#eval 1 + 1", "#eval 2\n"]);
    assert!(s.creates.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn builds_start_show_list_log_and_cancel() {
    let g = gateway().await;
    g.state.lock().unwrap().builds_deployed = true;

    let o = g
        .endo(
            &[
                "lean",
                "build",
                "https://github.com/AxiomMath/CFSG",
                "--rev",
                SHA,
                "--target",
                "CFSG",
                "--size",
                "xlarge",
            ],
            "",
        )
        .await;
    let (out, err) = text(&o);
    assert!(o.status.success(), "{out}\n{err}");
    assert_eq!(
        out,
        "build     brun\nstate     running · build\nsource    https://github.com/AxiomMath/CFSG @ 0123456789ab (v4.36.0, xlarge)\ntargets   CFSG\nprogress  1234/61000 (2.0%) modules\nelapsed   1h 28m 41s\nmessage   building CFSG.Sylow\ncost      $12.71 so far · $8.57/h · on c7i.48xlarge (192 vCPU, 1000 GB) · projected $240.00\n"
    );
    assert!(err.contains("endo lean build status brun --watch"), "{err}");
    assert_eq!(
        g.state.lock().unwrap().started,
        [
            json!({"git":"https://github.com/AxiomMath/CFSG","rev":SHA,"targets":["CFSG"],"size":"xlarge"})
        ]
    );

    // A finished build without cost: no cost block, and the line that opens a REPL on it.
    let o = g.endo(&["lean", "build", "status", "bok"], "").await;
    let (out, _) = text(&o);
    assert!(o.status.success());
    assert!(!out.contains("cost"), "{out}");
    assert!(out.contains("state     ok\n"), "{out}");
    assert!(
        out.ends_with(
            "env       cfsg-0123456789ab\n          endo lean repl --env cfsg-0123456789ab\n"
        ),
        "{out}"
    );

    let o = g.endo(&["lean", "build", "list"], "").await;
    let (out, _) = text(&o);
    assert_eq!(
        out,
        "brun  https://github.com/AxiomMath/CFSG @ 0123456789ab  running · build · 1234/61000 (2.0%) · 1h 28m 41s · building CFSG.Sylow · $12.71\nbok  https://github.com/AxiomMath/CFSG @ 0123456789ab  ok · 61000/61000 (100.0%) · 1h 00m 00s · env cfsg-0123456789ab\n"
    );

    let o = g.endo(&["lean", "build", "log", "brun"], "").await;
    assert_eq!(
        text(&o).0,
        "::phase build\n[1234/61000] Building CFSG.Sylow[2J\n"
    );

    let o = g.endo(&["lean", "build", "cancel", "brun"], "").await;
    assert!(o.status.success());
    assert!(text(&o).0.starts_with("Stopped build brun."));
    assert_eq!(g.state.lock().unwrap().canceled, ["brun"]);

    let o = g.endo(&["lean", "build", "status", "bgone"], "").await;
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(text(&o).1, "error: No such build, or not one of yours.\n");

    let o = g.endo(&["lean", "build", "status", "../x"], "").await;
    assert_eq!(o.status.code(), Some(1));
    assert!(text(&o).1.contains("not a build id"));
}

#[tokio::test(flavor = "multi_thread")]
async fn watching_prints_changes_until_the_build_ends() {
    let g = gateway().await;
    g.state.lock().unwrap().builds_deployed = true;
    let o = g
        .endo(&["lean", "build", "status", "bwatch", "--watch"], "")
        .await;
    let (out, err) = text(&o);
    assert!(o.status.success(), "{out}\n{err}");
    // The first poll is the status itself; the second only took longer, so it prints nothing.
    let changes: Vec<&str> = out
        .lines()
        .filter(|l| l.starts_with("running") || l.starts_with("ok"))
        .collect();
    assert_eq!(
        changes,
        [
            "running · build · 60000/61000 (98.4%) · 1h 28m 41s · building CFSG.Sylow · $12.71",
            "ok · 61000/61000 (100.0%) · 1h 00m 00s · env cfsg-0123456789ab",
        ],
        "{out}"
    );
    assert!(
        out.ends_with("endo lean repl --env cfsg-0123456789ab\n"),
        "{out}"
    );
    assert_eq!(g.state.lock().unwrap().build_polls, 4);
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_build_service_one_sentence_says_so() {
    let g = gateway().await;
    for args in [
        &["lean", "build", "list"][..],
        &["lean", "build", "status", "b1"],
        &["lean", "build", "cancel", "b1"],
        &[
            "lean",
            "build",
            "https://github.com/AxiomMath/CFSG",
            "--rev",
            SHA,
        ],
    ] {
        let o = g.endo(args, "").await;
        assert_eq!(o.status.code(), Some(1));
        assert_eq!(
            text(&o),
            (
                String::new(),
                format!(
                    "error: This Functorial id ({}) has no build service yet.\n",
                    g.base
                )
            ),
            "{args:?}"
        );
    }
}
