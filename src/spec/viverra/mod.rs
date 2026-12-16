// @arch module core: Keep candidate claims, reduced C evidence and reviewer decisions separate from Lean
use super::*;
use crate::toolchain::{self, hash, Tools};
use std::{collections::BTreeMap, fs, time::Instant};
mod generation;
mod model;
mod verify;
use model::Program;
use verify::{Results, Verdict, Worker};

pub(super) const BUBBLE: &str = include_str!("../../../benchmarks/viverra/tasks/bubblesort.md");
const SOURCE: &str = include_str!("../../../benchmarks/viverra/bubblesort.c");
const FIXTURE: &str = include_str!("../../../benchmarks/viverra/fixture.json");
const SCOPE:&str="Reduced C model only · main · symbolic int tokens or failed reads · output ignored · no transfer to P0";
#[derive(clap::Args)]
pub struct Options {
    /// Appendix A task, all, or control
    #[arg(default_value = "bubblesort")]
    task: String,
    /// Generate from D using Ergo instead of the frozen input
    #[arg(long)]
    live: bool,
    #[arg(long,default_value_t=5,value_parser=clap::value_parser!(u32).range(1..=100))]
    k: u32,
    /// Save the review to this matching spec, or create it if absent
    #[arg(long, conflicts_with = "replay")]
    spec: Option<PathBuf>,
    /// Replay a saved run offline
    #[arg(long)]
    replay: Option<String>,
    /// Include the query and target traces for this assertion number
    #[arg(long, requires = "replay")]
    inspect: Option<usize>,
}
pub(super) fn enabled() -> bool {
    std::env::var("ENDO_VIVERRA").as_deref() == Ok("1")
}
#[derive(Serialize, Deserialize, Debug)]
struct Plan {
    properties: Vec<String>,
    checks: Vec<(usize, String)>,
    limits: BTreeMap<String, u32>,
    links: Vec<(usize, Vec<usize>, String)>,
}
fn control(reduce: bool) -> (String, Plan) {
    (
        include_str!("../../../benchmarks/viverra/control.c").into(),
        Plan {
            properties: vec!["Validated n is at most five".into()],
            checks: vec![(6, "n <= 5".into())],
            limits: if reduce {
                BTreeMap::from([("CAP".into(), 5)])
            } else {
                BTreeMap::new()
            },
            links: vec![(1, vec![1], "exact".into())],
        },
    )
}
fn verify_links(plan: &Plan) -> Result<()> {
    for (id, props, rel) in &plan.links {
        ensure!(
            (1..=plan.checks.len()).contains(id)
                && props
                    .iter()
                    .all(|i| (1..=plan.properties.len()).contains(i))
                && matches!(rel.as_str(), "exact" | "partial" | "unrelated"),
            "invalid link"
        );
    }
    Ok(())
}
fn report(id: &str, k: u32, p: &Program, r: &Results, plan: &Plan) -> String {
    let mut out = format!("Run {id} · {SCOPE} · k={k}\n");
    for (i, prop) in plan.properties.iter().enumerate() {
        let links: Vec<_> = plan
            .links
            .iter()
            .filter(|(_, ps, _)| ps.contains(&(i + 1)))
            .map(|(a, _, rel)| format!("a{a} {rel}"))
            .collect();
        out += &format!(
            "p{} {prop} · {}\n",
            i + 1,
            if links.is_empty() {
                "UNCOVERED".into()
            } else {
                links.join(", ")
            }
        );
    }
    for &a in &p.order {
        let s = &p.sites[a - 1];
        let last = r.attempts[&a].last().unwrap();
        let status = if r.visible(a) {
            if last.assume.is_empty() {
                format!("FACT[k={k}]")
            } else {
                let roots = r.roots[&a]
                    .iter()
                    .map(|n| format!("a{n} ({:?})", r.attempts[n].last().unwrap().verdict))
                    .collect::<Vec<_>>();
                format!(
                    "FACT[k={k}, conditional] assuming {:?} · {}",
                    last.assume,
                    if roots.is_empty() {
                        "all dependencies discharged".into()
                    } else {
                        roots.join(", ")
                    }
                )
            }
        } else if last.verdict == Verdict::Verified {
            format!(
                "reachability unconfirmed or unreachable {:?}",
                r.cover.get(&a)
            )
        } else {
            format!("{:?}", last.verdict)
        };
        out += &format!(
            "a{a} {} L{} · {status} · {}\n",
            s.function, s.line, s.predicate
        );
    }
    out
}
fn diff(a: &str, b: &str) -> String {
    similar::TextDiff::from_lines(a, b)
        .unified_diff()
        .to_string()
}

// @arch node: Preserve frozen source, run all checks and publish an inspectable bounded review
// @arch io worktree: Writes immutable run artifacts in .endo/viverra
pub(super) async fn start(
    task: &str,
    profile: &str,
    k: u32,
    log: impl Fn(String),
) -> Result<Value> {
    ensure!(enabled(), "enable with ENDO_VIVERRA=1");
    ensure!(!task.trim().is_empty(), "enter a task first");
    let start = Instant::now();
    let id = format!(
        "{:032x}",
        (getrandom::u64().map_err(|e| anyhow::anyhow!("{e}"))? as u128) << 64
            | getrandom::u64().map_err(|e| anyhow::anyhow!("{e}"))? as u128
    );
    let dir = Path::new(".endo/viverra").join(&id);
    if profile == "fixture" {
        ensure!(
            task == BUBBLE && k == 5,
            "fixture requires Bubble Sort at k=5; use --live for generation"
        )
    }
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir.parent().unwrap())?;
    fs::DirBuilder::new().mode(0o700).create(&dir)?;
    log(format!("Generate with bounded facts · {id}"));
    fs::write(dir.join("task.md"), task)?;
    let mut summary = json!({"run":id,"profile":profile,"k":k,"scope":SCOPE,"task_hash":hash(task),"state":"incomplete","os":std::env::consts::OS,"arch":std::env::consts::ARCH,"budget":"60s shared per site + 60s cover","solver":"CBMC default only","version":env!("CARGO_PKG_VERSION")});
    write(&dir, "manifest", &summary)?;
    let w = Worker {
        tools: toolchain::prepare().await?,
        work: tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?,
        dir: dir.clone(),
        k,
    };
    summary["compiler"] = json!(w.tools.compiler());
    summary["toolchain"] = w.tools.identity();
    log("Calibrating k and k+1".into());
    w.calibrate().await?;
    let (src, mut plan) = match profile {
        "conditional" => {
            let (src, mut plan) = control(false);
            plan.checks = vec![(6, "n > 2".into()), (6, "n >= 2".into())];
            plan.properties = vec!["n exceeds two".into(), "n is at least two".into()];
            plan.links.push((2, vec![2], "exact".into()));
            (src, plan)
        }
        "control" | "original" => control(profile == "control"),
        "live" => {
            generation::Generator::open()
                .await?
                .generate(task, &w, &log)
                .await?
        }
        _ => {
            ensure!(
                task == BUBBLE && k == 5,
                "fixture requires the exact Appendix A bubblesort task and k=5"
            );
            (SOURCE.to_owned(), serde_json::from_str(FIXTURE)?)
        }
    };
    let mut p = Program::new(src, plan.checks.clone(), plan.limits.clone(), k)?;
    let plus = p.annotated(&p.source);
    let reduced = p.annotated(&p.reduced);
    for (name, src) in [("P0", &p.source), ("Pplus", &plus), ("Pplus_k", &reduced)] {
        fs::write(dir.join(format!("{name}.c")), src)?;
        w.compile(name, src, false).await?;
    }
    let ast = serde_json::from_slice(&w.compile("ast", &p.ast_input(), true).await?)?;
    p.order(&ast)?;
    write(&dir, "program", &p)?;
    let elapsed = Instant::now();
    let r = w.verify(&p, &log).await?;
    summary["verify_ms"] = json!(elapsed.elapsed().as_millis());
    write(&dir, "results", &r)?;
    if profile == "live" {
        match generation::Generator::open()
            .await?
            .mapping(&w, &p, &plan, &log)
            .await
        {
            Ok(links) => plan.links = links,
            Err(e) => {
                summary["mapping_error"] = json!(format!("{e:#}"));
                log("Mapping unavailable · all properties uncovered".into())
            }
        }
    }
    verify_links(&plan)?;
    write(&dir, "plan", &plan)?;
    let text = report(&id, k, &p, &r, &plan);
    summary["cap_uses"] = json!(plan
        .limits
        .keys()
        .map(|name| (
            name,
            p.source
                .lines()
                .enumerate()
                .filter(|(_, l)| l.contains(name))
                .map(|(i, line)| (i + 1, line))
                .collect::<Vec<_>>()
        ))
        .collect::<BTreeMap<_, _>>());
    let v = r.ig.values().filter(|s| s.is_empty()).count();
    let c = r.ig.len() - v;
    let f = r.falsified.len();
    let incomplete = r
        .attempts
        .values()
        .filter(|a| matches!(a.last().unwrap().verdict, Verdict::Incomplete(_)))
        .count();
    let counts = json!({"sites":p.order.len(),"V":v,"C":c,"F":f,"unknown":p.order.len()-v-c-f-incomplete,"incomplete":incomplete,"withheld":r.ig.keys().filter(|a|!r.visible(**a)).count(),"unreachable_functions":p.unreachable});
    let review = json!({"source":p.source,"changes":diff(&plus,&reduced),"annotation":diff(&p.source,&plus),"properties":plan.properties,"links":plan.links,"sites":p.sites,"order":p.order,"results":r,"review":text,"counts":counts,"source_hash":hash(&p.source),"model_hash":hash(&reduced),"elapsed_ms":start.elapsed().as_millis(),"state":if incomplete==0 && summary["mapping_error"].is_null(){"complete"}else{"incomplete"}});
    summary
        .as_object_mut()
        .unwrap()
        .extend(review.as_object().unwrap().clone());
    let mut stages = BTreeMap::new();
    for file in fs::read_dir(&dir)? {
        let file = file?;
        if let Some(name) = file
            .file_name()
            .to_string_lossy()
            .strip_suffix("-response.json")
        {
            let info: Value = serde_json::from_slice(&fs::read(file.path())?)?;
            stages.insert(
                name.to_owned(),
                json!({"ms":info["ms"],"cached":info["cached"],"request":info["key"]}),
            );
        }
    }
    summary["generation"] = json!({"model":if profile=="live"{MODEL}else{"none"},"stages":stages});
    summary["unmapped_properties"] = json!((1..=plan.properties.len())
        .filter(|i| !plan.links.iter().any(|(_, ps, _)| ps.contains(i)))
        .collect::<Vec<_>>());
    summary["unmatched_assertions"] = json!(p
        .order
        .iter()
        .filter(|i| !plan
            .links
            .iter()
            .any(|(id, ps, _)| id == *i && !ps.is_empty()))
        .collect::<Vec<_>>());
    summary["mapping_review"] = json!("pending");
    summary["limits"] = json!(plan.limits);
    let overlay = p.insert(
        &p.source,
        &format!("// {SCOPE} · k={k} · lowered to {:?}\n", plan.limits),
        |s| {
            if !r.visible(s.id) {
                return String::new();
            }
            let condition = if r.ig[&s.id].is_empty() {
                String::new()
            } else {
                format!(
                    ", conditional on {:?}, roots {:?}",
                    r.ig[&s.id], r.roots[&s.id]
                )
            };
            format!("//FACT[k={k}{condition}] a{}: {}\n", s.id, s.predicate)
        },
    );
    w.compile("overlay", &overlay, false).await?;
    summary["overlay"] = json!(overlay);
    summary["evidence_hash"] = json!(seal(&summary));
    write(&dir, "manifest", &summary)?;
    let mut doc = Document {
        spec: task.to_owned(),
        viverra: Some(summary.clone()),
        ..Default::default()
    };
    doc.sync();
    doc.save(&dir.join("endo.spec.json"))?;
    Ok(summary)
}
// @arch node: Save a JSON evidence artifact
// @arch io worktree: Writes one file in a fresh run
fn write(dir: &Path, name: &str, v: &impl Serialize) -> Result<()> {
    Ok(fs::write(
        dir.join(format!("{name}.json")),
        serde_json::to_vec_pretty(v)?,
    )?)
}

// @arch node: Rebuild evidence from saved artifacts after checking snapshot hashes
// @arch io worktree: Reads a single immutable run including the recorded Clang tree
fn replay(id: &str, inspect: Option<usize>) -> Result<Value> {
    ensure!(
        id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()),
        "invalid run id"
    );
    let dir = Path::new(".endo/viverra").join(id);
    let tmp;
    let mut dir = dir;
    if !dir.exists() {
        tmp = tempfile::tempdir()?;
        let archive = include_bytes!("../../../benchmarks/viverra/replay.json.zst");
        let decoder = ruzstd::decoding::StreamingDecoder::new(&archive[..])
            .map_err(|e| anyhow::anyhow!("{e:?}"))?;
        let runs: BTreeMap<String, BTreeMap<String, String>> = serde_json::from_reader(decoder)?;
        for (name, body) in runs.get(id).context("run not found")? {
            ensure!(
                Path::new(name).file_name() == Some(name.as_ref()),
                "invalid fixture path"
            );
            fs::write(tmp.path().join(name), body)?;
        }
        dir = tmp.path().into();
    }
    let v = replay_at(id, &dir)?;
    if let Some(a) = inspect {
        let key = a.to_string();
        let attempts = v["results"]["attempts"][&key]
            .as_array()
            .context("no such assertion")?;
        let mut records = vec![];
        for attempt in attempts {
            let name = attempt["name"].as_str().context("missing name")?;
            let source = fs::read_to_string(dir.join(format!("{name}.c")))?;
            let mut witnesses = vec![];
            if attempt["verdict"] == "Falsified" {
                let rows: Vec<Value> =
                    serde_json::from_slice(&fs::read(dir.join(format!("{name}.stdout")))?)?;
                for row in rows {
                    for p in row["result"].as_array().into_iter().flatten() {
                        if p["description"] == "endo_target" {
                            witnesses.push(p["trace"].clone())
                        }
                    }
                }
            }
            records.push(json!({"attempt":attempt,"query":source,"witnesses":witnesses}));
        }
        return Ok(
            json!({"run":id,"k":v["k"],"scope":v["scope"],"changes":v["changes"],"site":v["sites"][a-1],"roots":v["results"]["roots"][&key],"records":records}),
        );
    }
    Ok(v)
}
// @arch node: Recompute the order and check both the model and stored review
// @arch io worktree: Reads frozen artifacts from a local directory
fn replay_at(id: &str, dir: &Path) -> Result<Value> {
    let read = |name: &str| fs::read(dir.join(name));
    let v: Value = serde_json::from_slice(&read("manifest.json")?)?;
    ensure!(
        v["run"] == id
            && v["evidence_hash"] == seal(&v)
            && v["task_hash"] == hash(read("task.md")?),
        "stale manifest"
    );
    let k = v["k"].as_u64().context("missing bound")? as u32;
    let plan: Plan = serde_json::from_slice(&read("plan.json")?)?;
    let mut p = Program::new(
        String::from_utf8(read("P0.c")?)?,
        plan.checks.clone(),
        plan.limits.clone(),
        k,
    )?;
    p.order(&serde_json::from_slice(&read("ast.stdout")?)?)?;
    ensure!(
        v["source_hash"] == hash(&p.source)
            && v["model_hash"] == hash(p.annotated(&p.reduced))
            && v["order"] == json!(p.order)
            && v["sites"] == json!(p.sites)
            && v["links"] == json!(plan.links)
            && v["properties"] == json!(plan.properties)
            && read("Pplus_k.c")? == p.annotated(&p.reduced).as_bytes()
            && read("Pplus.c")? == p.annotated(&p.source).as_bytes(),
        "changed program"
    );
    let results = verify::replay(dir, &p, &serde_json::from_slice(&read("results.json")?)?)?;
    ensure!(
        json!(results) == v["results"] && v["review"] == report(id, k, &p, &results, &plan),
        "changed evidence"
    );
    Ok(v)
}

// @arch node: Drive the same bounded job headlessly and report every selected row
// @arch io worktree: Reports the run ids for each local benchmark row
pub async fn run(opts: Options) -> Result<()> {
    ensure!(enabled(), "enable with ENDO_VIVERRA=1");
    if let Some(id) = opts.replay {
        let evidence = replay(&id, opts.inspect)?;
        if opts.inspect.is_some() {
            println!("{evidence:#}")
        } else {
            println!("{}", clean(evidence["review"].as_str().unwrap_or("")))
        }
        return Ok(());
    }
    let manifest: Value =
        serde_json::from_str(include_str!("../../../benchmarks/viverra/manifest.json"))?;
    let mut rows = BTreeMap::new();
    let all = opts.task == "all";
    ensure!(!all || opts.live, "all requires --live");
    let control = opts.task == "control";
    ensure!(
        opts.spec.is_none() || (!control && !all),
        "--spec requires a single task"
    );
    let snapshot = if let Some(path) = &opts.spec {
        ensure!(
            path.extension().is_some_and(|s| s == "json"),
            "expected a JSON spec file"
        );
        if path.try_exists()? {
            Some(fs::read(path)?)
        } else {
            None
        }
    } else {
        None
    };
    let tasks: Vec<&str> = if all {
        manifest
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect()
    } else if control {
        vec!["control", "original"]
    } else {
        vec![opts.task.as_str()]
    };
    let mut failed = false;
    for task in tasks {
        let (description, profile) = if control {
            ("Test-only shared cap control", task)
        } else if task == "conditional" {
            ("Test-only conditional facts", "conditional")
        } else {
            let d = task_text(task).context("unknown task")?;
            ensure!(hash(d) == manifest[task]["sha256"], "task digest mismatch");
            (d, if opts.live { "live" } else { "fixture" })
        };
        let mut doc = if let Some(bytes) = &snapshot {
            let d = Document::parse(bytes)?;
            ensure!(
                d.spec == description,
                "existing intent differs from selected task"
            );
            d
        } else {
            Document {
                spec: description.into(),
                ..Default::default()
            }
        };
        let result = start(description, profile, opts.k, |s| eprintln!("{}", clean(&s))).await;
        let row = match result {
            Ok(v) => {
                let ok = v["state"] == "complete"
                    && match profile {
                        "control" => v["counts"]["V"] == 1 && v["counts"]["withheld"] == 0,
                        "original" => v["counts"]["F"] == 1,
                        "conditional" => {
                            v["counts"]["C"] == 1
                                && v["counts"]["F"] == 1
                                && v["counts"]["withheld"] == 0
                        }
                        "fixture" => v["counts"]["V"] == 10 && v["counts"]["withheld"] == 0,
                        _ => true,
                    };
                failed |= !ok;
                if let Some(path) = &opts.spec {
                    ensure!(
                        if let Some(bytes) = &snapshot {
                            &fs::read(path)? == bytes
                        } else {
                            !path.try_exists()?
                        },
                        "spec changed while checking, see saved run {}",
                        v["run"]
                    );
                    doc.viverra = Some(v.clone());
                    doc.sync();
                    doc.save(path)?;
                }
                eprintln!("{}", clean(v["review"].as_str().unwrap_or("")));
                json!({"run":v["run"],"state":v["state"],"counts":v["counts"],"elapsed_ms":v["elapsed_ms"],"verify_ms":v["verify_ms"],"reference":manifest[task]["reference"],"benchmark_pass":ok,"profile":profile,"generation":v["generation"],"unmapped":v["unmapped_properties"],"unmatched":v["unmatched_assertions"]})
            }
            Err(e) => {
                failed = true;
                json!({"state":"failed","error":format!("{e:#}")})
            }
        };
        rows.insert(task, row);
    }
    println!("{}", serde_json::to_string_pretty(&rows)?);
    ensure!(!failed, "one or more runs failed or were incomplete");
    Ok(())
}

fn task_text(id: &str) -> Option<&'static str> {
    match id {
        "bubblesort" => Some(include_str!(
            "../../../benchmarks/viverra/tasks/bubblesort.md"
        )),
        "connected_component" => Some(include_str!(
            "../../../benchmarks/viverra/tasks/connected_component.md"
        )),
        "shortest_path" => Some(include_str!(
            "../../../benchmarks/viverra/tasks/shortest_path.md"
        )),
        "knapsack" => Some(include_str!(
            "../../../benchmarks/viverra/tasks/knapsack.md"
        )),
        "sudoku" => Some(include_str!("../../../benchmarks/viverra/tasks/sudoku.md")),
        "tictactoe" => Some(include_str!(
            "../../../benchmarks/viverra/tasks/tictactoe.md"
        )),
        "connect4" => Some(include_str!(
            "../../../benchmarks/viverra/tasks/connect4.md"
        )),
        "numberle" => Some(include_str!(
            "../../../benchmarks/viverra/tasks/numberle.md"
        )),
        "condorcet" => Some(include_str!(
            "../../../benchmarks/viverra/tasks/condorcet.md"
        )),
        "gaussian_elimination" => Some(include_str!(
            "../../../benchmarks/viverra/tasks/gaussian_elimination.md"
        )),
        "simplex" => Some(include_str!("../../../benchmarks/viverra/tasks/simplex.md")),
        "log_timestamp_filter" => Some(include_str!(
            "../../../benchmarks/viverra/tasks/log_timestamp_filter.md"
        )),
        "sort_timestamp" => Some(include_str!(
            "../../../benchmarks/viverra/tasks/sort_timestamp.md"
        )),
        "shift_letter" => Some(include_str!(
            "../../../benchmarks/viverra/tasks/shift_letter.md"
        )),
        "base_addition" => Some(include_str!(
            "../../../benchmarks/viverra/tasks/base_addition.md"
        )),
        "cellular_automata" => Some(include_str!(
            "../../../benchmarks/viverra/tasks/cellular_automata.md"
        )),
        "maze" => Some(include_str!("../../../benchmarks/viverra/tasks/maze.md")),
        _ => None,
    }
}
pub(super) fn current(doc: &Document) -> bool {
    doc.viverra.as_ref().is_some_and(|v| {
        v["task_hash"] == hash(&doc.spec)
            && v["source_hash"] == hash(v["source"].as_str().unwrap_or(""))
            && v["evidence_hash"] == seal(v)
    })
}
fn seal(v: &Value) -> String {
    let mut v = v.clone();
    if let Some(obj) = v.as_object_mut() {
        obj.remove("evidence_hash");
        obj.remove("mapping_review");
    }
    hash(v.to_string())
}
pub(super) fn screen(doc: &Document) -> String {
    let mut text="G  Generate from this intent with Ergo (sends intent to the gateway)\nF  Check the exact frozen Bubble Sort task locally\n\n".to_string();
    let Some(v) = &doc.viverra else {
        return text + "No bounded review stored.\n\n" + &doc.spec;
    };
    if !current(doc) {
        return text + "STALE · Intent or evidence changed. Recheck before review.";
    }
    text += &format!("Intent\n{}\n\n", doc.spec);
    text+=&format!("Stored {} · mapping review {} · solver {}\n{}\n{}\n\n{}\n\nSource with reduced-model overlay\n{}\n\nP0 → P+\n{}\nP+ → reduced\n{}\nEvidence in .endo/viverra/{}/\n{:#}",v["profile"],v["mapping_review"],v["solver"],v["scope"].as_str().unwrap_or(""),v["changes"].as_str().unwrap_or(""),v["review"].as_str().unwrap_or(""),v["overlay"].as_str().unwrap_or(""),v["annotation"].as_str().unwrap_or(""),v["changes"].as_str().unwrap_or(""),v["run"].as_str().unwrap_or(""),v["results"]);
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_and_staleness() -> Result<()> {
        let mut doc =
            Document::parse(include_bytes!("../../../benchmarks/viverra/endo.spec.json"))?;
        assert!(current(&doc));
        let v = doc.viverra.as_ref().unwrap();
        assert_eq!(&replay(v["run"].as_str().unwrap(), None)?, v);
        assert_eq!(v["counts"]["V"], 10);
        assert_eq!(v["order"], json!([6, 2, 3, 4, 1, 5, 7, 8, 9, 10]));
        assert_eq!(v["source"], SOURCE);
        let stripped = v["overlay"]
            .as_str()
            .unwrap()
            .split_inclusive('\n')
            .filter(|l| !l.starts_with("//"))
            .collect::<String>();
        assert_eq!(stripped, SOURCE);
        doc.spec.push('!');
        assert!(screen(&doc).contains("STALE") && !screen(&doc).contains("FACT["));
        doc.spec.pop();
        doc.viverra.as_mut().unwrap()["mapping_review"] = json!("rejected");
        assert!(current(&doc));
        doc.viverra.as_mut().unwrap()["k"] = json!(6);
        assert!(!current(&doc));
        Ok(())
    }
    #[test]
    fn controls() -> Result<()> {
        let conditional = replay("751856bb55c0b3981463c849c1af1d5c", None)?;
        let evidence = replay("751856bb55c0b3981463c849c1af1d5c", Some(2))?;
        assert!(evidence["records"][0]["witnesses"][0].is_array());
        assert!(evidence["records"][1]["query"]
            .as_str()
            .unwrap()
            .contains("__CPROVER_assume"));
        assert_eq!(conditional["results"]["roots"]["2"], json!([1]));
        assert!(conditional["review"]
            .as_str()
            .unwrap()
            .contains("a1 (Falsified)"));
        assert_eq!(
            replay("5084ac03cf36742ba2a20bf0309f85b3", None)?["counts"]["V"],
            1
        );
        assert_eq!(
            replay("1ddaa423af4fddb99c6d297f3e7498a8", None)?["counts"]["F"],
            1
        );
        Ok(())
    }
    #[test]
    fn manifest_and_annotations() -> Result<()> {
        let manifest: Value =
            serde_json::from_str(include_str!("../../../benchmarks/viverra/manifest.json"))?;
        assert_eq!(manifest.as_object().unwrap().len(), 17);
        for (name, row) in manifest.as_object().unwrap() {
            assert_eq!(row["sha256"], hash(task_text(name).unwrap()))
        }
        for pred in ["n++ > 0", "n > 0; n=1", "n <= 5 /*"] {
            assert!(
                Program::new(SOURCE.into(), vec![(35, pred.into())], BTreeMap::new(), 5).is_err()
            );
        }
        let p = Program::new(
            SOURCE.into(),
            vec![(35, "n >\n0".into()), (35, "n < 3".into())],
            BTreeMap::new(),
            5,
        )?;
        assert_ne!(p.sites[0].ordinal, p.sites[1].ordinal);
        assert_eq!(p.sites[0].offset, p.sites[1].offset);
        assert!(!p.query(2, &[], false).contains("assume"));
        assert_eq!(p.query(2, &[1], false).matches("assume").count(), 1);
        Ok(())
    }
}
