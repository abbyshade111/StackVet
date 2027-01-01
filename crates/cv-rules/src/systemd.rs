//! systemd's services (backlog 1053): who each runs as.
//!
//! - [`SERVICE_ROOT`]: a service of the computer's runs as root.
//!
//! A unit file is read as systemd 255 reads it (`src/shared/conf-parser.c` and `src/core/load-fragment.c`, read on
//! 30 December 2026): a setting written again takes the place of the first, an empty one takes it back, a line that ends in
//! `\` goes on in the next, and the names are told apart by the case of their letters. The drop-ins beside a service
//! (`shop.service.d/user.conf`) are applied to it in systemd's order. What the computer it runs on adds is in no file here.

use crate::defaults::{Table, Version};
use crate::outcome::{Assessed, Outcome, Place, Rule};
use crate::terraform_source::{Doubt, doubted, read_past};
use crate::unit::Layer;
use crate::{Folder, InPart};
use sv_core::Severity;

pub const SERVICE_ROOT: Rule = Rule {
    id: "cv.service-root",
    setting: "User",
    // No ASVS 5.0 requirement asks this of a service, as none asks it of a container (`rules::CONTAINER_ROOT`). V13.2.2 is
    // of the accounts used between an app's parts, and not of who a part runs as.
    requirement_ids: &[],
    cwe: &["CWE-250"],
    severity: Severity::Medium,
    title: "A systemd service runs as root",
    impact: "Whoever takes over the program the service starts holds the whole computer: every file on it, every other \
             program, and the keys and passwords they use.",
    fix: "Add `User=` with an account made for the app to the `[Service]` section, or `DynamicUser=yes`, which has systemd make \
          one each time it starts. If the app needs a port below 1024, add `AmbientCapabilities=CAP_NET_BIND_SERVICE` rather \
          than starting it as root. For one step that truly needs root, start that `ExecStartPre=` command with `+` and leave \
          the rest to the app's account.",
    scope: "The user of",
};

/// The settings that say who a service's commands run as, and what that account may do beside.
const USER: &str = "User";
const DYNAMIC: &str = "DynamicUser";
const GROUPS: [&str; 2] = ["Group", "SupplementaryGroups"];
const CAPABILITIES: &str = "AmbientCapabilities";
/// `ExecStart=` and the like run their commands as root when this is on, but for `ExecStart=` itself.
const ONLY_START: &str = "PermissionsStartOnly";
pub(crate) const START: &str = "ExecStart";
const COMMANDS: [&str; 7] = [
    START,
    "ExecCondition",
    "ExecStartPre",
    "ExecStartPost",
    "ExecReload",
    "ExecStop",
    "ExecStopPost",
];

/// The settings of a service that say nothing of what it may do: when it starts and stops, and where it runs.
const SAYS_NOTHING: [&str; 16] = [
    "Type",
    "Restart",
    "RestartSec",
    "RemainAfterExit",
    "WorkingDirectory",
    "PIDFile",
    "BusName",
    "GuessMainPID",
    "KillMode",
    "KillSignal",
    "TimeoutSec",
    "TimeoutStartSec",
    "TimeoutStopSec",
    "SyslogIdentifier",
    "StandardOutput",
    "StandardError",
];

/// Groups whose members can take the computer over with no password: they start containers as root, or read and write the
/// disk, the memory, or the passwords.
const AS_GOOD_AS_ROOT: [&str; 9] = [
    "root",
    "0",
    "docker",
    "lxd",
    "incus-admin",
    "libvirt",
    "disk",
    "kmem",
    "shadow",
];

/// Programs that hand what they are given to a container, or to another user, so that who the service runs as is not who
/// the app does.
pub(crate) const HANDS_ON: [&str; 16] = [
    "docker",
    "docker-compose",
    "podman",
    "podman-compose",
    "nerdctl",
    "systemd-nspawn",
    "sudo",
    "su",
    "doas",
    "runuser",
    "setpriv",
    "gosu",
    "su-exec",
    "setuidgid",
    "chpst",
    "start-stop-daemon",
];

/// One `name = value` line.
#[derive(Debug, Clone)]
pub(crate) struct Set {
    pub(crate) section: String,
    pub(crate) name: String,
    pub(crate) value: String,
    pub(crate) line: usize,
}

/// A service's own file, or a drop-in for one.
#[derive(Debug)]
pub struct Unit {
    file: String,
    sets: Vec<Set>,
    /// The line of `[Service]`, when it has one.
    service: Option<usize>,
    /// The first line that is none of systemd's, which another program may be there to fill in or take out.
    strange: Option<usize>,
}

/// Whether a file's name is a service's.
pub fn is_service(file_name: &str) -> bool {
    file_name.len() > ".service".len() && file_name.ends_with(".service")
}

/// Whether a file is a drop-in for a service: a `.conf` file in `shop.service.d` or, for every service, `service.d`.
pub fn is_drop_in(relative: &str) -> bool {
    relative.ends_with(".conf")
        && drop_in_folder(relative)
            .is_some_and(|folder| folder == "service.d" || folder.ends_with(".service.d"))
}

fn drop_in_folder(relative: &str) -> Option<&str> {
    relative.rsplit('/').nth(1)
}

/// The folder a service's file is in, or, for a drop-in, the one its folder is in.
fn beside(relative: &str) -> &str {
    let up = |path| str::rsplit_once(path, '/').map_or("", |(folder, _)| folder);
    let folder = up(relative);
    if is_drop_in(relative) {
        up(folder)
    } else {
        folder
    }
}

/// Whether a link to a service leads nowhere on purpose, which is how systemd is told to run none by that name.
pub fn is_masked(root: &std::path::Path, relative: &str) -> bool {
    is_service(relative)
        && std::fs::read_link(root.join(relative))
            .is_ok_and(|to| to == std::path::Path::new("/dev/null"))
}

fn parse(file: &str, text: &str) -> Unit {
    let mut unit = Unit {
        file: file.to_owned(),
        sets: Vec::new(),
        service: None,
        strange: None,
    };
    let mut section = String::new();
    let mut going_on: Option<(usize, String)> = None;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for (at, line) in text.lines().enumerate() {
        if line.trim_start().starts_with(['#', ';']) {
            continue;
        }
        let (from, mut whole) = going_on.take().unwrap_or((at + 1, String::new()));
        whole.push_str(line);
        if (whole.len() - whole.trim_end_matches('\\').len()) % 2 == 1 {
            whole.pop();
            whole.push(' ');
            going_on = Some((from, whole));
            continue;
        }
        unit.take(&whole, from, &mut section);
    }
    if let Some((from, whole)) = going_on {
        unit.take(&whole, from, &mut section);
    }
    unit
}

impl Unit {
    fn take(&mut self, line: &str, at: usize, section: &mut String) {
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            name.clone_into(section);
            if name == "Service" {
                self.service.get_or_insert(at);
            }
            return;
        }
        let template = ["{%", "{{", "{#", "<%"].iter().any(|m| line.starts_with(m));
        match line.split_once('=') {
            Some((name, value)) if !template && !name.trim().is_empty() => self.sets.push(Set {
                section: section.clone(),
                name: name.trim().to_owned(),
                value: value.trim().to_owned(),
                line: at,
            }),
            _ => {
                self.strange.get_or_insert(at);
            }
        }
    }

    /// Where the service is, as a place to look.
    pub(crate) fn line(&self) -> usize {
        self.service.unwrap_or(1)
    }

    pub(crate) fn file(&self) -> &str {
        &self.file
    }

    fn name(&self) -> &str {
        self.file.rsplit('/').next().unwrap_or(&self.file)
    }

    pub(crate) fn of_service(&self) -> impl Iterator<Item = &Set> {
        self.sets.iter().filter(|s| s.section == "Service")
    }

    /// Whether it says anything of who a service's commands run as.
    fn speaks_of_user(&self) -> bool {
        self.of_service().any(|s| {
            let name = s.name.as_str();
            [USER, DYNAMIC, CAPABILITIES, ONLY_START].contains(&name)
                || GROUPS.contains(&name)
                || COMMANDS.contains(&name)
        })
    }

    /// The names of the drop-in folders systemd looks in for this service, the one that counts most first.
    fn drop_in_folders(&self) -> Vec<String> {
        let name = self.name();
        let stem = name.strip_suffix(".service").unwrap_or(name);
        let mut names = vec![name.to_owned()];
        let prefix = match stem.split_once('@') {
            Some((prefix, instance)) => {
                if !instance.is_empty() {
                    names.push(format!("{prefix}@.service"));
                }
                prefix
            }
            None => stem,
        };
        let mut dashes: Vec<usize> = prefix.match_indices('-').map(|(at, _)| at).collect();
        dashes.reverse();
        names.extend(
            dashes
                .into_iter()
                .filter_map(|at| prefix.get(..=at))
                .filter(|start| *start != prefix)
                .map(|start| format!("{start}.service")),
        );
        names.push("service".to_owned());
        names.iter().map(|name| format!("{name}.d")).collect()
    }
}

/// Reads a service's file or a drop-in. `false` when it is a file of another kind with such a name: D-Bus's own files end in
/// `.service` too.
pub fn read(folder: &mut Folder, file: &str, text: &str) -> bool {
    let unit = parse(file, text);
    if is_drop_in(file) {
        folder.read.push((Layer::Systemd, file.to_owned()));
        folder.drop_ins.push(unit);
        return true;
    }
    if unit.service.is_none() {
        return false;
    }
    let past = unit
        .of_service()
        .map(|s| s.name.as_str())
        .filter(|name| {
            ![USER, DYNAMIC, CAPABILITIES, ONLY_START].contains(name)
                && !GROUPS.contains(name)
                && !COMMANDS.contains(name)
                && !SAYS_NOTHING.contains(name)
                && !crate::systemd_env::READ.contains(name)
        })
        .map(str::to_owned)
        .collect();
    let part = "the systemd service".to_owned();
    read_past(&mut folder.read_past, file, part, unit.line(), past);
    folder.read.push((Layer::Systemd, file.to_owned()));
    folder.services.push(unit);
    true
}

/// Names each drop-in whose service is not in the folder: what it changes was not seen.
pub fn alone(folder: &mut Folder) {
    let for_none = |drop: &&Unit| {
        let to = drop_in_folder(&drop.file).unwrap_or_default();
        !folder
            .services
            .iter()
            .any(|s| s.drop_in_folders().iter().any(|name| name == to))
    };
    let alone: Vec<InPart> = folder
        .drop_ins
        .iter()
        .filter(for_none)
        .map(|drop| InPart {
            file: drop.file.clone(),
            part: "the service it changes".to_owned(),
            line: drop.line(),
            why: "that service's own file is not in the folder".to_owned(),
        })
        .collect();
    folder.in_part.extend(alone);
}

/// A setting, and the file it is in.
pub(crate) type At<'a> = (&'a Set, &'a str);

/// The drop-ins systemd reads for a service, in its order, and why others may count that are not among them.
fn drop_ins<'a>(
    folder: &'a Folder,
    service: &Unit,
    speaks: fn(&Unit) -> bool,
) -> (Vec<&'a Unit>, Vec<Doubt>) {
    let names = service.drop_in_folders();
    let of = |file: &str| {
        let to = drop_in_folder(file)?;
        names.iter().position(|name| name == to)
    };
    let mut mine: Vec<(&str, usize, &Unit)> = Vec::new();
    let mut doubts = Vec::new();
    for drop in &folder.drop_ins {
        let Some(rank) = of(&drop.file) else {
            continue;
        };
        if beside(&drop.file) == beside(&service.file) {
            mine.push((drop.name(), rank, drop));
        } else if drop.strange.is_some() || speaks(drop) {
            doubts.push(Doubt::Replaced(format!(
                "{} changes a service by this name, and is kept elsewhere",
                drop.file
            )));
        }
    }
    for unread in &folder.unread {
        if is_drop_in(&unread.file) && of(&unread.file).is_some() {
            doubts.push(Doubt::Replaced(format!(
                "{} changes it, and cv could not read it",
                unread.file
            )));
        }
    }
    // Of two by one name, the one in the folder that counts most is read, and the other is not.
    mine.sort_by_key(|(name, rank, _)| (*name, *rank));
    mine.dedup_by_key(|(name, ..)| *name);
    (mine.into_iter().map(|(.., drop)| drop).collect(), doubts)
}

/// A service and the drop-ins that change it, in systemd's order, and why cv may not have it all. `speaks` says whether a
/// drop-in kept elsewhere is one that matters.
pub(crate) fn with_drop_ins<'a>(
    folder: &'a Folder,
    service: &'a Unit,
    speaks: fn(&Unit) -> bool,
) -> (Vec<&'a Unit>, Vec<Doubt>) {
    let (drops, mut doubts) = drop_ins(folder, service, speaks);
    let units: Vec<&Unit> = std::iter::once(service).chain(drops).collect();
    for unit in &units {
        if let Some(line) = unit.strange {
            doubts.push(Doubt::Open(format!(
                "{} line {line} is not systemd's, so another program may fill the file in first",
                unit.file
            )));
        }
    }
    (units, doubts)
}

pub(crate) fn sets_of<'a>(units: &[&'a Unit]) -> Vec<At<'a>> {
    units
        .iter()
        .flat_map(|unit| unit.sets.iter().map(|set| (set, unit.file.as_str())))
        .collect()
}

/// [`SERVICE_ROOT`], of each service in the folder.
pub fn service_root(folder: &Folder, table: &Table) -> Vec<Assessed> {
    let rule = &SERVICE_ROOT;
    folder
        .services
        .iter()
        .map(|service| {
            let (units, doubts) = with_drop_ins(folder, service, Unit::speaks_of_user);
            let sets = sets_of(&units);
            Assessed {
                rule_id: rule.id,
                setting: rule.setting,
                unit: format!("the systemd service {}", service.file),
                unit_at: place((service.line(), &service.file)),
                outcome: doubted(&doubts, rule, runs_as(service, &sets, table)),
                reported_by: None,
            }
        })
        .collect()
}

pub(crate) fn place((line, file): (usize, &str)) -> Place {
    Place {
        file: file.to_owned(),
        line,
        layer: Layer::Systemd,
    }
}

pub(crate) fn unknown(why: impl Into<String>) -> Outcome {
    Outcome::Unknown { why: why.into() }
}

/// What `name` is set to once every line has been read: each one adds to it, and an empty one takes them all back.
pub(crate) fn added<'a>(sets: &[At<'a>], name: &str) -> Vec<At<'a>> {
    let mut out = Vec::new();
    for (set, file) in sets {
        if set.section == "Service" && set.name == name {
            if set.value.is_empty() {
                out.clear();
            } else {
                out.push((*set, *file));
            }
        }
    }
    out
}

/// systemd's own words for on and off.
fn flag(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "1" | "yes" | "y" | "true" | "t" | "on" => Some(true),
        "0" | "no" | "n" | "false" | "f" | "off" => Some(false),
        _ => None,
    }
}

fn is_on(sets: &[At], name: &str) -> bool {
    sets.iter()
        .filter(|(set, _)| set.section == "Service" && set.name == name)
        .filter_map(|(set, _)| flag(&set.value))
        .next_back()
        .unwrap_or(false)
}

/// Whether systemd and every other program take this for the name or the number of an account. One it refuses keeps the
/// service from starting, and one it takes that no account has (`"app"`, with its quotes) does too.
fn is_account(name: &str) -> bool {
    if name.bytes().all(|b| b.is_ascii_digit()) {
        return name
            .parse::<u32>()
            .is_ok_and(|id| id.to_string() == name && id != u32::from(u16::MAX) && id != u32::MAX);
    }
    let first = name.bytes().next();
    first.is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

fn runs_as(service: &Unit, sets: &[At], table: &Table) -> Outcome {
    let users = sets
        .iter()
        .filter(|(set, _)| set.section == "Service" && set.name == USER);
    for (set, file) in users {
        if !set.value.is_empty() && !is_account(&set.value) {
            return unknown(format!(
                "the user is set in {file} line {} as `{}`, which cv cannot read as an account's name or number",
                set.line, set.value
            ));
        }
    }
    if let Some((set, file)) = sets.iter().find(|(set, _)| {
        set.section == "Service" && set.name == DYNAMIC && flag(&set.value).is_none()
    }) {
        return unknown(format!(
            "`{DYNAMIC}` is set in {file} line {} to `{}`, which is neither on nor off, so systemd does not start it",
            set.line, set.value
        ));
    }
    if is_a_persons(service) {
        return unknown(
            "it is in a folder of services that run as whoever is signed in, and who that is is in no file here",
        );
    }
    if COMMANDS.iter().all(|name| added(sets, name).is_empty()) {
        return unknown("it names no command to run");
    }
    let starts = added(sets, START);
    if let Some((set, file, program)) = hands_on(&starts) {
        return unknown(format!(
            "it runs `{program}` ({file} line {}), which starts what it is given in a container or as another user, so who \
             the service runs as does not say who the app does",
            set.line
        ));
    }
    let user = added(sets, USER).pop();
    let name = service.name();
    match user {
        Some((set, file)) if set.value == "root" || set.value == "0" => {
            return Outcome::SetUnsafe {
                value: set.value.clone(),
                at: place((set.line, file)),
            };
        }
        // systemd names the account after the service, and one that is there already is the one it uses.
        None if is_on(sets, DYNAMIC) && name.split(['.', '@']).next() == Some("root") => {
            return unknown(
                "`DynamicUser` takes the service's own name for the account, and that is `root`",
            );
        }
        None if !is_on(sets, DYNAMIC) => return no_user(sets, table),
        _ => {}
    }
    if let Some(outcome) = still_root(sets, &starts) {
        return outcome;
    }
    let (value, (set, file)) = match user {
        Some((set, file)) => (set.value.clone(), (set, file)),
        None => {
            let on = sets
                .iter()
                .rfind(|(set, _)| set.name == DYNAMIC && flag(&set.value) == Some(true));
            let Some((set, file)) = on else {
                return unknown("cv could not find where `DynamicUser` is set");
            };
            (format!("{DYNAMIC}={}", set.value), (*set, *file))
        }
    };
    Outcome::SetSafe {
        value,
        at: place((set.line, file)),
    }
}

/// A service kept where systemd looks for those each person who signs in runs for themselves.
fn is_a_persons(service: &Unit) -> bool {
    format!("/{}", service.file).contains("/systemd/user/")
}

fn no_user(sets: &[At], table: &Table) -> Outcome {
    // `systemctl --user enable` needs one of these, where a service of the computer's names `multi-user.target`.
    let wanted: Vec<&str> = sets
        .iter()
        .filter(|(set, _)| set.section == "Install" && set.name == "WantedBy")
        .flat_map(|(set, _)| set.value.split_whitespace())
        .collect();
    let a_persons = ["default.target", "graphical-session.target"];
    if !wanted.is_empty() && wanted.iter().all(|target| a_persons.contains(target)) {
        return unknown(format!(
            "it names no user, and is started with `{}`, as a service that a person runs for themselves is; one of the \
             computer's own would run as root",
            wanted.join(" ")
        ));
    }
    match table.holding("systemd.user", Version::Any) {
        Some(default) if !default.safe => Outcome::MissingDefaultUnsafe {
            defaults: vec![default.clone()],
        },
        _ => unknown("the table of defaults does not say who a service with no `User=` runs as"),
    }
}

/// Why a service with an account of its own may hold the computer all the same.
fn still_root(sets: &[At], starts: &[At]) -> Option<Outcome> {
    let marked = |with: char| {
        starts.iter().find_map(|(set, file)| {
            let command = elevated(&set.value)
                .into_iter()
                .find(|(mark, _)| *mark == with);
            command.map(|(_, command)| (command, set.line, *file))
        })
    };
    // `+` first: it settles the matter, whatever another command does.
    if let Some((command, line, file)) = marked('+') {
        return Some(Outcome::SetUnsafe {
            value: format!("{START}={command}"),
            at: place((line, file)),
        });
    }
    if let Some((command, line, file)) = marked('!') {
        return Some(unknown(format!(
            "`{START}={command}` ({file} line {line}) starts as root, whatever `{USER}` says, and is left to change to that \
             user by itself"
        )));
    }
    let only_start = is_on(sets, ONLY_START);
    for name in COMMANDS.into_iter().filter(|name| *name != START) {
        for (set, file) in added(sets, name) {
            let command = elevated(&set.value).into_iter().next().map(|(_, c)| c);
            let command = command.or_else(|| only_start.then(|| set.value.clone()));
            if let Some(command) = command {
                return Some(unknown(format!(
                    "`{name}={command}` ({file} line {}) runs as root, whatever `{USER}` says, and cv does not judge what it does",
                    set.line
                )));
            }
        }
    }
    for name in GROUPS {
        for (set, file) in added(sets, name) {
            if let Some(group) = set
                .value
                .split_whitespace()
                .find(|group| AS_GOOD_AS_ROOT.contains(group) || !is_account(group))
            {
                return Some(unknown(format!(
                    "`{name}={}` ({file} line {}) puts it in the group `{group}`, and cv cannot say that its members do not \
                     hold the computer as root does",
                    set.value, set.line
                )));
            }
        }
    }
    added(sets, CAPABILITIES).into_iter().find_map(|(set, file)| {
        let beyond = set
            .value
            .split_whitespace()
            .any(|one| !one.eq_ignore_ascii_case("CAP_NET_BIND_SERVICE"));
        beyond.then(|| {
            unknown(format!(
                "`{CAPABILITIES}={}` ({file} line {}) hands it some of root's own powers, whatever user it runs as",
                set.value, set.line
            ))
        })
    })
}

/// A command's words, with their quotes taken off, and `None` for a `;` that begins another command.
fn words(value: &str) -> Vec<Option<String>> {
    let mut out = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (None, '"' | '\'') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (_, '\\') => {
                let next = chars.next();
                word.get_or_insert_default().extend(next);
            }
            (None, _) if c.is_whitespace() => out.extend(word.take().map(Some)),
            (None, ';') if word.is_none() && chars.peek().is_none_or(|c| c.is_whitespace()) => {
                out.push(None);
            }
            _ => word.get_or_insert_default().push(c),
        }
    }
    out.extend(word.map(Some));
    out
}

/// Each command on a line, as its words.
pub(crate) fn commands(value: &str) -> Vec<Vec<String>> {
    let mut out = vec![Vec::new()];
    for word in words(value) {
        match (word, out.last_mut()) {
            (Some(word), Some(command)) => command.push(word),
            _ => out.push(Vec::new()),
        }
    }
    out.retain(|command| !command.is_empty());
    out
}

/// The commands on a line that systemd runs as root whatever `User=` says, each with the mark that says so.
fn elevated(value: &str) -> Vec<(char, String)> {
    let mut out = Vec::new();
    for word in commands(value)
        .into_iter()
        .filter_map(|command| command.into_iter().next())
    {
        let marks = word
            .strip_suffix(word.trim_start_matches(MARKS))
            .unwrap_or_default();
        // `!!` is for a computer whose kernel is too old to hand on a capability, and does nothing on another.
        if marks.contains('+') {
            out.push(('+', word));
        } else if marks.matches('!').count() == 1 {
            out.push(('!', word));
        }
    }
    out
}

/// What systemd takes before a command's path. `|`, which newer versions add, has a shell run it.
pub(crate) const MARKS: [char; 6] = ['-', '@', ':', '+', '!', '|'];

/// The first command that hands on what it is given, or that is told to change to another user itself.
fn hands_on<'a>(starts: &[At<'a>]) -> Option<(&'a Set, &'a str, String)> {
    starts.iter().find_map(|(set, file)| {
        // A shell's own command is a word with words in it.
        let all = words(&set.value).into_iter().flatten();
        all.flat_map(|word| {
            word.split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .find(|word| {
            let program = word.trim_start_matches(MARKS);
            let program = program.rsplit('/').next().unwrap_or(program);
            let option = word.split('=').next().unwrap_or(word);
            HANDS_ON.contains(&program) || ["--user", "--uid"].contains(&option)
        })
        .map(|word| (*set, *file, word.trim_start_matches(MARKS).to_owned()))
    })
}
