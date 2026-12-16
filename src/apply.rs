use anyhow::{bail, Result};

use crate::conflict::{is_binary, same_conflict_text};
use crate::git::{is_absent, Git, RawDiff};
use crate::memory;

pub fn apply(name: &str, force: bool, paths: &[String]) -> Result<bool> {
    let git = Git::discover()?;
    let name = memory::resolve_name(name, git.merge_subject()?.as_deref())?;
    let recorded = match git.try_rev(&memory::recorded_ref(&name))? {
        Some(sha) => sha,
        None => {
            if git.try_rev(&memory::pending_ref(&name))?.is_some() {
                bail!("not recorded: {name}");
            }
            bail!("no such mememe: {name}");
        }
    };
    if !force && git.try_rev("MERGE_HEAD")?.is_none() {
        bail!("no merge in progress; pass --force to apply anyway");
    }
    let parents = git.parents(&recorded)?;
    if parents.len() != 1 {
        bail!("corrupt mememe: {name}");
    }
    let path_refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let mut diffs = git.diff_raw(&parents[0], &recorded, &path_refs)?;
    diffs.sort_by(|left, right| left.path.cmp(&right.path));
    let mut clean = true;
    for diff in &diffs {
        match replay(&git, diff)? {
            Replay::Applied => println!("{} applied", diff.path),
            Replay::Conflict => {
                println!("{} conflict", diff.path);
                clean = false;
            }
            Replay::Binary => {
                println!("{} binary", diff.path);
                clean = false;
            }
        }
    }
    Ok(clean)
}

enum Replay {
    Applied,
    Conflict,
    Binary,
}

fn replay(git: &Git, diff: &RawDiff) -> Result<Replay> {
    let base = git.blob(&diff.old_sha)?;
    let theirs = git.blob(&diff.new_sha)?;
    let ours = git.read_worktree(&diff.path)?.unwrap_or_default();
    if is_binary(&base) || is_binary(&theirs) || is_binary(&ours) {
        return Ok(Replay::Binary);
    }
    let result = if ours == base || same_conflict_text(&ours, &base) {
        theirs
    } else if theirs == base {
        ours
    } else {
        match git.merge_file(&ours, &base, &theirs)? {
            Some(bytes) => bytes,
            None => return Ok(Replay::Conflict),
        }
    };
    if is_absent(&diff.new_sha) && result.is_empty() {
        git.remove_worktree(&diff.path)?;
    } else {
        let mode = if result == git.blob(&diff.new_sha)? { &diff.new_mode } else { &diff.old_mode };
        git.write_worktree(&diff.path, &result, mode)?;
    }
    Ok(Replay::Applied)
}
