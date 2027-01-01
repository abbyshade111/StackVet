//! When a list `sv` writes was made, its serial number, and the commit it was made from (ADR-183, backlog 1021 and 1023).

use anyhow::{Context, Result};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use sv_check::list_file::Made;

/// For a list printed now.
pub fn now(app_dir: &Path) -> Result<Made> {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .context("this computer's clock is set to before 1970, so the list cannot be dated")?;
    at(app_dir, crate::bundle::utc_time(seconds))
}

/// For a list written with a report, at the report's own time: `at`, as `2026-12-29T18:02:11Z`.
pub fn at(app_dir: &Path, at: String) -> Result<Made> {
    Made::new(at, app_dir, env!("SV_VERSION"))
        .map_err(|e| anyhow::anyhow!("could not make the list's serial number: {e}"))
}
