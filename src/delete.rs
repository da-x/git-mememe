use anyhow::{bail, Result};

use crate::git::Git;
use crate::memory;

pub fn delete(name: &str) -> Result<()> {
    let git = Git::discover()?;
    let name = memory::resolve_name(name, git.merge_subject()?.as_deref())?;
    let recorded_name = memory::recorded_ref(&name);
    let pending_name = memory::pending_ref(&name);
    let recorded = git.try_rev(&recorded_name)?;
    let pending = git.try_rev(&pending_name)?;
    if recorded.is_none() && pending.is_none() {
        bail!("no such mememe: {name}");
    }
    let mut script = String::from("start\n");
    if let Some(sha) = &recorded {
        script.push_str(&format!("delete {recorded_name} {sha}\n"));
    }
    if let Some(sha) = &pending {
        script.push_str(&format!("delete {pending_name} {sha}\n"));
    }
    script.push_str("prepare\ncommit\n");
    git.update_ref_tx(&script)?;
    println!("deleted {name}");
    Ok(())
}
