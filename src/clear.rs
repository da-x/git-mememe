use anyhow::Result;

use crate::git::Git;

const PENDING_PREFIX: &str = "refs/merge-memory/pending/";

pub fn pending() -> Result<()> {
    let git = Git::discover()?;
    let mut pending = Vec::new();
    for (sha, refname) in git.for_each_ref(PENDING_PREFIX)? {
        let Some(name) = refname.strip_prefix(PENDING_PREFIX) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        pending.push((name.to_string(), refname, sha));
    }
    pending.sort_by(|left, right| left.0.cmp(&right.0));
    if pending.is_empty() {
        return Ok(());
    }
    let mut script = String::from("start\n");
    for (_, refname, sha) in &pending {
        script.push_str(&format!("delete {refname} {sha}\n"));
    }
    script.push_str("prepare\ncommit\n");
    git.update_ref_tx(&script)?;
    for (name, _, _) in &pending {
        println!("cleared {name}");
    }
    Ok(())
}
