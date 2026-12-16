use anyhow::{bail, Result};

use crate::git::Git;
use crate::memory::{self, Stored};

pub fn copy(from: &str, to: &str, prefix: bool, force: bool) -> Result<()> {
    let git = Git::discover()?;
    let subject = git.merge_subject()?;
    let from = memory::resolve_name(from, subject.as_deref())?;
    let to = memory::resolve_name(to, subject.as_deref())?;
    if prefix {
        return copy_prefix(&git, &from, &to, force);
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
    let dest_recorded = git.try_rev(&to_recorded)?;
    let dest_pending = git.try_rev(&to_pending)?;
    if !force && (dest_recorded.is_some() || dest_pending.is_some()) {
        bail!("mememe exists: {to}");
    }
    let lines = ref_lines(
        &to_recorded,
        recorded.as_deref(),
        dest_recorded.as_deref(),
        &to_pending,
        pending.as_deref(),
        dest_pending.as_deref(),
    );
    let existing = git.for_each_ref("refs/merge-memory")?;
    if lines.iter().any(|line| line.writes && blocks_ref(&existing, &line.refname)) {
        bail!("prefix conflict: {to}");
    }
    git.update_ref_tx(&transaction(&lines))?;
    println!("copied {from} to {to}");
    Ok(())
}

fn copy_prefix(git: &Git, from: &str, to: &str, force: bool) -> Result<()> {
    let existing = git.for_each_ref("refs/merge-memory")?;
    let stored = memory::stored_mememes(&existing);
    let matches: Vec<&Stored> =
        stored.iter().filter(|item| memory::matches_prefix(&item.name, from)).collect();
    if matches.is_empty() {
        bail!("no such mememe: {from}");
    }
    if from == to {
        bail!("same name: {from}");
    }
    let pairs: Vec<(&Stored, String)> = matches
        .iter()
        .map(|item| (*item, memory::rewrite_prefix(&item.name, from, to)))
        .collect();
    let mut lines = Vec::new();
    for (item, dest) in &pairs {
        let found = stored.iter().find(|item| item.name == *dest);
        if !force && found.is_some() {
            bail!("mememe exists: {dest}");
        }
        let (dest_recorded, dest_pending) = dest_refs(found);
        lines.extend(ref_lines(
            &memory::recorded_ref(dest),
            item.recorded.as_deref(),
            dest_recorded,
            &memory::pending_ref(dest),
            item.pending.as_deref(),
            dest_pending,
        ));
    }
    for line in &lines {
        if line.writes && blocks_ref(&existing, &line.refname) {
            bail!("prefix conflict: {}", dest_name_for(&pairs, &line.refname));
        }
    }
    git.update_ref_tx(&transaction(&lines))?;
    for (item, dest) in &pairs {
        println!("copied {} to {dest}", item.name);
    }
    Ok(())
}

fn dest_name_for(pairs: &[(&Stored, String)], refname: &str) -> String {
    pairs
        .iter()
        .find(|(_, dest)| {
            memory::recorded_ref(dest) == refname || memory::pending_ref(dest) == refname
        })
        .map(|(_, dest)| dest.clone())
        .unwrap_or_default()
}

struct RefLine {
    refname: String,
    command: String,
    writes: bool,
}

fn ref_lines(
    recorded_ref: &str,
    source_recorded: Option<&str>,
    dest_recorded: Option<&str>,
    pending_ref: &str,
    source_pending: Option<&str>,
    dest_pending: Option<&str>,
) -> Vec<RefLine> {
    let mut lines = Vec::new();
    push_ref(&mut lines, recorded_ref, source_recorded, dest_recorded);
    push_ref(&mut lines, pending_ref, source_pending, dest_pending);
    lines
}

fn push_ref(lines: &mut Vec<RefLine>, refname: &str, source: Option<&str>, dest: Option<&str>) {
    let (command, writes) = match (source, dest) {
        (Some(sha), Some(old)) => (format!("update {refname} {sha} {old}"), true),
        (Some(sha), None) => (format!("create {refname} {sha}"), true),
        (None, Some(old)) => (format!("delete {refname} {old}"), false),
        (None, None) => return,
    };
    lines.push(RefLine { refname: refname.to_string(), command, writes });
}

fn dest_refs(found: Option<&Stored>) -> (Option<&str>, Option<&str>) {
    match found {
        Some(item) => (item.recorded.as_deref(), item.pending.as_deref()),
        None => (None, None),
    }
}

fn blocks_ref(existing: &[(String, String)], refname: &str) -> bool {
    existing.iter().any(|(_, name)| name != refname && ref_prefix(name, refname))
}

fn transaction(lines: &[RefLine]) -> String {
    let mut script = String::from("start\n");
    for line in lines {
        script.push_str(&line.command);
        script.push('\n');
    }
    script.push_str("prepare\ncommit\n");
    script
}

/// True when one ref is stored under the other. Git cannot hold both.
fn ref_prefix(left: &str, right: &str) -> bool {
    let left = format!("{left}/");
    let right = format!("{right}/");
    left.starts_with(&right) || right.starts_with(&left)
}
