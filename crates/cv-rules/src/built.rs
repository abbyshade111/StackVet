//! Manifests another program finishes before they are deployed (backlog 0905): a Helm chart's templates, which Helm
//! fills in from the chart's values, and the manifests a Kustomize overlay changes with patches.
//!
//! `cv` runs neither program and does their work for neither, so such a file is read for what it can prove by itself:
//!
//! | What the file says | What is said of it |
//! |---|---|
//! | An unsafe setting, written out | A finding: for a patched manifest at medium confidence, since a patch could undo it |
//! | A safe setting, written out | Not assessed: the build can change it, so nothing is credited |
//! | A setting left out | Not assessed: the build can add it |
//! | A setting that waits for a value | Not assessed |
//!
//! What the program writes (`helm template`, `kubectl kustomize`) is a manifest like any other and is judged whole, and
//! the report says so beside each chart and each overlay. A patch is read the same way, in a file or written inside the
//! `kustomization.yaml`, and so is one that is a list of changes ([`crate::patches`]; backlog 1037). A `kustomization.yaml` that only names, labels, or gathers
//! manifests changes nothing a rule reads, so what it gathers is judged as it stands.

use crate::helm::{self, Filled};
use crate::outcome::{Assessed, Evidence, Outcome};
use crate::patches::{self, Target};
use crate::unit::Layer;
use crate::{InPart, Unread, rules};
use std::collections::{BTreeMap, BTreeSet};
use sv_core::Confidence;
use sv_scan::files::{Entry, Listing};
use sv_yaml::Value;

/// The names Kustomize reads its file under.
const KUSTOMIZATIONS: [&str; 3] = ["kustomization.yaml", "kustomization.yml", "Kustomization"];

/// The settings of a `kustomization.yaml` that change what the manifests it gathers say, beyond names and labels.
const CHANGES: [&str; 5] = [
    "patches",
    "patchesStrategicMerge",
    "patchesJson6902",
    "replacements",
    "transformers",
];

/// Those that make manifests of their own when it is built, from what is not a manifest here.
const MAKES: [&str; 3] = ["helmCharts", "helmChartInflationGenerator", "generators"];

pub fn is_kustomization(file_name: &str) -> bool {
    KUSTOMIZATIONS.contains(&file_name)
}

/// How a file is finished before it is deployed.
#[derive(Debug, Clone)]
pub enum Finished {
    /// Helm fills it in.
    ByHelm(Filled),
    /// The `kustomization.yaml` named changes it with patches.
    ByPatches(String),
    /// It is, or it holds, a patch that the `kustomization.yaml` named lays over a manifest.
    IsPatch(String),
}

/// What the folder's charts and overlays say of its manifests.
#[derive(Debug, Default)]
pub struct Built {
    /// Each folder that is a chart, with its `Chart.yaml`.
    charts: BTreeMap<String, String>,
    /// The charts with a template that Helm fills in.
    filled_in: BTreeSet<String>,
    /// What each file waits for.
    finished: BTreeMap<String, Finished>,
    /// Files whose images a `kustomization.yaml` gives another version.
    images: BTreeSet<String>,
    /// The `kustomization.yaml` files read.
    pub kustomizations: Vec<String>,
    pub in_part: Vec<InPart>,
    /// The files that are patches: pieces of a manifest, and none by themselves.
    patches: BTreeSet<String>,
    /// What the patches write that are no manifest in a file: those inside a `kustomization.yaml`, and the lists of
    /// changes. Each with the file it is written in.
    pub pieces: Vec<(String, Vec<Value>)>,
    /// The files that are lists of changes, which nothing else reads, each with what it was read as laid over.
    pub lists: BTreeMap<String, BTreeSet<Option<Target>>>,
    pub unread: Vec<Unread>,
}

fn folder_of(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn name_of(file: &str) -> &str {
    file.rsplit('/').next().unwrap_or(file)
}

/// `path` as `folder` means it, relative to the folder `cv` was given; `None` when it leads out of that folder.
fn within(folder: &str, path: &str) -> Option<String> {
    if path.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Whether Kustomize would fetch what is named from another place.
fn elsewhere(named: &str) -> bool {
    named.contains("://")
        || named.contains("?ref=")
        || named.starts_with("git@")
        || named.starts_with("github.com/")
}

fn items(value: Option<&Value>) -> &[Value] {
    match value {
        Some(Value::Seq(items)) => items,
        _ => &[],
    }
}

/// One `kustomization.yaml`, as far as it matters here.
#[derive(Debug, Default)]
struct Overlay {
    /// What it builds on: files and folders, with the line each is named on.
    gathers: Vec<(String, usize)>,
    components: Vec<String>,
    /// The files named as patches, each with what it is laid over.
    patches: Vec<(String, Option<Target>)>,
    /// The patches written here: what each writes, or why it could not be read, and its line.
    inline: Vec<(Result<Vec<Value>, String>, usize)>,
    changes: Vec<(&'static str, usize)>,
    makes: Vec<(&'static str, usize)>,
    images: bool,
}

impl Overlay {
    fn read(text: &str) -> Result<Overlay, String> {
        let documents = sv_yaml::parse_documents(text)?;
        let mut overlay = Overlay::default();
        for document in &documents {
            for list in ["resources", "bases", "components"] {
                for item in items(document.get(list)) {
                    if let Value::Scalar(named, line) = item {
                        overlay.gathers.push((named.clone(), *line));
                        if list == "components" {
                            overlay.components.push(named.clone());
                        }
                    }
                }
            }
            let there = |names: &[&'static str]| {
                let set = |name: &&str| {
                    let value = document.get(name)?;
                    match value {
                        Value::Null => None,
                        Value::Seq(items) if items.is_empty() => None,
                        value => Some(value.line().unwrap_or(1)),
                    }
                };
                names
                    .iter()
                    .filter_map(|name| Some((*name, set(name)?)))
                    .collect::<Vec<_>>()
            };
            overlay.changes.extend(there(&CHANGES));
            overlay.makes.extend(there(&MAKES));
            overlay.images |= !there(&["images", "imageTags"]).is_empty();
            for item in items(document.get("patchesStrategicMerge")) {
                // The name of a file, or the patch itself.
                match item {
                    Value::Scalar(text, _) if !text.contains(':') => {
                        overlay.patches.push((text.clone(), None));
                    }
                    item => overlay.write_out(item, None),
                }
            }
            for list in ["patches", "patchesJson6902"] {
                for item in items(document.get(list)) {
                    let path = item.get("path").and_then(Value::text);
                    overlay
                        .patches
                        .extend(path.map(|path| (path.to_owned(), Target::of(item))));
                    if let Some(patch) = item.get("patch") {
                        overlay.write_out(patch, Target::of(item).as_ref());
                    }
                }
            }
        }
        Ok(overlay)
    }

    fn write_out(&mut self, patch: &Value, target: Option<&Target>) {
        let line = patch.line().unwrap_or(1);
        self.inline.push((patches::inline(patch, target), line));
    }
}

/// The folder's `kustomization.yaml` files, by the folder each is in.
struct Overlays {
    by_folder: BTreeMap<String, (String, Overlay)>,
}

impl Overlays {
    /// Every file that the one in `folder` builds on, itself through others, and every folder it goes through. One
    /// that leads back to itself is gone through once.
    fn reaches(&self, folder: &str) -> (BTreeSet<String>, BTreeSet<String>) {
        let (mut files, mut folders) = (BTreeSet::new(), BTreeSet::new());
        let mut next = vec![folder.to_owned()];
        while let Some(folder) = next.pop() {
            let Some((_, overlay)) = self.by_folder.get(&folder) else {
                continue;
            };
            if !folders.insert(folder.clone()) {
                continue;
            }
            for (named, _) in &overlay.gathers {
                let Some(path) = within(&folder, named) else {
                    continue;
                };
                if self.by_folder.contains_key(&path) {
                    next.push(path);
                } else {
                    files.insert(path);
                }
            }
        }
        (files, folders)
    }

    /// Whether what is gathered in `folder` is changed there: by it, or by a component it brings in, whose changes are
    /// made to everything gathered beside it.
    fn changes(&self, folder: &str) -> bool {
        let mut seen = BTreeSet::new();
        let mut next = vec![folder.to_owned()];
        while let Some(folder) = next.pop() {
            let Some((_, overlay)) = self.by_folder.get(&folder) else {
                continue;
            };
            if !overlay.changes.is_empty() {
                return true;
            }
            if seen.insert(folder.clone()) {
                next.extend(overlay.components.iter().filter_map(|c| within(&folder, c)));
            }
        }
        false
    }
}

impl Built {
    /// Reads the folder's `Chart.yaml` and `kustomization.yaml` files. Those among the app's test code are left out, as
    /// every deployment file there is.
    pub fn of(listing: &Listing) -> Built {
        let mut built = Built::default();
        let mut overlays = Overlays {
            by_folder: BTreeMap::new(),
        };
        let entries: BTreeMap<&str, &Entry> = listing
            .app_files()
            .map(|e| (e.relative.as_str(), e))
            .collect();
        let files: BTreeSet<&str> = entries.keys().copied().collect();
        for entry in listing.app_files() {
            let file = entry.relative.as_str();
            if listing.is_test_code(file) {
                continue;
            }
            if entry.file_name() == "Chart.yaml" {
                built
                    .charts
                    .insert(folder_of(file).to_owned(), file.to_owned());
                built.bring_ins(file, entry.read_text().ok().as_deref(), &files);
            } else if is_kustomization(entry.file_name()) {
                let read = entry
                    .read_text()
                    .map_err(|why| why.explain().to_owned())
                    .and_then(|text| Overlay::read(&text));
                match read {
                    Ok(overlay) => {
                        built.kustomizations.push(file.to_owned());
                        overlays
                            .by_folder
                            .insert(folder_of(file).to_owned(), (file.to_owned(), overlay));
                    }
                    Err(why) => built.unread.push(Unread {
                        file: file.to_owned(),
                        why,
                    }),
                }
            }
        }
        built.overlay(&overlays, &files);
        for (folder, (file, overlay)) in overlays.by_folder {
            built.written_out(&folder, &file, overlay, &entries);
        }
        built
    }

    /// The charts a chart brings in that are not in the folder, each said, since its manifests are deployed too.
    fn bring_ins(&mut self, chart: &str, text: Option<&str>, files: &BTreeSet<&str>) {
        let Some(chart_text) = text.and_then(|t| sv_yaml::parse(t).ok()) else {
            return;
        };
        for one in items(chart_text.get("dependencies")) {
            let Some(name) = one.get("name").and_then(Value::text) else {
                continue;
            };
            let here = within(folder_of(chart), &format!("charts/{name}/Chart.yaml"));
            if !here.is_some_and(|here| files.contains(here.as_str())) {
                self.in_part.push(InPart {
                    file: chart.to_owned(),
                    part: format!("the chart `{name}`, which it brings in"),
                    line: one.line().unwrap_or(1),
                    why: "it is not unpacked in this folder, and cv fetches nothing".to_owned(),
                });
            }
        }
    }

    fn overlay(&mut self, overlays: &Overlays, files: &BTreeSet<&str>) {
        for (folder, (file, overlay)) in &overlays.by_folder {
            let mut said = |part: String, line: usize, why: &str| {
                self.in_part.push(InPart {
                    file: file.clone(),
                    part,
                    line,
                    why: why.to_owned(),
                });
            };
            for (named, line) in &overlay.gathers {
                if elsewhere(named) {
                    let why = "it is at another address, and cv fetches nothing";
                    said(format!("`{named}`"), *line, why);
                    continue;
                }
                let here = within(folder, named).is_some_and(|path| {
                    files.contains(path.as_str()) || overlays.by_folder.contains_key(&path)
                });
                if !here {
                    let why = "cv did not find it in this folder, or could not read it";
                    said(format!("`{named}`"), *line, why);
                }
            }
            for (name, line) in &overlay.makes {
                let why = "it makes manifests of its own when it is built, and cv builds nothing";
                said(format!("`{name}`"), *line, why);
            }
            if let Some((_, line)) = overlay.changes.first() {
                let names: Vec<String> = overlay
                    .changes
                    .iter()
                    .map(|(name, _)| format!("`{name}`"))
                    .collect();
                said(
                    format!("what {} would change", names.join(" and ")),
                    *line,
                    "cv applies no patch, so the manifests it changes, and the patches themselves, were judged only \
                     where an unsafe setting is written out. To have what is deployed judged whole, build it with `kubectl kustomize`, save what \
                     that prints as a .yaml file in a folder of its own, and run `cv check` on that folder",
                );
            }
            for patch in overlay
                .patches
                .iter()
                .filter_map(|(p, _)| within(folder, p))
            {
                self.patches.insert(patch.clone());
                self.finished.insert(patch, Finished::IsPatch(file.clone()));
            }
            let (reached, _) = overlays.reaches(folder);
            if overlays.changes(folder) {
                for one in &reached {
                    self.finished
                        .entry(one.clone())
                        .or_insert_with(|| Finished::ByPatches(file.clone()));
                }
            }
            if overlay.images {
                self.images.extend(reached);
            }
        }
    }

    /// Reads the patches `file` holds itself, and the lists of changes among the files it names.
    fn written_out(
        &mut self,
        folder: &str,
        file: &str,
        overlay: Overlay,
        entries: &BTreeMap<&str, &Entry>,
    ) {
        for (patch, line) in overlay.inline {
            match patch {
                Ok(pieces) => {
                    self.finished
                        .insert(file.to_owned(), Finished::IsPatch(file.to_owned()));
                    self.pieces.push((file.to_owned(), pieces));
                }
                Err(why) => self.in_part.push(InPart {
                    file: file.to_owned(),
                    part: "a patch written in it".to_owned(),
                    line,
                    why,
                }),
            }
        }
        let named: BTreeSet<(String, Option<Target>)> = overlay
            .patches
            .into_iter()
            .filter_map(|(path, target)| Some((within(folder, &path)?, target)))
            .collect();
        for (path, target) in named {
            // One that is not there, or cannot be read, is said by whoever reads the manifests.
            let Some(text) = entries.get(path.as_str()).and_then(|e| e.read_text().ok()) else {
                continue;
            };
            match patches::in_a_file(&text, target.as_ref()) {
                Some(Ok(pieces)) => {
                    // Two overlays can lay one over the same thing, and it says what it says once.
                    if self.lists.entry(path.clone()).or_default().insert(target) {
                        self.pieces.push((path, pieces));
                    }
                }
                Some(Err(why)) => self.unread.push(Unread { file: path, why }),
                None => {}
            }
        }
    }

    /// The chart `file` is a template of, if it is one.
    fn chart_of(&self, file: &str) -> Option<&str> {
        let mut folder = folder_of(file);
        loop {
            if name_of(folder) == "templates"
                && let Some(chart) = self.charts.get(folder_of(folder))
            {
                return Some(chart);
            }
            if folder.is_empty() {
                return None;
            }
            folder = folder_of(folder);
        }
    }

    /// The text to read `file` as, when it is a template Helm fills in: its own, with what Helm would fill in marked or
    /// taken out. `None` for any other file, a chart's plain manifest among them.
    pub fn template(&mut self, file: &str, text: &str) -> Option<Result<String, String>> {
        if !text.contains("{{") {
            return None;
        }
        let chart = self.chart_of(file)?.to_owned();
        self.filled_in.insert(chart);
        Some(helm::fill(text).map(|filled| {
            let text = filled.text.clone();
            self.finished
                .insert(file.to_owned(), Finished::ByHelm(filled));
            text
        }))
    }

    /// What is said of each chart whose templates were read.
    pub fn charts_read(&self) -> Vec<InPart> {
        self.filled_in
            .iter()
            .map(|chart| InPart {
                file: chart.clone(),
                part: "what Helm makes of its templates".to_owned(),
                line: 1,
                why: "cv does not fill in a template, so its templates were judged only where an unsafe setting is \
                      written out, outside any condition, and the outside tools are not given them. To have what is deployed judged whole, run `helm template` \
                      with the values you deploy with, save what it prints as a .yaml file in a folder of its own, and \
                      run `cv check` on that folder"
                    .to_owned(),
            })
            .collect()
    }

    /// What a manifest is listed as among the files read. A template or a patch has a name of its own, and so is handed
    /// to no outside tool: a tool would take it for the whole manifest, and report what it leaves out.
    pub fn layer(&self, file: &str) -> Layer {
        match self.finished.get(file) {
            Some(Finished::ByHelm(_)) => Layer::HelmTemplate,
            _ if self.patches.contains(file) => Layer::KustomizePatch,
            _ => Layer::Kubernetes,
        }
    }

    /// Whether `file` was read as a patch that is a list of changes, or was said to be one that could not be.
    pub fn is_list(&self, file: &str) -> bool {
        self.lists.contains_key(file) || self.unread.iter().any(|u| u.file == file)
    }

    /// Whether a `kustomization.yaml` gives the images `file` names another version.
    pub fn other_images(&self, file: &str) -> bool {
        self.images.contains(file)
    }

    /// `text` as a person should read it, with each action of the template `file` back in its place.
    pub fn restore(&self, file: &str, text: &str) -> String {
        match self.finished.get(file) {
            Some(Finished::ByHelm(filled)) => filled.restore(text),
            _ => text.to_owned(),
        }
    }

    /// Who finishes `file` before it is deployed, as a report says it. `None` for one that is deployed as written.
    pub fn finisher(&self, file: &str) -> Option<String> {
        Some(match self.finished.get(file)? {
            Finished::ByHelm(_) => {
                "Helm fills this template in before it is deployed, and can add or change the setting".to_owned()
            }
            Finished::ByPatches(by) => format!(
                "{by} changes this manifest with patches, which cv does not apply, and one can add or change the setting"
            ),
            Finished::IsPatch(by) => format!(
                "this is a patch that {by} lays over a manifest, which can hold the setting itself, and cv applies no patch"
            ),
        })
    }

    /// What can be said of a setting settled in a file that is finished elsewhere, before it becomes evidence. Any
    /// other is left as it is.
    pub fn settle(&self, mut one: Assessed) -> Assessed {
        // The unit's own file, or, for a setting of another's, the file the setting is written in.
        let file = match &one.outcome {
            Outcome::SetSafe { at, .. }
            | Outcome::SetUnsafe { at, .. }
            | Outcome::Joined { at, .. }
            | Outcome::JoinHolds { at, .. }
                if !self.finished.contains_key(&one.unit_at.file) =>
            {
                at.file.clone()
            }
            _ => one.unit_at.file.clone(),
        };
        let Some((finished, who)) = self.finished.get(&file).zip(self.finisher(&file)) else {
            return one;
        };
        one.outcome = match one.outcome {
            Outcome::SetSafe { value, at } => Outcome::Unknown {
                why: format!(
                    "`{value}` is written in {} line {}, but {who}",
                    at.file, at.line
                ),
            },
            Outcome::SetUnsafe { value, at } => match finished {
                Finished::ByHelm(filled)
                    if helm::marked(&value)
                        || undone(filled, one.rule_id, one.unit_at.line, at.line) =>
                {
                    Outcome::Unknown {
                        why: format!(
                            "`{value}` is written in {} line {}, but {who}",
                            at.file, at.line
                        ),
                    }
                }
                _ => Outcome::SetUnsafe { value, at },
            },
            Outcome::Joined { found, at } => match finished {
                Finished::ByHelm(_) if helm::marked(&found) => Outcome::Unknown { why: who },
                _ => Outcome::Joined { found, at },
            },
            // A value cv could not read says so itself.
            Outcome::Unknown { why } if helm::marked(&why) => Outcome::Unknown { why },
            Outcome::MissingDefaultSafe { .. }
            | Outcome::MissingDefaultUnsafe { .. }
            | Outcome::JoinHolds { .. }
            | Outcome::Unknown { .. } => Outcome::Unknown { why: who },
        };
        one.unit = self.restore(&file, &one.unit);
        match &mut one.outcome {
            Outcome::Unknown { why: said }
            | Outcome::SetUnsafe { value: said, .. }
            | Outcome::Joined { found: said, .. } => *said = self.restore(&file, said),
            _ => {}
        }
        one
    }

    /// The findings from `first` on, each about a manifest that a patch changes said with less confidence.
    pub fn temper(&self, evidence: &mut Evidence, first: usize) {
        for finding in evidence.findings.iter_mut().skip(first) {
            let how = match self.finished.get(&finding.location.file) {
                Some(Finished::ByPatches(by)) => {
                    format!("{by} changes this manifest with patches")
                }
                Some(Finished::IsPatch(by)) => {
                    format!("This is written in a patch that {by} lays over a manifest")
                }
                _ => continue,
            };
            finding.confidence = Confidence::Medium;
            finding.description.push_str(&format!(
                " {how}. cv applies no patch, so what is deployed may differ."
            ));
        }
    }
}

/// Whether what Helm adds to the container could undo an unsafe setting written out: one its pod sets for it, which the
/// container's own setting would replace, or a list of dropped capabilities that Helm can add to.
fn undone(filled: &Filled, rule: &str, container: usize, at: usize) -> bool {
    let by_its_own = [rules::CONTAINER_ROOT.id, rules::KUBERNETES_UNCONFINED.id];
    (by_its_own.contains(&rule) && !filled.holds(container, at) && filled.may_confine(container))
        || (rule == rules::KUBERNETES_CAPABILITIES_KEPT.id && filled.may_confine(container))
}
