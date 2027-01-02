//! Every command `sv` knows, the options each takes, and its lines of `sv --help`, in the order the help lists them.
//! Moved out of `main.rs` on 21 October 2026 (backlog 0324), word for word; `main.rs` reads it as before.

/// One command: its name, the options it takes, and its lines of the help.
pub(crate) struct Command {
    pub(crate) name: &'static str,
    /// What the one word that is not an option names, such as `PATH`, or `None` when it takes none.
    pub(crate) word: Option<&'static str>,
    /// Options that stand alone.
    pub(crate) flags: &'static [&'static str],
    /// Options followed by a value, the word after them.
    pub(crate) valued: &'static [&'static str],
    /// The command's lines of `sv --help`, as they are printed there.
    pub(crate) help: &'static str,
}

/// Every command `sv` knows, in the order `sv --help` lists them.
pub(crate) const COMMANDS: &[Command] = &[
    Command {
        name: "init",
        word: None,
        flags: &[],
        valued: &[],
        help: "  sv init            print the stackvet.toml spec to hand to your AI coding tool\n",
    },
    Command {
        name: "scope",
        word: Some("PATH"),
        flags: &[],
        valued: &[],
        help: "  sv scope [PATH]    show which requirements apply to the app, and why\n",
    },
    Command {
        name: "plan",
        word: Some("PATH"),
        flags: &[],
        valued: &[],
        help: "  sv plan [PATH]     before any code: what applies, what to decide, the tests to write,\n                     and what the app must give `sv run`; credits nothing\n",
    },
    Command {
        name: "preflight",
        word: Some("PATH"),
        flags: &[],
        valued: &[],
        help: "  sv preflight [PATH]\n                     once there is code: whether it gives `sv run` what stackvet.toml\n                     says, read from the files and never run; credits nothing\n",
    },
    Command {
        name: "brief",
        word: Some("PATH"),
        flags: &[],
        valued: &["--feature"],
        help: "  sv brief [PATH] --feature FEATURE
                     before building one feature (sign-in, uploads, payments, ai, ...):
                     its requirements, what to decide, the rules to code by, the tests to
                     write, and what `sv run` needs; credits nothing. No --feature lists them
",
    },
    Command {
        name: "notes",
        word: Some("PATH"),
        flags: &[],
        valued: &[],
        help: "  sv notes [PATH]    write security-notes.md: the questions only you can answer\n",
    },
    Command {
        name: "questions",
        word: Some("PATH"),
        flags: &[],
        valued: &[],
        help: "  sv questions [PATH]\n                     the questions only a person can answer, for your AI coding\n                     tool to ask you: paste them into its chat\n",
    },
    Command {
        name: "rules",
        word: Some("PATH"),
        flags: &["--print"],
        valued: &[],
        help: "  sv rules [PATH] [--print]\n                     write the security rules your AI coding tool follows while it\n                     codes into AGENTS.md (--print shows them instead)\n",
    },
    Command {
        name: "explain",
        word: Some("ID"),
        flags: &[],
        valued: &["--app", "--report"],
        help: "  sv explain ID [--app DIR | --report FILE]\n                     one requirement, such as V7.4.1: what it asks, the checks that speak\n                     to it and the kind of run each needs, and what to do; --app adds what\n                     the app's last report said about it, --report what that report said\n",
    },
    Command {
        name: "prompts",
        word: Some("report"),
        flags: &[],
        valued: &["--requirement", "--app", "--report"],
        help: "  sv prompts [report | --requirement ID | --app DIR | --report FILE]\n                     prompts to give your AI coding tool, each saying whether it has\n                     been shown to work; --requirement gives only those for one requirement\n                     or Secure by Design control, such as V1.2.4 or SBD-AC-03; --app gives\n                     those for what the app's last report (DIR/stackvet-report/report.json,\n                     or --report FILE) shows unproven; `report` gives the one that has your\n                     AI coding tool read the report with you, what was not checked first\n",
    },
    Command {
        name: "probe",
        word: Some("URL"),
        flags: &[],
        valued: &["--hsts-preload", "--api"],
        help: "  sv probe URL [--hsts-preload FILE] [--api PATH]\n                     ask your own live site the few things only it can answer;\n                     --api names an address of the app's API, such as /api/health,\n                     to ask over plain HTTP the way a program asks (one more request)\n",
    },
    Command {
        name: "run",
        word: Some("PATH"),
        flags: &["--slow"],
        valued: &[],
        help: "  sv run [PATH] [--slow]\n                     start the app behind the network fence, check it answers, ask it\n                     questions as a stranger and as the test users, and run its tests;\n                     with `install = true` it first downloads the packages the app names,\n                     in a container that sees only the dependency files;\n                     --slow also waits out the session timeouts you state,\n                     and ten minutes before using an emailed sign-in code\n                     exit status: 0 the app ran; 2 not assessed: it could not be started\n                     or never answered; 3 sv itself failed (no stackvet.toml, a bad manifest)\n",
    },
    Command {
        name: "weaken",
        word: Some("PATH"),
        flags: &[],
        valued: &["--most"],
        help: "  sv weaken [PATH] [--most N]\n                     would your own tests notice if a sign-in check were gone? it takes\n                     one out of a copy of your app, starts the copy behind the network\n                     fence, and runs your tests on it: 5 pages unless you ask for more;\n                     your folder is not changed, and it counts toward no requirement;\n                     Flask, Django, and Express so far; with test users and `records` set\n                     up, it first asks whether a second person could open the first's\n                     exit status: 0 at least one page got an answer, whatever it was;\n                     2 not assessed: your tests do not pass as they are, the app could\n                     not be started, or nothing could be told; 3 sv itself failed\n",
    },
    Command {
        name: "check",
        word: Some("PATH"),
        flags: &[],
        valued: &["--fail-on", "--baseline"],
        help: "  sv check [PATH] [--fail-on WHAT] [--baseline DIR]\n                     credentials left in the code, what the rules that read the code find,\n                     and how it is set up: a narrower scan than `sv report` (or\n                     stackvet_check), saying nothing about requirements; it reads\n                     stackvet.toml when it is there only to stop on one it cannot read\n                     --fail-on also fails for attention[:SEVERITY] (a finding at SEVERITY\n                     or worse: critical, high, medium, low (the default), or info),\n                     not-assessed (also a symbolic link not followed, or an entry that is not an\n                     ordinary file), or any (both), several separated by commas\n                     --baseline DIR, an older report folder: attention fails only for a\n                     finding that report did not hold; every finding is still listed\n                     exit status: 0 finished; 1 needs attention (only with --fail-on);\n                     2 not assessed: a check could not run, or no file of the app was read;\n                     3 sv itself failed (no such folder, an option it does not know, a\n                     stackvet.toml it cannot read)\n",
    },
    Command {
        name: "staged",
        word: Some("PATH"),
        flags: &["--hook"],
        valued: &[],
        help: "  sv staged [PATH] [--hook]\n                     before a commit: look for keys in the lines it would add, as they\n                     are after `git add` and not as the files are now; it says nothing\n                     about requirements, and a key already committed is `sv check`'s\n                     --hook prints the git hook that asks this before each commit, and\n                     says how to put it in place; it writes nothing itself\n                     exit status: 0 no key found, and all of it was looked at; 1 a key;\n                     2 something could not be looked at, and is named; 3 sv itself failed\n",
    },
    Command {
        name: "sbom",
        word: Some("PATH"),
        flags: &["--crypto", "--models", "--services"],
        valued: &[],
        help: "  sv sbom [PATH] [--crypto | --models | --services]\n                     print the list of what the app ships, as CycloneDX JSON\n                     --crypto prints its cryptography instead: each algorithm the code\n                     names and where, and what could not be seen (CycloneDX 1.6); keys\n                     and secrets by name only\n                     --models prints the AI models it uses instead: each one the code\n                     names or downloads, each model file, and what is not known of it\n                     (CycloneDX 1.6)\n                     --services prints the outside services it uses instead, by host name\n                     alone, beside what stackvet.toml names (CycloneDX 1.6)\n",
    },
    Command {
        name: "audit",
        word: Some("PATH"),
        flags: &[],
        valued: &["--advisories", "--out"],
        help: "  sv audit [PATH] [--advisories DIR] [--out DIR]\n                     match what the app ships against a local OSV database (DIR, or your\n                     default folder: the one SV_ADVISORY_DIR names, or the first line\n                     of ~/.config/stackvet/advisory-folder); --out also writes the result as\n                     audit.json in that folder, in report.json's shape, for a program\n                     to read; what is printed and the exit status do not change\n                     exit status: 0 everything compared and nothing matched; 1 a known\n                     vulnerability; 2 the comparison did not cover the whole app (no\n                     database, an ecosystem it lacks, a list of packages not complete, or\n                     Dart or Swift packages, which it holds few records about);\n                     3 sv itself failed (an unreadable database or manifest, no such folder)\n",
    },
    Command {
        name: "report",
        word: Some("PATH"),
        flags: &[
            "--run",
            "--slow",
            "--install",
            "--tools",
            "--no-tools",
            "--keep-tool-output",
            "--quiet",
            "--hook-record",
        ],
        valued: &[
            "--out",
            "--advisories",
            "--fail-on",
            "--baseline",
            "--codeql-results",
            "--oscal",
        ],
        help: "  sv report [PATH | ADDRESS] [--out DIR] [--run [--slow] [--install]] [--no-tools | --keep-tool-output] [--advisories DIR] [--codeql-results FILE] [--fail-on WHAT] [--baseline DIR] [--oscal FILE] [--quiet] [--hook-record]\n                     write the reports: what applies, what was found, what nobody has answered,\n                     into PATH/stackvet-report unless --out says where; --run starts the app\n                     as `sv run` does, downloading its packages first with `install = true`\n                     ADDRESS, a public project's https://github.com/OWNER/PROJECT or\n                     https://gitlab.com/GROUP/PROJECT address, in place of PATH: its code is\n                     downloaded once, as an archive, into stackvet-fetched in this folder,\n                     and checked without running any of it; with --run it is started after\n                     every check that reads its code, only when it carries its own\n                     stackvet.toml, and its packages are downloaded only with --install\n                     the outside tools (Semgrep, Bandit, and the rest) run unless\n                     --no-tools; Semgrep fetches its rules from semgrep.dev as it runs;\n                     CodeQL runs only with [tools] codeql = true in stackvet.toml\n                     --keep-tool-output keeps each tool's own report,\n                     credentials cut out, in seen.json beside the report\n                     --quiet leaves out the progress and timing lines; counts and errors stay\n                     --hook-record reads, for this report only, the record kept by the\n                     hook `sv connect claude --hook` prints; it credits nothing\n                     --codeql-results FILE, CodeQL's SARIF from your own CI: read only when it\n                     is of the commit checked out, with nothing changed since; any other\n                     file is named in the report and credits nothing\n                     --fail-on also fails for attention[:SEVERITY] (a finding at SEVERITY\n                     or worse: critical, high, medium, low (the default), or info),\n                     not-assessed (also a symbolic link not followed, an outside tool that\n                     could not run, or an --advisories comparison that did not cover the app),\n                     or any (both), several separated by commas\n                     --baseline DIR, an older report folder: attention fails only for a\n                     finding that report did not hold; every finding is still listed and\n                     counted, and those it held are marked\n                     --oscal FILE also writes the results as OSCAL assessment results,\n                     NIST's format, for a compliance pipeline (see `sv export`)\n                     exit status: 0 finished; 1 needs attention (only with --fail-on);\n                     2 not assessed: a check could not run, no file of the app was read,\n                     or --run was given and the app could not be started;\n                     3 sv itself failed (no stackvet.toml, a bad manifest, no such folder)\n",
    },
    Command {
        name: "review",
        word: Some("PATH"),
        flags: &["--no-report", "--signed"],
        valued: &[],
        help: "  sv review [PATH] [--signed] [--no-report]\n                     record, in your own terminal, the findings you set aside, the answers\n                     you confirm, and your own answers and checks made by hand; only what\n                     you record here counts as yours\n                     when something was recorded, the report is written again with the\n                     options of the last one (--run included), unless --no-report\n                     --signed lists what you signed before, to change the words of one\n                     or take it back\n",
    },
    Command {
        name: "before-live",
        word: Some("PATH"),
        flags: &[],
        valued: &[],
        help: "  sv before-live [PATH]\n                     print again the checklist before going live kept with the app's last\n                     report: what to do or confirm, in order; it credits nothing, checks\n                     nothing, and writes nothing\n",
    },
    Command {
        name: "bundle",
        word: Some("PATH"),
        flags: &["--run", "--slow", "--tools", "--no-tools"],
        valued: &["--out", "--advisories"],
        help: "  sv bundle [PATH] [--out FILE.zip] [--run [--slow]] [--no-tools] [--advisories DIR]\n                     the app, its report and a SHA-256 for every file in one zip, beside\n                     the app unless --out says where, with anything that could hold a\n                     secret left out and listed\n                     the outside tools (Semgrep, Bandit, and the rest) run unless\n                     --no-tools; Semgrep fetches its rules from semgrep.dev as it runs;\n                     CodeQL runs only with [tools] codeql = true in stackvet.toml\n",
    },
    Command {
        name: "dashboard",
        word: Some("FOLDER..."),
        flags: &[],
        valued: &["--out"],
        help: "  sv dashboard FOLDER... --out FILE.html\n                     one page for several apps, from the report already in each one's\n                     stackvet-report folder: every app in alphabetical order, and each\n                     app's own view; it checks nothing itself, and writes only FILE.html\n",
    },
    Command {
        name: "compare",
        word: Some("REPORT..."),
        flags: &["--json"],
        valued: &[],
        help: "  sv compare OLDER [NEWER] [--json]\n                     what changed between two reports of an app: each requirement whose\n                     status moved, with what it gained or lost, and the findings that\n                     came or went; NEWER is this folder's report when not given; writes\n                     nothing; --json prints it for a program, with what the app now\n                     says of itself and the NIST SP 800-53 controls to read again\n",
    },
    Command {
        name: "export",
        word: Some("FOLDER"),
        flags: &["--oscal", "--weaknesses"],
        valued: &["--out"],
        help: "  sv export --oscal | --weaknesses [FOLDER] [--out FILE]\n                     a report sv wrote on this computer, written another way: printed, or\n                     written to FILE outside the report folder. --oscal is OSCAL assessment\n                     results, NIST's format for compliance tools: only checked is concluded\n                     as satisfied and only needs attention as not satisfied, each for an\n                     ASVS requirement; NIST SP 800-53 controls are named as related, never\n                     as assessed. --weaknesses is a page of the findings under the OWASP\n                     Top 10 and the CWE Top 25, with how much of each list sv reads code for\n",
    },
    Command {
        name: "history",
        word: Some("ACTION..."),
        flags: &["--all"],
        valued: &[],
        help: "  sv history on|off|status|forget FOLDER|forget --all\n                     keep a small record of each sv report run, for sv dashboard to show\n                     how an app changes; off until you turn it on, kept outside every\n                     app's folder, readable only by you, and never your code\n",
    },
    Command {
        name: "connect",
        word: Some("TOOL"),
        flags: &["--hook", "--no-keys", "--newest", "--tools"],
        valued: &[
            "--docker", "--user", "--keys", "--notes", "--rules", "--folder",
        ],
        help: "  sv connect [TOOL] [--docker PATH] [--user UID:GID] [--keys DIR | --no-keys]\n                     [--notes DIR] [--newest] [--tools [--rules DIR]] [--folder DIR]\n                     [--hook]\n                     print StackVet's MCP server for this folder, the paths already filled\n                     in: with no TOOL, its name, command, and arguments, for any AI coding\n                     tool to put in its own settings; with TOOL (claude, vscode, or\n                     cursor), that tool's settings block;\n                     --docker PATH (where docker is, from `which docker`) for the\n                     container, --user UID:GID on Linux, --keys DIR (your key folder,\n                     \"$HOME/.config/stackvet\") so the container can count what you\n                     recorded in sv review: it reads that folder's list of trusted keys\n                     alone, read-only (on your own computer that list is given without\n                     --keys when it is there, and --no-keys leaves it out); --notes DIR (your records folder for sv,\n                     \"$HOME/.local/state/stackvet\") so the container can note, outside\n                     the app's folder, where its record of the tool's calls has got to: it\n                     is given that folder's loop-notes folder alone; the settings start\n                     the image of this sv's own release, once releases have images of\n                     their own, and --newest the newest image instead; --tools (with\n                     --docker) the image that also carries Semgrep and Bandit, with those\n                     tools on and your folder of Semgrep's rules given read-only: the one\n                     --rules names, or ~/semgrep-rules; writes nothing\n                     claude --hook prints instead a Claude Code hook that records each\n                     command the tool runs and each file it writes, outside the app's\n                     folder, for sv report --hook-record to read\n",
    },
    Command {
        name: "hook-record",
        word: None,
        flags: &[],
        valued: &["--app"],
        help: "  sv hook-record --app DIR\n                     what the hook sv connect claude --hook prints runs: adds one line\n                     to DIR's hook record for what Claude Code hands it; not for typing\n",
    },
    Command {
        name: "doctor",
        word: Some("PATH"),
        flags: &[],
        valued: &[],
        help: "  sv doctor [PATH]   is everything ready? which sv this is, whether the folder is in\n                     git, whether stackvet.toml reads and says how to start the app, and\n                     whether Docker can start it; opens no network connection, writes nothing\n",
    },
    Command {
        name: "mcp",
        word: None,
        flags: &["--tools"],
        valued: &["--root", "--time-limit"],
        help: "  sv mcp [--root DIR] [--time-limit SECONDS] [--tools]\n                     serve the checks to an AI coding tool over MCP, for the apps under DIR\n                     (the current folder when none is given);\n                     a check that takes longer than SECONDS (50) is reported as not finished;\n                     --tools also runs the outside tools you have installed, such as Semgrep\n",
    },
];
