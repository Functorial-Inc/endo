// @arch module remote: Request independent C and property candidates from the configured Endo model
use super::*;
use serde::de::DeserializeOwned;
pub(super) struct Generator {
    g: Gateway,
    m: Model,
}
impl Generator {
    pub async fn open() -> Result<Self> {
        let g = Gateway::open(false)?;
        ensure!(g.signed_in()?, "run endo auth login first");
        let m = inference::models(&g)
            .await?
            .into_iter()
            .find(|m| m.id == MODEL)
            .context("Ergo unavailable")?;
        Ok(Self { g, m })
    }
    // @arch node: Cache the complete request and retry invalid candidates with diagnostics
    // @arch io worktree: Stores per-stage requests, responses and metrics
    async fn request<T: DeserializeOwned>(
        &self,
        w: &Worker,
        stage: &str,
        instruction: &str,
        data: Value,
        log: &impl Fn(String),
        validate: impl Fn(&T) -> Result<()>,
    ) -> Result<T> {
        let mut diagnostics = String::new();
        for i in 0..3 {
            log(format!("{stage} · {MODEL} · attempt {}", i + 1));
            let request = json!({"model":self.m.id,"max_tokens":self.m.max_output,"stream":true,"stream_options":{"include_usage":true},"messages":[{"role":"system","content":format!("Viverra v1. Return JSON only. {instruction}")},{"role":"user","content":json!({"input":data,"previous_error":diagnostics}).to_string()}]});
            let key = hash(request.to_string());
            let cache = w.dir.parent().unwrap().join("cache");
            fs::create_dir_all(&cache)?;
            let path = cache.join(&key);
            let name = format!("{stage}-{i}");
            write(&w.dir, &name, &request)?;
            let start = Instant::now();
            let hit = path.try_exists()?;
            let raw = if hit {
                fs::read_to_string(&path)?
            } else {
                let mut usage = None;
                let result = self.m.complete(&self.g, &request, |_| {}, &mut usage).await;
                if let Some(u) = usage {
                    accounting::append(&self.m.id, u)?
                }
                match result {
                    Ok(reply) => reply.text,
                    Err(e) if i < 2 && e.to_string().contains("429") => {
                        log(format!("{stage} at capacity · waiting to retry"));
                        tokio::time::sleep(std::time::Duration::from_secs(12 * (i + 1))).await;
                        continue;
                    }
                    Err(e) if i < 2 && e.to_string().contains("output limit") => {
                        diagnostics = "Too long. Use concise JSON only.".into();
                        continue;
                    }
                    Err(e) => return Err(e),
                }
            };
            write(
                &w.dir,
                &format!("{name}-response"),
                &json!({"raw":raw,"ms":start.elapsed().as_millis(),"cached":hit,"key":key}),
            )?;
            if !hit {
                fs::write(path, &raw)?
            }
            match serde_json::from_str::<T>(&raw)
                .map_err(anyhow::Error::from)
                .and_then(|v| {
                    validate(&v)?;
                    Ok(v)
                }) {
                Ok(v) => return Ok(v),
                Err(e) => diagnostics = format!("{e:#}"),
            }
        }
        anyhow::bail!("{stage}: {diagnostics}")
    }

    pub async fn generate(
        &self,
        task: &str,
        w: &Worker,
        log: &impl Fn(String),
    ) -> Result<(String, Plan)> {
        let properties: Vec<String> = self
            .request(
                w,
                "elicit",
                include_str!("elicit.txt").trim(),
                json!(task),
                log,
                |p: &Vec<String>| {
                    ensure!(
                        (2..=20).contains(&p.len())
                            && p.iter().all(|x| !x.trim().is_empty()
                                && x.len() <= 200
                                && !x.contains(['\n', '{', '}', '#'])),
                        "Return only concise one-line properties in English, no code"
                    );
                    Ok(())
                },
            )
            .await?;
        let mut error = String::new();
        let mut source = String::new();
        for i in 0..3 {
            source = self
                .request(
                    w,
                    &format!("synthesize-{i}"),
                    include_str!("synthesize.txt").trim(),
                    json!({"description":task,"compiler":error}),
                    log,
                    |_: &String| Ok(()),
                )
                .await?;
            ensure!(
                !source.is_empty(),
                "task conflicts with the supported C input model"
            );
            match model::allowed(&source) {
                Err(e) => error = e.to_string(),
                Ok(()) => match w.compile(&format!("candidate-{i}"), &source, false).await {
                    Ok(_) => {
                        error.clear();
                        break;
                    }
                    Err(e) => error = format!("{e:#}"),
                },
            }
        }
        ensure!(error.is_empty(), "{error}");
        let lines = source
            .lines()
            .enumerate()
            .map(|(i, l)| format!("{} {l}", i + 1))
            .collect::<Vec<_>>();
        let checks: Vec<(usize, String)> = self
            .request(
                w,
                "annotate",
                include_str!("annotate.txt").trim(),
                json!({"description":task,"source":lines,"properties":properties}),
                log,
                |checks: &Vec<(usize, String)>| {
                    Program::new(source.clone(), checks.clone(), BTreeMap::new(), w.k).map(drop)
                },
            )
            .await?;
        let annotated =
            Program::new(source.clone(), checks.clone(), BTreeMap::new(), w.k)?.annotated(&source);
        w.compile("annotated", &annotated, false).await?;
        let limits = self
            .request(
                w,
                "reduce",
                include_str!("reduce.txt").trim(),
                json!({"annotated":annotated,"k":w.k}),
                log,
                |caps: &BTreeMap<String, u32>| {
                    Program::new(source.clone(), checks.clone(), caps.clone(), w.k).map(drop)
                },
            )
            .await?;
        Ok((
            source,
            Plan {
                properties,
                checks,
                limits,
                links: vec![],
            },
        ))
    }
    pub async fn mapping(
        &self,
        w: &Worker,
        p: &Program,
        plan: &Plan,
        log: &impl Fn(String),
    ) -> Result<Vec<(usize, Vec<usize>, String)>> {
        self.request(w,"map",include_str!("map.txt").trim(),json!({"properties":plan.properties.iter().enumerate().map(|(i,t)|(i+1,t)).collect::<Vec<_>>(),"sites":p.sites,"model":p.reduced,"changes":plan.limits}),log,|links:&Vec<(usize,Vec<usize>,String)>|{
            ensure!(links.len()==p.sites.len(),"Return exactly {} triples",p.sites.len());
            for (i,(id,ps,rel)) in links.iter().enumerate(){
                ensure!(*id==i+1&&ps.iter().all(|n|(1..=plan.properties.len()).contains(n))&&matches!(rel.as_str(),"exact"|"partial"|"unrelated")&&(ps.is_empty()==(rel=="unrelated")),"Expected site {} with property numbers in 1..={} and exact, partial or unrelated",i+1,plan.properties.len())
            }
            Ok(())
        }).await
    }
}
