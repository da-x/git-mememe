use anyhow::{bail, Result};

use crate::conflict::{is_binary, neutralize_base_markers};
use crate::git::{is_absent, Git};
use crate::memory;

pub fn diff(from: &str, to: &str) -> Result<()> {
    let git = Git::discover()?;
    let subject = git.merge_subject()?;
    let (from_base, from_fix) = recorded(&git, from, subject.as_deref())?;
    let (to_base, to_fix) = recorded(&git, to, subject.as_deref())?;
    let (from_base, from_fix) = neutralize_pair(&git, &from_base, &from_fix)?;
    let (to_base, to_fix) = neutralize_pair(&git, &to_base, &to_fix)?;
    print!("{}", git.range_diff(&from_base, &from_fix, &to_base, &to_fix)?);
    Ok(())
}

/// Range endpoints whose changed snapshot blobs have `||||||| <hex>` rewritten to `|||||||`.
fn neutralize_pair(git: &Git, snapshot: &str, fix: &str) -> Result<(String, String)> {
    let mut replacements = Vec::new();
    for change in git.diff_raw(snapshot, fix, &[])? {
        if is_absent(&change.old_sha) || change.old_mode == "160000" {
            continue;
        }
        let Some(sha) = neutralized_blob(git, &change.old_sha)? else {
            continue;
        };
        replacements.push((change.old_mode, sha, change.path));
    }
    if replacements.is_empty() {
        return Ok((snapshot.to_string(), fix.to_string()));
    }
    let snapshot_tree = git.rev_parse(&format!("{snapshot}^{{tree}}"))?;
    let normalized_tree = git.tree_replacing_blobs(&snapshot_tree, &replacements)?;
    let normalized = git.commit_tree(&normalized_tree, &[], "neutralized snapshot\n")?;
    let fix_tree = git.rev_parse(&format!("{fix}^{{tree}}"))?;
    let message = git.commit_message(fix)?;
    let synthetic = git.commit_tree(&fix_tree, &[normalized.clone()], &message)?;
    Ok((normalized, synthetic))
}

fn neutralized_blob(git: &Git, sha: &str) -> Result<Option<String>> {
    let bytes = git.blob(sha)?;
    if is_binary(&bytes) || !bytes.windows(8).any(|window| window == b"||||||| ") {
        return Ok(None);
    }
    let rewritten = neutralize_base_markers(&bytes);
    if rewritten == bytes {
        return Ok(None);
    }
    Ok(Some(git.hash_object(&rewritten)?))
}

fn recorded(git: &Git, name: &str, subject: Option<&str>) -> Result<(String, String)> {
    let name = memory::resolve_name(name, subject)?;
    let fix = match git.try_rev(&memory::recorded_ref(&name))? {
        Some(sha) => sha,
        None => {
            if git.try_rev(&memory::pending_ref(&name))?.is_some() {
                bail!("not recorded: {name}");
            }
            bail!("no such mememe: {name}");
        }
    };
    let parents = git.parents(&fix)?;
    if parents.len() != 1 {
        bail!("corrupt mememe: {name}");
    }
    Ok((parents[0].clone(), fix))
}
