use anyhow::{bail, Result};

use crate::git::Git;
use crate::memory;

pub fn diff(from: &str, to: &str) -> Result<()> {
    let git = Git::discover()?;
    let subject = git.merge_subject()?;
    let (from_base, from_fix) = recorded(&git, from, subject.as_deref())?;
    let (to_base, to_fix) = recorded(&git, to, subject.as_deref())?;
    print!("{}", git.range_diff(&from_base, &from_fix, &to_base, &to_fix)?);
    Ok(())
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
