use anyhow::{bail, Result};

use crate::git::Git;
use crate::memory;

pub fn show(name: &str) -> Result<()> {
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
    let parents = git.parents(&recorded)?;
    if parents.len() != 1 {
        bail!("corrupt mememe: {name}");
    }
    print!("{}", git.diff_commits(&parents[0], &recorded)?);
    Ok(())
}
