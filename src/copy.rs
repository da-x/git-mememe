use anyhow::{bail, Result};

use crate::git::Git;
use crate::memory;

pub fn copy(from: &str, to: &str) -> Result<()> {
    let git = Git::discover()?;
    let subject = git.merge_subject()?;
    let from = memory::resolve_name(from, subject.as_deref())?;
    let to = memory::resolve_name(to, subject.as_deref())?;
    let from_recorded = memory::recorded_ref(&from);
    let from_pending = memory::pending_ref(&from);
    let recorded = git.try_rev(&from_recorded)?;
    let pending = git.try_rev(&from_pending)?;
    if recorded.is_none() && pending.is_none() {
        bail!("no such mememe: {from}");
    }
    if from == to {
        bail!("same name: {from}");
    }
    let to_recorded = memory::recorded_ref(&to);
    let to_pending = memory::pending_ref(&to);
    if git.try_rev(&to_recorded)?.is_some() || git.try_rev(&to_pending)?.is_some() {
        bail!("mememe exists: {to}");
    }
    let mut creates = Vec::new();
    if let Some(sha) = recorded {
        creates.push((to_recorded, sha));
    }
    if let Some(sha) = pending {
        creates.push((to_pending, sha));
    }
    let existing = git.for_each_ref("refs/merge-memory")?;
    for (new_ref, _) in &creates {
        if existing.iter().any(|(_, name)| ref_prefix(name, new_ref)) {
            bail!("prefix conflict: {to}");
        }
    }
    let mut script = String::from("start\n");
    for (name, sha) in &creates {
        script.push_str(&format!("create {name} {sha}\n"));
    }
    script.push_str("prepare\ncommit\n");
    git.update_ref_tx(&script)?;
    println!("copied {from} to {to}");
    Ok(())
}

/// True when one ref is stored under the other. Git cannot hold both.
fn ref_prefix(left: &str, right: &str) -> bool {
    let left = format!("{left}/");
    let right = format!("{right}/");
    left.starts_with(&right) || right.starts_with(&left)
}
