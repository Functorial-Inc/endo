// @arch module local: Hand the conversation to a new executable
//! Hand the session to the executable now on disk. Only the one-use random
//! file name is passed on the command line. The file is private and short lived.
use super::{Chat, Item};
use crate::agent::{Agent, Session};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::os::unix::{
    fs::{MetadataExt, OpenOptionsExt},
    process::CommandExt,
};
use std::process::Command;

// @arch node: What survives a restart. No credentials
#[derive(Serialize, Deserialize)]
struct Saved {
    session: Session,
    items: Vec<Item>,
    notes: String,
}

const PREFIX: &str = "endo-restart-";

// @arch node: Write the conversation to a private file
// @arch sequence restart: Reloading Endo with /restart
// @arch external handoff: Restart file · A one-use private file in the temporary folder
// @arch io handoff: Writes the conversation
pub(super) fn prepare(agent: &Agent, chat: &Chat) -> Result<tempfile::NamedTempFile> {
    let mut file = tempfile::Builder::new()
        .prefix(PREFIX)
        .rand_bytes(24)
        .tempfile()?;
    // @arch step restart 40: tui::restart -> handoff: write the conversation
    serde_json::to_writer(
        file.as_file_mut(),
        &serde_json::json!({
            "session":agent.session,
            "items":chat.items,
            "notes":chat.notes,
        }),
    )?;
    Ok(file)
}

// @arch node: Become the executable now on disk
// @arch io executable: exec with --resume NAME
pub(super) fn exec(file: tempfile::NamedTempFile) -> Result<()> {
    let exe = std::env::current_exe()?;
    let path = exe.to_string_lossy();
    let mut cmd = Command::new(path.strip_suffix(" (deleted)").unwrap_or(&path));
    // @arch step restart 50: tui::restart -> executable: exec with --resume NAME
    let error = cmd
        .arg("--resume")
        .arg(file.path().file_name().unwrap())
        .exec();
    Err(error).context("reload Endo")
}

// @arch node: Check the file is ours, delete it and resume
// @arch io handoff: Reads and deletes the conversation
pub(super) fn load(tag: &str, agent: &mut Agent, chat: &mut Chat) -> Result<()> {
    ensure!(
        tag.strip_prefix(PREFIX)
            .is_some_and(|s| s.len() == 24 && s.bytes().all(|b| b.is_ascii_alphanumeric())),
        "invalid restart name"
    );
    let path = std::env::temp_dir().join(tag);
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&path)?;
    let meta = file.metadata()?;
    // SAFETY: geteuid takes no arguments and always succeeds.
    ensure!(
        meta.is_file() && meta.uid() == unsafe { libc::geteuid() } && meta.mode() & 0o077 == 0,
        "insecure restart file"
    );
    // @arch step restart 60: tui::restart -> handoff: check the owner and mode, delete it and resume
    fs::remove_file(path)?;
    let saved: Saved =
        serde_json::from_reader(std::io::BufReader::new(file)).context("read restart session")?;
    agent.session = saved.session;
    chat.items = saved.items;
    chat.notes = saved.notes;
    chat.items.push(Item::Notice(format!(
        "Resumed in Endo {}.",
        env!("CARGO_PKG_VERSION")
    )));
    Ok(())
}
