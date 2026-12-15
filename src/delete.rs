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

const PENDING_PREFIX: &str = "refs/merge-memory/pending/";

pub fn clear_pending() -> Result<()> {
    let git = Git::discover()?;
    let mut pending = Vec::new();
    for (sha, refname) in git.for_each_ref(PENDING_PREFIX)? {
        let Some(name) = refname.strip_prefix(PENDING_PREFIX) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        pending.push((name.to_string(), refname, sha));
    }
    pending.sort_by(|left, right| left.0.cmp(&right.0));
    if pending.is_empty() {
        return Ok(());
    }
    let mut script = String::from("start\n");
    for (_, refname, sha) in &pending {
        script.push_str(&format!("delete {refname} {sha}\n"));
    }
    script.push_str("prepare\ncommit\n");
    git.update_ref_tx(&script)?;
    for (name, _, _) in &pending {
        println!("cleared {name}");
    }
    Ok(())
}
