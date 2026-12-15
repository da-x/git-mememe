use anyhow::{bail, Result};

use crate::git::Git;
use crate::memory;

pub fn copy(from: &str, to: &str, prefix: bool) -> Result<()> {
    let git = Git::discover()?;
    let subject = git.merge_subject()?;
    let from = memory::resolve_name(from, subject.as_deref())?;
    let to = memory::resolve_name(to, subject.as_deref())?;
    if prefix {
        return copy_prefix(&git, &from, &to);
    }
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

fn copy_prefix(git: &Git, from: &str, to: &str) -> Result<()> {
    let existing = git.for_each_ref("refs/merge-memory")?;
    let stored = memory::stored_mememes(&existing);
    let matches: Vec<_> =
        stored.iter().filter(|item| memory::matches_prefix(&item.name, from)).collect();
    if matches.is_empty() {
        bail!("no such mememe: {from}");
    }
    if from == to {
        bail!("same name: {from}");
    }
    let pairs: Vec<_> = matches
        .iter()
        .map(|item| (item, memory::rewrite_prefix(&item.name, from, to)))
        .collect();
    for (_, dest) in &pairs {
        if stored.iter().any(|item| item.name == *dest) {
            bail!("mememe exists: {dest}");
        }
    }
    let mut creates = Vec::new();
    for (item, dest) in &pairs {
        if let Some(sha) = &item.recorded {
            creates.push((memory::recorded_ref(dest), sha.clone(), dest.clone()));
        }
        if let Some(sha) = &item.pending {
            creates.push((memory::pending_ref(dest), sha.clone(), dest.clone()));
        }
    }
    for (new_ref, _, dest) in &creates {
        if existing.iter().any(|(_, name)| ref_prefix(name, new_ref)) {
            bail!("prefix conflict: {dest}");
        }
    }
    let mut script = String::from("start\n");
    for (name, sha, _) in &creates {
        script.push_str(&format!("create {name} {sha}\n"));
    }
    script.push_str("prepare\ncommit\n");
    git.update_ref_tx(&script)?;
    for (item, dest) in &pairs {
        println!("copied {} to {dest}", item.name);
    }
    Ok(())
}

/// True when one ref is stored under the other. Git cannot hold both.
fn ref_prefix(left: &str, right: &str) -> bool {
    let left = format!("{left}/");
    let right = format!("{right}/");
    left.starts_with(&right) || right.starts_with(&left)
}
