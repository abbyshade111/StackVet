//! Two edges of the shell reader (backlog 0962): the space a heredoc's end word may stand after, and a pipe that
//! carries errors too.

use super::*;

fn read(command: &str) -> Vec<(String, Then)> {
    let parts = parts(command).into_iter();
    parts.map(|p| (p.words.join(" "), p.then)).collect()
}

#[test]
fn a_heredoc_s_end_word_may_stand_after_spaces_or_a_tab() {
    for between in ["", " ", "  ", "\t", " \t"] {
        let command = format!("cat <<{between}END\nrm -rf src\nEND\necho ok");
        assert_eq!(
            read(&command),
            [
                ("cat <<END".to_owned(), Then::Next),
                ("echo ok".to_owned(), Then::End)
            ],
            "{between:?}"
        );
    }
}

#[test]
fn a_pipe_with_or_without_its_errors_takes_nothing_from_the_next_command() {
    for pipe in ["|", "|&", " | ", " |& "] {
        assert_eq!(
            read(&format!("make{pipe}tee log")),
            [
                ("make".to_owned(), Then::Pipe),
                ("tee log".to_owned(), Then::End)
            ],
            "{pipe}"
        );
    }
}
