//! Confinement: every path a tool argument names is resolved and held inside the root, and a folder
//! is made one level at a time with a link refused at every level.

use super::*;
use sv_frameworks::paths::Canonical;

impl Server {
    /// Resolves a path a tool was given against the root, and refuses anything outside it.
    ///
    /// Canonicalized, so `..` and symlinks are resolved before the check rather than after: a
    /// link inside the root that points outside it lands outside it.
    pub(super) fn app_dir(&self, args: &Value) -> Result<PathBuf> {
        let asked = args.get("path").and_then(Value::as_str).unwrap_or(".");
        let joined = if Path::new(asked).is_absolute() {
            PathBuf::from(asked)
        } else {
            self.root.join(asked)
        };
        // One answer for a path that does not exist and one outside the root, whichever it is: two
        // answers would tell whoever asks, the model or text in the app steering it, which files exist
        // anywhere on this computer (the deep review's improvement 7).
        let refused = || {
            anyhow::anyhow!(
                "{asked} is not a folder inside {}, the folder this server was started for, so it \
                 cannot be read: it is outside that folder, or nothing is there",
                self.root.display()
            )
        };
        let resolved = joined.canonical().map_err(|_| refused())?;
        if !resolved.starts_with(&self.root) {
            return Err(refused());
        }
        anyhow::ensure!(resolved.is_dir(), "{asked} is not a folder");
        // The files read by name: a link among them could name a file outside the root, and a
        // manifest that does not parse is quoted back in the error, a line of whatever it points at
        // with it (the review of 6 October, item 1). Refused as reports and notes refuse a link.
        for name in READ_BY_NAME {
            crate::refuse_link(
                &resolved.join(name),
                "Make it a file of the app's own, and ask again.",
            )?;
            // A pipe under one of these names is read for ever, and with it this server's one
            // thread for answering (the review of 8 October 2026, item 6). Only a plain file is read.
            if let Ok(meta) = std::fs::symlink_metadata(resolved.join(name))
                && !meta.is_file()
                && !meta.is_dir()
            {
                anyhow::bail!(
                    "{name} in {asked} is not an ordinary file (it is a pipe, a device, or a socket), \
                     so it is not read. Make it a file of the app's own, and ask again."
                );
            }
        }
        Ok(resolved)
    }
}

// Why a root is too wide to serve is in the crate `cv mcp` shares with this server, word for word (backlog 0898;
// ADR-166).
pub(super) use sv_frameworks::served::too_wide;

// Making a folder below another one level at a time is in the shared record crate now, word for word, since the
// build-loop record is written that way (backlog 0705, ADR-159).
pub(crate) use av_record::plain::create_below;
#[allow(unused_imports)]
pub(super) use av_record::plain::create_each;
