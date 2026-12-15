use anyhow::{anyhow, bail, Result};
use std::collections::BTreeSet;

use crate::git::{write_tree, BlobFile, Git, StageEntry};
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
    let stages = git.stages()?;
    let unmerged: BTreeSet<String> = stages
        .iter()
        .filter(|entry| entry.stage != 0)
        .map(|entry| entry.path.clone())
        .collect();
    if unmerged.is_empty() {
        bail!("no unresolved merge");
    }
    let ours = git.rev_parse("HEAD")?;
    let mut files = Vec::new();
    for entry in &stages {
        if entry.stage == 0 && !unmerged.contains(&entry.path) {
            files.push(BlobFile {
                path: entry.path.clone(),
                mode: entry.mode.clone(),
                sha: entry.sha.clone(),
            });
        }
    }
    for path in &unmerged {
        if deleted_by_us(&stages, path) {
            continue;
        }
        let bytes = git.read_worktree(path)?.ok_or_else(|| anyhow!("missing {path}"))?;
        let sha = git.hash_object(&bytes)?;
        files.push(BlobFile { path: path.clone(), mode: stage_mode(&stages, path), sha });
    }
    let tree = write_tree(&git, &files)?;
    let message = format!("UNRESOLVED MERGE\n\nName: {name}\nOurs: {ours}\nTheirs: {theirs}\n");
    let mut parents = vec![ours];
    parents.extend(merge_heads);
    let commit = git.commit_tree(&tree, &parents, &message)?;
    git.update_ref(&pending_name, &commit)
}

/// Stage 1 and stage 3, with no stage 2. Git calls this "deleted by us".
fn deleted_by_us(stages: &[StageEntry], path: &str) -> bool {
    let mut base = false;
    let mut ours = false;
    let mut theirs = false;
    for entry in stages {
        if entry.path != path {
            continue;
        }
        match entry.stage {
            1 => base = true,
            2 => ours = true,
            3 => theirs = true,
            _ => {}
        }
    }
    base && theirs && !ours
}

fn stage_mode(stages: &[StageEntry], path: &str) -> String {
    for stage in [2, 3, 1] {
        if let Some(entry) = stages.iter().find(|entry| entry.path == path && entry.stage == stage)
        {
            return entry.mode.clone();
        }
    }
    "100644".to_string()
}
