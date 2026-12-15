use anyhow::{bail, Result};

use crate::git::Git;
use crate::memory;

pub fn show(args: &[String]) -> Result<()> {
    let git = Git::discover()?;
    let (name, options, paths) = split_args(args)?;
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
    print!("{}", git.diff_commits(&parents[0], &recorded, &options, &paths)?);
    Ok(())
}

/// The mememe name is the first argument that does not start with `-`.
/// Flags go to `git diff` before the two commits. A `--` and anything after it are pathspecs.
fn split_args(args: &[String]) -> Result<(&str, Vec<&str>, Vec<&str>)> {
    let Some(index) = args.iter().position(|arg| !arg.starts_with('-')) else {
        bail!("missing name");
    };
    let mut options = Vec::new();
    let mut paths = Vec::new();
    let mut paths_started = false;
    for (i, arg) in args.iter().enumerate() {
        if i == index {
            continue;
        }
        if arg == "--" {
            paths_started = true;
            paths.push(arg.as_str());
            continue;
        }
        if paths_started || (i > index && !arg.starts_with('-')) {
            paths.push(arg.as_str());
        } else {
            options.push(arg.as_str());
        }
    }
    Ok((args[index].as_str(), options, paths))
}
