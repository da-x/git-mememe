use anyhow::{anyhow, bail, Result};

use crate::git::Git;
use crate::memory;

pub fn record(name: &str, staged: bool) -> Result<()> {
    memory::validate_name(name)?;
    let git = Git::discover()?;
    let pending_name = memory::pending_ref(name);
    let pending = git.try_rev(&pending_name)?.ok_or_else(|| anyhow!("no snapshot for {name}"))?;
    let result = if staged { staged_merge(&git)? } else { finished_head(&git)? };
    let tree = git.rev_parse(&format!("{result}^{{tree}}"))?;
    let message = format!("RESOLUTION\n\nName: {name}\n");
    let link = git.commit_tree(&tree, &[pending.clone(), result], &message)?;
    let script = format!(
        "start\nupdate {} {link}\ndelete {pending_name} {pending}\nprepare\ncommit\n",
        memory::recorded_ref(name)
    );
    git.update_ref_tx(&script)
}

fn finished_head(git: &Git) -> Result<String> {
    if !git.porcelain()?.is_empty() {
        bail!("worktree is not clean");
    }
    git.try_rev("HEAD^{commit}")?.ok_or_else(|| anyhow!("HEAD is not a commit"))
}

fn staged_merge(git: &Git) -> Result<String> {
    let head = git.try_rev("HEAD^{commit}")?.ok_or_else(|| anyhow!("HEAD is not a commit"))?;
    let merge_heads = merge_heads(git)?;
    if merge_heads.is_empty() {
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
    let message = merge_message(git)?;
    let tree = git.write_tree()?;
    let mut parents = vec![head];
    parents.extend(merge_heads);
    git.commit_tree(&tree, &parents, &message)
}

fn merge_heads(git: &Git) -> Result<Vec<String>> {
    let Some(text) = git.read_git_file("MERGE_HEAD")? else {
        return Ok(Vec::new());
    };
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect())
}

fn merge_message(git: &Git) -> Result<String> {
    let raw = git.read_git_file("MERGE_MSG")?.unwrap_or_default();
    let message = git.strip_comments(&raw)?;
    if message.trim().is_empty() {
        bail!("empty merge message");
    }
    Ok(message)
}
