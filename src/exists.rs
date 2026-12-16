use anyhow::Result;

use crate::git::Git;
use crate::memory;

/// Whether a recorded fix for `name` is stored. A pending snapshot does not count.
pub fn exists(name: &str) -> Result<bool> {
    let git = Git::discover()?;
    let name = memory::resolve_name(name, git.merge_subject()?.as_deref())?;
    Ok(git.try_rev(&memory::recorded_ref(&name))?.is_some())
}
