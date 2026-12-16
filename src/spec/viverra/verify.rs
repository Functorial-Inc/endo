// @arch module local: Decode CBMC properties and verify ordered predicates under their exact prefixes
use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::process::CommandExt;
use tokio::time::{timeout_at, Duration, Instant};

pub(super) struct Worker {
    pub tools: Tools,
    pub work: tempfile::TempDir,
    pub dir: PathBuf,
    pub k: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Verdict {
    Verified,
    Falsified,
    Unknown,
    Incomplete(String),
}
use Verdict::*;

fn decode(out: &[u8], exit: Option<i32>) -> Result<Verdict> {
    let rows: Vec<Value> = serde_json::from_slice(out)?;
    ensure!(
        !rows
            .iter()
            .any(|r| matches!(r["messageType"].as_str(), Some("ERROR" | "WARNING"))),
        "checker error or unsupported model"
    );
    let tables: Vec<_> = rows.iter().filter_map(|r| r["result"].as_array()).collect();
    ensure!(tables.len() == 1, "missing or duplicate property table");
    let mut target = None;
    for p in tables[0] {
        let id = p["property"].as_str().context("missing property id")?;
        if p["description"] == "endo_target" {
            ensure!(
                id.ends_with(".assertion.1")
                    && p["sourceLocation"]["function"].as_str() == id.strip_suffix(".assertion.1")
                    && p["sourceLocation"]["file"] == "query.i"
                    && target.is_none()
                    && p["sourceLocation"]["propertyId"] == id,
                "invalid target id"
            );
            target = Some(p);
        } else {
            ensure!(p["status"] == "SUCCESS", "{id}: {}", p["description"]);
        }
    }
    let p = target.context("missing target")?;
    let summary = &rows.last().context("empty output")?["cProverStatus"];
    match (p["status"].as_str(), exit, summary.as_str()) {
        (Some("SUCCESS"), Some(0), Some("success")) => Ok(Verified),
        (Some("FAILURE"), Some(10), Some("failure"))
            if p["trace"].as_array().is_some_and(|a| {
                a.iter()
                    .any(|s| s["stepType"] == "failure" && s["property"] == p["property"])
            }) =>
        {
            Ok(Falsified)
        }
        _ => anyhow::bail!("inconclusive or inconsistent checker output"),
    }
}
impl Worker {
    // @arch node: Bound compiler and checker processes and retain diagnostics
    // @arch external bounded: Local tools · Isolated C compiler and CBMC
    // @arch io bounded: Executes fixed commands with a private scratch directory
    // @arch io worktree: Saves exact commands and worker streams under the run id
    async fn run(
        &self,
        name: &str,
        tool: &str,
        args: &[&str],
        end: Instant,
    ) -> Result<Option<std::process::Output>> {
        let mut c = self.tools.command(tool, self.work.path());
        c.args(args);
        let start = Instant::now();
        let base = self.dir.join(name);
        fs::write(
            base.with_extension("argv.json"),
            serde_json::to_vec(
                &c.as_std()
                    .get_args()
                    .map(|a| a.to_string_lossy())
                    .collect::<Vec<_>>(),
            )?,
        )?;
        unsafe {
            c.as_std_mut().pre_exec(|| {
                for (kind, max) in [
                    (libc::RLIMIT_CPU, 60),
                    (libc::RLIMIT_FSIZE, 64 * 1024 * 1024),
                ] {
                    let lim = libc::rlimit {
                        rlim_cur: max,
                        rlim_max: max,
                    };
                    if libc::setrlimit(kind, &lim) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
        let out = timeout_at(end, c.output()).await;
        fs::write(
            base.with_extension("ms"),
            start.elapsed().as_millis().to_string(),
        )?;
        let Ok(out) = out else {
            fs::write(base.with_extension("exit"), "timeout")?;
            return Ok(None);
        };
        let out = out?;
        fs::write(
            base.with_extension("exit"),
            out.status.code().unwrap_or(-1).to_string(),
        )?;
        fs::write(base.with_extension("stdout"), &out.stdout)?;
        fs::write(base.with_extension("stderr"), &out.stderr)?;
        Ok(Some(out))
    }
    // @arch node: Compile the snapshot or extract its Clang syntax tree
    // @arch io worktree: Writes a scratch translation unit
    pub async fn compile(&self, name: &str, source: &str, ast: bool) -> Result<Vec<u8>> {
        fs::write(self.work.path().join("main.c"), source)?;
        let (tool, args) = if ast {
            (
                "clang",
                &[
                    "-std=c11",
                    "-Xclang",
                    "-ast-dump=json",
                    "-fsyntax-only",
                    "main.c",
                ][..],
            )
        } else {
            (
                "gcc",
                &[
                    "-std=c11",
                    "-Werror=implicit-function-declaration",
                    "-c",
                    "main.c",
                    "-o",
                    "main.o",
                ][..],
            )
        };
        let out = self
            .run(name, tool, args, Instant::now() + Duration::from_secs(180))
            .await?
            .context("compiler timeout")?;
        ensure!(
            out.status.success(),
            "{name}: {} {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        Ok(out.stdout)
    }

    // @arch node: Preprocess the symbolic input model and isolate one property
    // @arch io worktree: Stores each model query and its preprocessed input
    async fn check(&self, name: &str, query: &str, end: Instant) -> Result<Verdict> {
        fs::write(self.dir.join(format!("{name}.c")), query)?;
        if Instant::now() >= end {
            fs::write(self.dir.join(format!("{name}.exit")), "timeout")?;
            return Ok(Unknown);
        }
        fs::write(self.work.path().join("query.c"), query)?;
        let Some(pp) = self
            .run(
                &format!("{name}-cpp"),
                "clang",
                &["-std=c11", "-E", "-P", "query.c"],
                end,
            )
            .await?
        else {
            return Ok(Unknown);
        };
        ensure!(
            pp.status.success(),
            "preprocessor failed: {}",
            String::from_utf8_lossy(&pp.stderr)
        );
        let src = std::str::from_utf8(&pp.stdout)?;
        ensure!(
            src.matches("endo_target").count() == 1,
            "missing or repeated target"
        );
        fs::write(self.work.path().join("query.i"), &pp.stdout)?;
        let Some(out) = self
            .run(
                name,
                "cbmc",
                &[
                    "query.i",
                    "--no-library",
                    "--unwind",
                    &(self.k + 1).to_string(),
                    "--unwinding-assertions",
                    "--json-ui",
                    "--trace",
                ],
                end,
            )
            .await?
        else {
            return Ok(Unknown);
        };
        decode(&out.stdout, out.status.code())
            .with_context(|| format!("{name} {}", String::from_utf8_lossy(&out.stderr)))
    }
    pub async fn calibrate(&self) -> Result<()> {
        for n in [self.k, self.k + 1] {
            let q=format!("int main(void){{int i=0;while(i<{n})++i;__CPROVER_assert(i=={n},\"endo_target\");}}");
            let result = self.check(&format!("loop-{n}"), &q, deadline()).await;
            if n == self.k {
                ensure!(result? == Verified, "k loop failed")
            } else {
                ensure!(
                    result.is_err_and(|e| format!("{e:#}").contains("unwind")),
                    "k+1 did not trigger unwinding"
                )
            }
        }
        Ok(())
    }
    pub async fn verify(&self, p: &Program, log: &impl Fn(String)) -> Result<Results> {
        let mut result = Results::default();
        for (i, &id) in p.order.iter().enumerate() {
            let end = deadline();
            let mut attempts = vec![];
            for (label, prefix) in [("alone", &[][..]), ("prefix", &p.order[..i])] {
                let name = format!("a{id}-{label}");
                let query = p.query(id, prefix, false);
                let verdict = self
                    .check(&name, &query, end)
                    .await
                    .unwrap_or_else(|e| Incomplete(format!("{e:#}")));
                log(format!("a{id} {label} · {verdict:?}"));
                let done = verdict == Verified;
                attempts.push(Attempt {
                    name,
                    assume: prefix.to_vec(),
                    digest: hash(query),
                    verdict,
                });
                if done {
                    break;
                }
            }
            let last = attempts.last().unwrap();
            let cover = if last.verdict == Verified {
                let query = p.query(id, &last.assume, true);
                Some(
                    self.check(&format!("a{id}-cover"), &query, deadline())
                        .await
                        .unwrap_or_else(|e| Incomplete(format!("{e:#}"))),
                )
            } else {
                None
            };
            result.record(id, attempts, cover);
        }
        Ok(result)
    }
}
fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(60)
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Attempt {
    pub name: String,
    pub assume: Vec<usize>,
    pub digest: String,
    pub verdict: Verdict,
}
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Results {
    pub attempts: BTreeMap<usize, Vec<Attempt>>,
    pub ig: BTreeMap<usize, Vec<usize>>,
    pub falsified: BTreeSet<usize>,
    pub roots: BTreeMap<usize, BTreeSet<usize>>,
    pub cover: BTreeMap<usize, Verdict>,
}
impl Results {
    fn record(&mut self, id: usize, attempts: Vec<Attempt>, cover: Option<Verdict>) {
        let last = attempts.last().unwrap();
        let roots = match last.verdict {
            Verified => {
                self.ig.insert(id, last.assume.clone());
                last.assume
                    .iter()
                    .flat_map(|a| self.roots[a].iter().copied())
                    .collect()
            }
            _ => {
                if last.verdict == Falsified {
                    self.falsified.insert(id);
                }
                BTreeSet::from([id])
            }
        };
        self.roots.insert(id, roots);
        if let Some(c) = cover {
            self.cover.insert(id, c);
        }
        self.attempts.insert(id, attempts);
    }
    pub fn visible(&self, id: usize) -> bool {
        self.ig.contains_key(&id) && self.cover.get(&id) == Some(&Falsified)
    }
}

// @arch node: Reconstruct both attempts and root closure without a model or solver
// @arch io worktree: Rechecks saved queries and decodes worker outputs
pub(super) fn replay(dir: &Path, p: &Program, stored: &Results) -> Result<Results> {
    let mut r = Results::default();
    for (i, &id) in p.order.iter().enumerate() {
        let saved = stored.attempts.get(&id).context("missing attempt")?;
        let mut attempts = vec![];
        for (label, prefix) in [("alone", &[][..]), ("prefix", &p.order[..i])] {
            let name = format!("a{id}-{label}");
            let query = p.query(id, prefix, false);
            let a = saved.get(attempts.len()).context("missing prefix")?;
            ensure!(
                a.assume == prefix
                    && a.name == name
                    && a.digest == hash(&query)
                    && fs::read_to_string(dir.join(format!("{name}.c")))? == query,
                "stale query"
            );
            let verdict = read_verdict(dir, &name)?;
            let done = verdict == Verified;
            attempts.push(Attempt {
                name,
                assume: prefix.to_vec(),
                digest: hash(query),
                verdict,
            });
            if done {
                break;
            }
        }
        let last = attempts.last().unwrap();
        let cover = if last.verdict == Verified {
            let name = format!("a{id}-cover");
            ensure!(
                fs::read_to_string(dir.join(format!("{name}.c")))?
                    == p.query(id, &last.assume, true),
                "stale cover"
            );
            Some(read_verdict(dir, &name)?)
        } else {
            None
        };
        r.record(id, attempts, cover)
    }
    ensure!(
        json!(r) == json!(stored),
        "replay disagrees with saved results"
    );
    Ok(r)
}
// @arch node: Recover the captured process exit and JSON property table
// @arch io worktree: Reads solver streams without executing archived code
fn read_verdict(dir: &Path, name: &str) -> Result<Verdict> {
    let exit = fs::read_to_string(dir.join(format!("{name}.exit")))?;
    if exit == "timeout" {
        return Ok(Unknown);
    }
    let out = fs::read(dir.join(format!("{name}.stdout")))?;
    Ok(decode(&out, exit.parse().ok()).unwrap_or_else(|e| Incomplete(format!("{name} : {e:#}"))))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn inject(r: &mut Results, id: usize, first: Verdict, second: Verdict, reachable: bool) {
        let mut a = vec![Attempt {
            name: String::new(),
            digest: String::new(),
            assume: vec![],
            verdict: first.clone(),
        }];
        if first != Verified {
            a.push(Attempt {
                name: String::new(),
                digest: String::new(),
                assume: (1..id).collect(),
                verdict: second,
            })
        }
        r.record(id, a, Some(if reachable { Falsified } else { Verified }));
    }
    #[test]
    fn synthetic_closure_and_vacuity() {
        let mut r = Results::default();
        inject(&mut r, 1, Unknown, Unknown, true);
        inject(&mut r, 2, Verified, Unknown, true);
        inject(&mut r, 3, Falsified, Verified, true);
        inject(&mut r, 4, Unknown, Verified, false);
        assert_eq!(r.ig[&4], vec![1, 2, 3]);
        assert_eq!(r.roots[&3], BTreeSet::from([1]));
        assert_eq!(r.roots[&3], r.roots[&4]);
        assert!(r.visible(3) && !r.visible(4) && !r.visible(1));
        assert_eq!(r.attempts[&3][0].verdict, Falsified);
        let mut r = Results::default();
        inject(&mut r, 1, Verified, Unknown, true);
        inject(&mut r, 2, Unknown, Verified, true);
        assert!(r.roots[&2].is_empty() && !r.ig[&2].is_empty());
        inject(&mut r, 3, Unknown, Falsified, true);
        inject(&mut r, 4, Falsified, Unknown, true);
        assert_eq!(r.falsified, BTreeSet::from([3]));
        assert!(!r.ig.contains_key(&4));
    }
    #[test]
    fn rejects_wrong_id_missing_safety_and_malformed() {
        assert!(decode(b"bad", Some(0)).is_err());
        assert!(decode(br#"[{"result":[]},{"cProverStatus":"success"}]"#, Some(0)).is_err());
        for id in ["other", "main.assertion.2"] {
            let data = json!([{"result":[{"property":id,"description":"endo_target","sourceLocation":{"propertyId":"main.assertion.1"},"status":"SUCCESS"}]},{"cProverStatus":"success"}]);
            assert!(decode(data.to_string().as_bytes(), Some(0)).is_err())
        }
    }
}
