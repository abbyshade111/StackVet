//! What an app's health path answered with, when it was never an answer `sv` could take for a page (backlog 1086). An
//! app that answers every request with 400 was said "never to have answered", and sent the person to look at where it
//! listens; it was up, and turning `sv` away by name.

/// The statuses of the last request to the health path that got any answer: the app's own, and the one the redirects
/// it sent ended in, which is the same when it sent none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HealthAnswer {
    pub first: u16,
    pub last: u16,
}

impl HealthAnswer {
    /// Read from what `wget -S` prints: each answer's status line and headers, indented by two spaces. Only the number
    /// is kept, never the app's words. A line indented further is the rest of a header, not an answer.
    pub(crate) fn read(printed: &str) -> Option<HealthAnswer> {
        let mut statuses = printed.lines().filter_map(|line| {
            let answer = line.strip_prefix("  HTTP/")?;
            let status = answer.split_whitespace().nth(1)?;
            (status.len() == 3)
                .then(|| status.parse().ok())
                .flatten()
                .filter(|s| (200..600).contains(s))
        });
        let first = statuses.next()?;
        Some(HealthAnswer {
            first,
            last: statuses.next_back().unwrap_or(first),
        })
    }

    fn redirected(self) -> bool {
        (300..400).contains(&self.first)
    }

    /// "answered with an error, 400, and never with a page", for after "its health path".
    pub(crate) fn said(self) -> String {
        if self.redirected() {
            let ended = if self.last >= 400 {
                format!(" (it ended in {})", self.last)
            } else {
                String::new()
            };
            return format!(
                "answered with a redirect, {}, and following it never reached a page{ended}",
                self.first
            );
        }
        if self.first < 300 {
            return format!(
                "answered with {}, and the answer could not be read to its end",
                self.first
            );
        }
        format!(
            "answered with an error, {}, and never with a page",
            self.first
        )
    }

    /// Whether the app itself failed, so that its own output says more than the status does.
    pub(crate) fn failed_inside(self) -> bool {
        self.last >= 500
    }

    /// What to look at, by the status it ended in.
    pub(crate) fn advice(self) -> &'static str {
        match self.last {
            400 | 421 => {
                "One common cause: some apps answer only to the host names they know, and `sv` asks this one by a name it \
                 makes anew for each run. In Django the list is `ALLOWED_HOSTS`. Have the app read it from a variable, \
                 and give the copy `sv` runs a list that takes any name, under `[stack.run] env`; the app as it is \
                 shipped keeps its own."
            }
            401 => {
                "The health path asks who is there. Name one that anybody may ask for without signing in, as `health` \
                 under `[stack.run]`."
            }
            403 => {
                "Two common causes: the health path is not for a stranger, and then one that is goes in `health` under \
                 `[stack.run]`; or the app answers only to the host names it knows (in Rails, `config.hosts`), and `sv` \
                 asks it by a name it makes anew for each run. Have the app read that list from a variable, and give the \
                 copy `sv` runs one that takes any name, under `[stack.run] env`; the app as it is shipped keeps its own."
            }
            404 | 410 => {
                "Nothing is at that path. Name one the app answers with a page, as `health` under `[stack.run]`."
            }
            300..=399 => {
                "One common cause: an app that sends every request to https:// (in Django, `SECURE_SSL_REDIRECT`; in \
                 Rails, `force_ssl`), which `sv` cannot follow, since it asks over plain http on the fenced network. \
                 Have the app read that from a variable, and turn it off for the copy `sv` runs only, under \
                 `[stack.run] env`; the app as it is shipped keeps it on."
            }
            500..=599 => {
                "The app's own output, above, is where to look: the error is one of its own."
            }
            _ => "Name a path the app answers with a page, as `health` under `[stack.run]`.",
        }
    }
}

#[cfg(test)]
#[path = "health_answer_tests.rs"]
mod health_answer_tests;
