use anyhow::{anyhow, bail, Result};

use crate::git::Git;
use crate::memory;

pub fn record(name: &str, staged: bool) -> Result<()> {
    let git = Git::discover()?;
    let name = memory::resolve_name(name, git.merge_subject()?.as_deref())?;
    let pending_name = memory::pending_ref(&name);
    let pending = git.try_rev(&pending_name)?.ok_or_else(|| anyhow!("no snapshot for {name}"))?;
    let tree = if staged { staged_tree(&git)? } else { finished_tree(&git)? };
    let message = format!("RESOLUTION\n\nName: {name}\n");
    let link = git.commit_tree(&tree, &[pending.clone()], &message)?;
    let script = format!(
        "start\nupdate {} {link}\ndelete {pending_name} {pending}\nprepare\ncommit\n",
        memory::recorded_ref(&name)
    );
    git.update_ref_tx(&script)
}

fn finished_tree(git: &Git) -> Result<String> {
    if !git.porcelain()?.is_empty() {
        bail!("worktree is not clean");
    }
    git.try_rev("HEAD^{commit}")?.ok_or_else(|| anyhow!("HEAD is not a commit"))?;
    git.rev_parse("HEAD^{tree}")
}

fn staged_tree(git: &Git) -> Result<String> {
    if git.try_rev("HEAD^{commit}")?.is_none() {
        bail!("HEAD is not a commit");
    }
    if git.merge_heads()?.is_empty() {
        bail!("no merge in progress");
    }
    if git.stages()?.iter().any(|entry| entry.stage != 0) {
        bail!("unmerged paths");
    }
    if !git.worktree_matches_index()? {
        bail!("unstaged changes");
    }
    if git.has_untracked()? {
        bail!("untracked files");
    }
    git.write_tree()
}
