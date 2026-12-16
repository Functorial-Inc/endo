// @arch module local: Estimate spend and keep the local ledger
//! Client estimates using the gateway's price per million tokens. The gateway
//! settles the bill and may have more detail (in particular cache writes).
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Price {
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
    pub cache_write: f64,
}

// @arch node: Tokens and estimated cost of one call
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize, PartialEq)]
pub struct Usage {
    #[serde(rename = "in")]
    pub input: u64,
    #[serde(rename = "out")]
    pub output: u64,
    #[serde(rename = "cr")]
    pub read: u64,
    #[serde(rename = "cw", default)]
    pub write: u64,
    pub cost: f64,
}

impl Usage {
    pub fn from_chunk(u: &Value, price: Price) -> Option<Self> {
        let prompt = u["prompt_tokens"].as_u64()?;
        let output = u["completion_tokens"].as_u64()?;
        let details = &u["prompt_tokens_details"];
        let read = details["cached_tokens"]
            .as_u64()
            .unwrap_or_default()
            .min(prompt);
        let write = details["cache_write_tokens"]
            .as_u64()
            .unwrap_or_default()
            .min(prompt - read);
        let input = prompt - read - write;
        let cost = (input as f64 * price.input
            + read as f64 * price.cache_read
            + write as f64 * price.cache_write
            + output as f64 * price.output)
            / 1e6;
        Some(Self {
            input,
            output,
            read,
            write,
            cost,
        })
    }

    pub fn add(&mut self, call: Self) {
        self.input = self.input.saturating_add(call.input);
        self.output = self.output.saturating_add(call.output);
        self.read = self.read.saturating_add(call.read);
        self.write = self.write.saturating_add(call.write);
        self.cost += call.cost;
    }

    pub fn summary(self) -> String {
        format!(
            "{} input · {} cached · {} cache write · {} output · ~${:.6}",
            self.input, self.read, self.write, self.output, self.cost
        )
    }
}

// @arch node: What the footer shows: context size and session totals
#[derive(Default, Clone, Copy, Serialize, Deserialize)]
pub struct Meter {
    pub total: Usage,
    pub ctx: u64,
    pub estimated: bool,
    pub dropped: usize,
}

impl Meter {
    pub fn record(&mut self, usage: Usage) {
        self.total.add(usage);
        self.ctx = usage.input + usage.read + usage.write;
        self.estimated = false;
    }

    pub fn clear_context(&mut self) {
        *self = Self {
            total: self.total,
            ..Self::default()
        };
    }
}

fn data_dir() -> Option<PathBuf> {
    let absolute = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    absolute("XDG_DATA_HOME")
        .or_else(|| absolute("HOME").map(|h| h.join(".local/share")))
        .map(|p| p.join("endo"))
}

fn ledger() -> Result<PathBuf> {
    std::env::var_os("ENDO_LEDGER")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| data_dir().map(|p| p.join("ledger/spend.jsonl")))
        .context("set ENDO_LEDGER or XDG_DATA_HOME for accounting")
}

// @arch node: Record one model call. Never its text
// @arch external ledger: Spend ledger · ~/.local/share/endo/ledger/spend.jsonl, one JSON line per model call
// @arch io ledger: Appends one line
// One append per inference, including intermediate rounds. Never store prompts,
// tool arguments, responses or authentication information in the ledger.
pub fn append(model: &str, usage: Usage) -> Result<()> {
    let path = ledger()?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&path)
        .with_context(|| format!("open {}", path.display()))?;
    let mut entry = serde_json::to_value(usage)?;
    entry["v"] = json!(env!("CARGO_PKG_VERSION"));
    entry["model"] = json!(model);
    entry["ts"] = json!(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs_f64());
    // @arch step turn 105: accounting -> ledger: one JSON line
    file.write_all(format!("{entry}\n").as_bytes())?;
    Ok(())
}

// @arch node: Total the ledger for `endo accounting`
// @arch io ledger: Reads every line
pub fn report() -> Result<()> {
    let path = ledger()?;
    let mut total = Usage::default();
    let mut calls = 0;
    let mut skipped = 0;
    match File::open(&path) {
        Ok(file) => {
            for line in BufReader::new(file).lines() {
                match serde_json::from_str::<Usage>(&line?) {
                    Ok(u) => {
                        total.add(u);
                        calls += 1;
                    }
                    Err(_) => skipped += 1,
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    println!("{} inference calls · {}", calls, total.summary());
    println!("{}", crate::auth::clean(&path.display().to_string()));
    if skipped > 0 {
        eprintln!("Skipped {skipped} invalid ledger entries.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const PRICE: Price = Price {
        input: 1.0,
        output: 3.0,
        cache_read: 0.03,
        cache_write: 1.25,
    };
    #[test]
    fn cached_tokens_are_billed_once_and_clear_keeps_spend() {
        let call = Usage::from_chunk(
            &json!({"prompt_tokens":5200,"completion_tokens":310,
            "prompt_tokens_details":{"cached_tokens":4800,"cache_write_tokens":100}}),
            PRICE,
        )
        .unwrap();
        assert_eq!(
            (call.input, call.read, call.write, call.output),
            (300, 4800, 100, 310)
        );
        assert!((call.cost - 0.001499).abs() < 1e-12);
        let mut meter = Meter::default();
        meter.record(call);
        meter.record(call);
        assert_eq!(meter.ctx, 5200);
        meter.clear_context();
        assert_eq!((meter.ctx, meter.total.output), (0, 620));
        assert_eq!(meter.total.cost, call.cost * 2.);
        assert_eq!(
            serde_json::from_value::<Usage>(
                json!({"in":300,"out":310,"cr":4800,"cw":100,"cost":call.cost,"ts":1,"job":"old"})
            )
            .unwrap(),
            call
        );
    }
}
