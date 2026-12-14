use anyhow::{anyhow, bail, Result};

use crate::git::{CommitData, Git};

pub fn fixup() -> Result<()> {
    let git = Git::discover()?;
    for (sha, refname) in git.for_each_ref("refs/merge-memory")? {
        let Some(label) = label(&refname) else { continue };
        let rewritten = rewrite(&git, &sha)?;
        if rewritten != sha {
            git.update_ref(&refname, &rewritten)?;
            println!("fixed {label}");
        }
    }
    Ok(())
}

fn label(refname: &str) -> Option<String> {
    if let Some(name) = refname.strip_prefix("refs/merge-memory/pending/") {
        if name.is_empty() || name.contains('/') {
            return None;
        }
        return Some(format!("pending {name}"));
    }
    let name = refname.strip_prefix("refs/merge-memory/")?;
    if name.is_empty() || name.contains('/') {
        return None;
    }
    Some(name.to_string())
}

fn rewrite(git: &Git, sha: &str) -> Result<String> {
    let commit = git.read_commit(sha)?;
    match subject(&commit) {
        "UNRESOLVED MERGE" => rewrite_unresolved(git, &commit),
        "RESOLUTION" => rewrite_resolution(git, &commit),
        _ => bail!("unrecognized mememe: {sha}"),
    }
}

fn rewrite_unresolved(git: &Git, commit: &CommitData) -> Result<String> {
    if commit.parents.len() >= 2 {
        return Ok(commit.sha.clone());
    }
    let parents = merge_parents(&commit.message, &commit.sha)?;
    for parent in &parents {
        if git.try_rev(&format!("{parent}^{{commit}}"))?.is_none() {
            bail!("missing parent {parent} of {}", commit.sha);
        }
    }
    git.recommit(commit, &parents)
}

fn rewrite_resolution(git: &Git, commit: &CommitData) -> Result<String> {
    let unresolved_sha = commit.parents.first().ok_or_else(|| anyhow!("corrupt mememe"))?;
    let unresolved = git.read_commit(unresolved_sha)?;
    if subject(&unresolved) != "UNRESOLVED MERGE" {
        bail!("corrupt mememe");
    }
    let fixed = rewrite_unresolved(git, &unresolved)?;
    if commit.parents.len() == 1 && fixed == *unresolved_sha {
        return Ok(commit.sha.clone());
    }
    git.recommit(commit, &[fixed])
}

fn merge_parents(message: &str, sha: &str) -> Result<Vec<String>> {
    let mut ours = None;
    let mut theirs = Vec::new();
    for line in message.lines() {
        if let Some(value) = line.strip_prefix("Ours: ") {
            ours = Some(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("Theirs: ") {
            let value = value.trim();
            if !value.is_empty() {
                theirs.push(value.to_string());
            }
        }
    }
    let Some(ours) = ours else { bail!("missing ours in {sha}") };
    if theirs.is_empty() {
        bail!("missing theirs in {sha}");
    }
    let mut parents = vec![ours];
    parents.extend(theirs);
    Ok(parents)
}

fn subject(commit: &CommitData) -> &str {
    commit.message.lines().next().unwrap_or("")
}
