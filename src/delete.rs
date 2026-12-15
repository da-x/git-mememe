use anyhow::{bail, Result};

use crate::git::Git;
use crate::memory;

pub fn delete(name: &str, prefix: bool) -> Result<()> {
    let git = Git::discover()?;
    let name = memory::resolve_name(name, git.merge_subject()?.as_deref())?;
    if prefix {
        delete_prefix(&git, &name)
    } else {
        delete_one(&git, &name)
    }
}

fn delete_one(git: &Git, name: &str) -> Result<()> {
    let recorded_name = memory::recorded_ref(name);
    let pending_name = memory::pending_ref(name);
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

fn delete_prefix(git: &Git, prefix: &str) -> Result<()> {
    let names: Vec<_> = memory::stored_mememes(&git.for_each_ref("refs/merge-memory")?)
        .into_iter()
        .filter(|item| memory::matches_prefix(&item.name, prefix))
        .collect();
    if names.is_empty() {
        bail!("no such mememe: {prefix}");
    }
    let mut script = String::from("start\n");
    for item in &names {
        if let Some(sha) = &item.recorded {
            script.push_str(&format!("delete {} {sha}\n", memory::recorded_ref(&item.name)));
        }
        if let Some(sha) = &item.pending {
            script.push_str(&format!("delete {} {sha}\n", memory::pending_ref(&item.name)));
        }
    }
    script.push_str("prepare\ncommit\n");
    git.update_ref_tx(&script)?;
    for item in &names {
        println!("deleted {}", item.name);
    }
    Ok(())
}
