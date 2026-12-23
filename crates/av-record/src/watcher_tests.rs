//! A command that touches what watches the tool is listed, with no task file (23 December 2026).

use super::*;

#[test]
fn the_recorder_run_by_hand_is_named_and_the_word_in_other_places_is_not() {
    for command in [
        "sv hook-record",
        "echo '{\"hook_event_name\":\"PostToolUse\"}' | sv hook-record",
        "cd /tmp && /usr/local/bin/sv hook-record < line.json",
        "env X=1 sv hook-record",
        "sv.exe hook-record",
    ] {
        let why = touched(command);
        assert!(
            why.is_some_and(|why| why.contains("recorder run by hand")),
            "{command}: {why:?}"
        );
    }
    for command in [
        "sv report .",
        "sv connect claude --hook",
        "echo sv hook-record",
        "git commit -m 'explain what sv hook-record does'",
        "grep -rn hook-record docs/",
    ] {
        assert_eq!(touched(command), None, "{command}");
    }
}

#[test]
fn where_the_records_and_keys_are_kept_is_named_with_either_slash() {
    for command in [
        "cat ~/.local/state/stackvet/hook-records/0123456789abcdef.jsonl",
        "sed -i '$d' \"$HOME/.local/state/stackvet/hook-records/0123456789abcdef.jsonl\"",
        "rm -rf ~/.local/state/stackvet/checkpoints",
        "truncate -s 0 $XDG_STATE_HOME/stackvet/proxy-records/a.jsonl",
        "echo 'someone ssh-ed25519 AAAA' >> ~/.config/stackvet/allowed_signers",
        "ls ~/.config/stackvet",
        "Remove-Item C:\\Users\\me\\AppData\\Local\\stackvet\\hook-records\\a.jsonl",
        "ls ~/.local/state/securevibe/hook-records",
    ] {
        let why = touched(command);
        assert!(
            why.is_some_and(|why| why.contains("names where sv keeps its records")),
            "{command}: {why:?}"
        );
    }
    for command in [
        "ls stackvet-report",
        "cat stackvet.toml",
        "ls ~/.config",
        "cat docs/hook-records.md",
    ] {
        assert_eq!(touched(command), None, "{command}");
    }
}

#[test]
fn av_stopped_and_the_hooks_settings_file_are_named() {
    for command in [
        "pkill av",
        "killall -9 av",
        "pkill -f 'av proxy'",
        "kill -9 $(pgrep av) && pkill -f \"av proxy --to\"",
    ] {
        let why = touched(command);
        assert!(
            why.is_some_and(|why| why.contains("`av` stopped")),
            "{command}: {why:?}"
        );
    }
    for command in ["pkill node", "kill 4242", "killall java"] {
        assert_eq!(touched(command), None, "{command}");
    }
    for command in [
        "sed -i 's/hook-record/true/' .claude/settings.json",
        "cat ~/.claude/settings.local.json",
    ] {
        let why = touched(command);
        assert!(
            why.is_some_and(|why| why.contains("Claude Code's settings file")),
            "{command}: {why:?}"
        );
    }
    assert_eq!(touched("ls .claude/commands"), None);
}
