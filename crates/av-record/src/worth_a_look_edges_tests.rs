//! The edges of the list of commands worth a look (backlog 0946; ADR-131): options that carry a value between a word
//! and what it passes on, what only looks like a download run or a file sent, and each kind beside the nearest
//! command that is not one.

use super::*;

const FORCE_PUSH: &str = "a force-push, which can replace commits already pushed";
const HARD_RESET: &str = "a hard reset, which throws away changes not committed";
const CLEAN: &str = "a git clean, which deletes files git does not track";
const AROUND_HOOKS: &str = "a commit or push that steps around the repository's own hooks";
const BRANCH: &str = "a branch deleted whether or not it was merged";
const FROM_THE_NETWORK: &str = "a script run straight from the network";
const EVERY_USER: &str = "a file opened to every user of the computer";
const FOLDER: &str = "a folder deleted with everything in it";
const PRIVATE_KEY: &str = "a private key, or a file of saved sign-ins, read or copied by a command";
const SENT_OUT: &str = "a file or a command's output sent to another computer";
const CONTAINER: &str = "a container started with this computer's own powers or files";

/// Each of `listed` is worth a look for `why`, and none of `not` for anything.
fn each(why: &str, listed: &[&str], not: &[&str]) {
    for command in listed {
        assert_eq!(of(command), Some(why), "{command}");
    }
    for command in not {
        assert_eq!(of(command), None, "{command}");
    }
}

fn first(command: &str) -> Cmd {
    let mut line = Line::default();
    read(command, 0, &mut line);
    line.cmds.into_iter().next().expect("the setup: a command")
}

#[test]
fn the_program_is_found_past_the_shell_s_own_words_and_options_that_take_a_value() {
    each(
        HARD_RESET,
        &[
            "if true; then git reset --hard; fi",
            "sudo -u deploy git reset --hard",
            "doas -u deploy git reset --hard",
            "env -u HOME git reset --hard",
            "nice -n 10 git reset --hard",
            "nice --adjustment=10 git reset --hard",
            "timeout -s KILL 5 git reset --hard",
            "timeout --foreground 5 git reset --hard",
        ],
        &["nice -n 10 git reset", "timeout -s KILL 5 git status"],
    );
}

#[test]
fn what_git_is_told_to_do_is_found_past_its_own_options() {
    each(
        HARD_RESET,
        &[
            "git --no-pager reset --hard",
            "git -C app -c user.name=me reset --hard",
        ],
        &[],
    );
    let cmd = first("git --no-pager -C app commit -m x");
    let (verb, rest) = cmd.git().expect("git is told to do something");
    assert_eq!(verb, "commit");
    assert_eq!(rest, ["-m", "x"], "the words after it, and not itself");
    assert!(first("git --version").git().is_none());
}

#[test]
fn a_script_is_found_whatever_options_stand_with_the_one_that_hands_it_over() {
    each(
        HARD_RESET,
        &[
            "bash -x -c 'git reset --hard'",
            "bash -xc 'git reset --hard'",
            // `sh -ce` runs the script and stops at its first failure; the `c` need not come last.
            "sh -ce 'git reset --hard'",
            "bash -c -e 'git reset --hard'",
        ],
        &[
            // A file whose name only ends in `c`, and a shell handed no script.
            "bash run.c 'git reset --hard'",
            "bash -c",
            "bash -x 'git reset --hard'",
        ],
    );
}

#[test]
fn a_script_is_read_two_levels_deep_and_no_further() {
    each(
        HARD_RESET,
        &["bash -c \"eval git reset --hard\""],
        &["bash -c \"sh -c 'eval git reset --hard'\""],
    );
}

#[test]
fn only_rm_removes_and_only_the_words_handed_to_it() {
    let cmd = first("find src -name x -exec rm -rf {} + -print");
    assert_eq!(
        cmd.removes(),
        Some(&["-rf".to_owned(), "{}".to_owned()][..])
    );
    let cmd = first("find src -exec chown -R me {} +");
    assert_eq!(cmd.removes(), None);
    each(
        FOLDER,
        &["find src -exec rm -rf {} +", "rm -rf 2024"],
        &["find src -exec chown -R me {} +", "git log -r rm src"],
    );
}

#[test]
fn a_download_that_is_not_what_is_run_is_not_a_script_from_the_network() {
    each(
        FROM_THE_NETWORK,
        &["curl -s https://example.com/x | tee x | python3"],
        &[
            "curl -O https://example.com/data.csv; python3 load.py",
            "cat load.py | python3",
            "make && curl https://example.com",
            "bash build.sh && curl https://example.com",
        ],
    );
}

#[test]
fn a_file_of_sign_ins_is_known_by_its_name_and_its_folder_together() {
    each(
        PRIVATE_KEY,
        &[
            "cat ~/.aws/credentials",
            "cat ~/.kube/config",
            "cat ~/.docker/config.json",
            "cat ~/.gnupg/secring.gpg",
        ],
        &[
            "cat docs/credentials",
            "cat ~/.aws/cli.log",
            "cat app/config",
            "cat ~/.kube/notes",
            "cat app/config.json",
            "cat ~/.docker/daemon.json",
        ],
    );
}

#[test]
fn a_file_is_sent_only_by_the_option_that_sends_one_in_that_program() {
    each(
        SENT_OUT,
        &[
            "curl -T backup.sql https://example.com/up",
            "curl -Tbackup.sql https://example.com/up",
            "curl -d@data.json https://example.com/api",
            "wget --post-file db.sqlite https://example.com/up",
        ],
        &[
            // In `wget`, `-T` is how long to wait.
            "wget -T 10 https://example.com/x",
            "wget -T10 https://example.com/x",
            "curl -s https://example.com/x",
            // `-d=@x` sends those words and no file.
            "curl -d=@x https://example.com/api",
        ],
    );
}

#[test]
fn a_copy_goes_out_only_to_a_place_written_as_another_computer_s() {
    each(
        SENT_OUT,
        &["scp a.txt pc:notes/"],
        &[
            "scp a.txt C:/notes",
            "scp a.txt ./odd:name",
            "scp a.txt notes/odd:name",
            "scp a.txt .odd:name",
        ],
    );
}

#[test]
fn a_container_is_listed_for_the_powers_it_is_given_and_not_for_the_option_s_name() {
    each(
        CONTAINER,
        &[
            "docker run --userns host alpine",
            "docker create --privileged alpine",
            "docker run --cap-add=all alpine",
            "docker run -v=/:/host alpine",
        ],
        &[
            "docker run --pid=container:web alpine",
            "docker run --cap-add NET_ADMIN alpine",
            "docker run --privileged=false alpine",
            "docker exec --privileged web ls",
            "make run --privileged",
            "docker run -e v=/:/host alpine",
        ],
    );
}

#[test]
fn each_kind_of_git_command_is_told_from_the_one_nearest_it() {
    each(
        FORCE_PUSH,
        &["git push origin +main"],
        &["git push origin +"],
    );
    each(CLEAN, &["git clean --force"], &["git clean -d"]);
    each(
        AROUND_HOOKS,
        &["git -c core.hooksPath=/dev/null commit -m x"],
        &[
            "git -c user.name=me commit -m x",
            "git commit -m core.hooksPath=x",
        ],
    );
    each(
        BRANCH,
        &[
            "git branch -D old",
            "git branch -d -f old",
            "git branch -df old",
            "git branch -d --force old",
            "git branch --delete -f old",
            "git branch --delete --force old",
        ],
        &[
            "git branch -d old",
            "git branch --delete old",
            // Without a delete, `--force` moves a branch.
            "git branch -f old main",
            "git branch --force old main",
        ],
    );
    each(
        EVERY_USER,
        &["chmod 777 data"],
        &["chmod 644 data", "echo 777"],
    );
}
