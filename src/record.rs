use anyhow::{anyhow, bail, Result};

use crate::git::Git;
use crate::memory;

pub fn record(name: &str) -> Result<()> {
    memory::validate_name(name)?;
    let git = Git::discover()?;
    let pending_name = memory::pending_ref(name);
    let pending = git.try_rev(&pending_name)?.ok_or_else(|| anyhow!("no snapshot for {name}"))?;
    if !git.porcelain()?.is_empty() {
        bail!("worktree is not clean");
    }
    let head = git.try_rev("HEAD^{commit}")?.ok_or_else(|| anyhow!("HEAD is not a commit"))?;
    let tree = git.rev_parse("HEAD^{tree}")?;
    let message = format!("RESOLUTION\n\nName: {name}\n");
    let link = git.commit_tree(&tree, &[pending.clone(), head], &message)?;
    let script = format!(
        "start\nupdate {} {link}\ndelete {pending_name} {pending}\nprepare\ncommit\n",
        memory::recorded_ref(name)
    );
    git.update_ref_tx(&script)
}
