use anyhow::{bail, Result};

use crate::git::Git;
use crate::memory;

pub fn rename(from: &str, to: &str) -> Result<()> {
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
    let mut moves = Vec::new();
    if let Some(sha) = recorded {
        moves.push(Move { from: from_recorded, to: to_recorded, sha });
    }
    if let Some(sha) = pending {
        moves.push(Move { from: from_pending, to: to_pending, sha });
    }
    if moves.iter().any(|item| ref_prefix(&item.from, &item.to)) {
        move_via_scratch(&git, &moves)?;
    } else {
        direct(&git, &moves)?;
    }
    println!("renamed {from} to {to}");
    Ok(())
}

struct Move {
    from: String,
    to: String,
    sha: String,
}

fn direct(git: &Git, moves: &[Move]) -> Result<()> {
    let mut lines = Vec::new();
    for item in moves {
        lines.push(format!("delete {} {}", item.from, item.sha));
        lines.push(format!("create {} {}", item.to, item.sha));
    }
    ref_transaction(git, &lines)
}

/// Git refuses to create a ref in a transaction that still contains a ref under it.
fn ref_prefix(left: &str, right: &str) -> bool {
    let left = format!("{left}/");
    let right = format!("{right}/");
    left.starts_with(&right) || right.starts_with(&left)
}

fn move_via_scratch(git: &Git, moves: &[Move]) -> Result<()> {
    let scratch = scratch_name(git)?;
    let mut away = Vec::new();
    let mut parked = Vec::new();
    for item in moves {
        let temp = scratch_ref(&scratch, &item.from);
        away.push(format!("delete {} {}", item.from, item.sha));
        away.push(format!("create {temp} {}", item.sha));
        parked.push(Move { from: temp, to: item.to.clone(), sha: item.sha.clone() });
    }
    ref_transaction(git, &away)?;
    if let Err(err) = direct(git, &parked) {
        let mut back = Vec::new();
        for (item, original) in parked.iter().zip(moves) {
            back.push(Move {
                from: item.from.clone(),
                to: original.from.clone(),
                sha: item.sha.clone(),
            });
        }
        let _ = direct(git, &back);
        return Err(err);
    }
    Ok(())
}

fn scratch_ref(scratch: &str, original: &str) -> String {
    if original.starts_with("refs/merge-memory/pending/") {
        memory::pending_ref(scratch)
    } else {
        memory::recorded_ref(scratch)
    }
}

fn scratch_name(git: &Git) -> Result<String> {
    let pid = std::process::id();
    for n in 0..100 {
        let name =
            if n == 0 { format!("rename-tmp-{pid}") } else { format!("rename-tmp-{pid}-{n}") };
        if git.try_rev(&memory::recorded_ref(&name))?.is_none()
            && git.try_rev(&memory::pending_ref(&name))?.is_none()
        {
            return Ok(name);
        }
    }
    bail!("rename is busy");
}

fn ref_transaction(git: &Git, lines: &[String]) -> Result<()> {
    let mut script = String::from("start\n");
    for line in lines {
        script.push_str(line);
        script.push('\n');
    }
    script.push_str("prepare\ncommit\n");
    git.update_ref_tx(&script)
}
