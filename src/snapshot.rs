use anyhow::{anyhow, bail, Context, Result};
use std::path::Path;

use crate::git::Git;
use crate::memory;

pub fn snapshot(name: &str, force: bool) -> Result<()> {
    let git = Git::discover()?;
    let name = memory::resolve_name(name, git.merge_subject()?.as_deref())?;
    let pending_name = memory::pending_ref(&name);
    if !force && git.try_rev(&pending_name)?.is_some() {
        bail!("snapshot exists: {name}");
    }
    let merge_heads = git.merge_heads()?;
    let Some(theirs) = merge_heads.first().cloned() else {
        bail!("no merge in progress");
    };
    let tree = snapshot_tree(&git)?;
    let ours = git.rev_parse("HEAD")?;
    let message = format!("UNRESOLVED MERGE\n\nName: {name}\nOurs: {ours}\nTheirs: {theirs}\n");
    let mut parents = vec![ours];
    parents.extend(merge_heads);
    let commit = git.commit_tree(&tree, &parents, &message)?;
    git.update_ref(&pending_name, &commit)
}

/// The merge index, with each conflict replaced by the worktree bytes.
/// Deleted-by-us paths are dropped. The on-disk index is not written.
fn snapshot_tree(git: &Git) -> Result<String> {
    let repo = git2::Repository::open(git.root())?;
    let mut index = repo.index()?;
    if !index.has_conflicts() {
        bail!("no unresolved merge");
    }
    let conflicts = conflict_paths(&index)?;
    for conflict in conflicts {
        let path = Path::new(&conflict.path);
        if conflict.deleted_by_us {
            index.remove_path(path)?;
            continue;
        }
        let bytes = git
            .read_worktree(&conflict.path)?
            .ok_or_else(|| anyhow!("missing {}", conflict.path))?;
        index.remove_path(path)?;
        index.add_frombuffer(&stage_entry(&conflict.path, conflict.mode), &bytes)?;
    }
    Ok(index.write_tree()?.to_string())
}

struct ConflictPath {
    path: String,
    mode: u32,
    deleted_by_us: bool,
}

fn conflict_paths(index: &git2::Index) -> Result<Vec<ConflictPath>> {
    let mut conflicts = Vec::new();
    for conflict in index.conflicts()? {
        let conflict = conflict?;
        let source = conflict
            .our
            .as_ref()
            .or(conflict.their.as_ref())
            .or(conflict.ancestor.as_ref())
            .context("empty conflict")?;
        let path = String::from_utf8(source.path.clone()).context("conflict path")?;
        let deleted_by_us =
            conflict.ancestor.is_some() && conflict.our.is_none() && conflict.their.is_some();
        let mode = conflict
            .our
            .as_ref()
            .or(conflict.their.as_ref())
            .or(conflict.ancestor.as_ref())
            .map(|entry| entry.mode)
            .unwrap_or(0o100644);
        conflicts.push(ConflictPath { path, mode, deleted_by_us });
    }
    Ok(conflicts)
}

fn stage_entry(path: &str, mode: u32) -> git2::IndexEntry {
    git2::IndexEntry {
        ctime: git2::IndexTime::new(0, 0),
        mtime: git2::IndexTime::new(0, 0),
        dev: 0,
        ino: 0,
        mode,
        uid: 0,
        gid: 0,
        file_size: 0,
        id: git2::Oid::ZERO_SHA1,
        flags: 0,
        flags_extended: 0,
        path: path.as_bytes().to_vec(),
    }
}
