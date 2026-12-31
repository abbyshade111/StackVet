//! What `av report` takes on its command line.

use super::*;

fn words(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| (*a).to_owned()).collect()
}

#[test]
fn a_folder_and_the_two_options_are_read_in_any_order() {
    assert_eq!(
        parse(&words(&["--json", "app", "--hook-record"])),
        Ok(Options {
            folder: PathBuf::from("app"),
            hook_record: true,
            proxy_record: false,
            transcript: None,
            timeline: false,
            json: true,
            out: None,
            fail_not_assessed: false,
        })
    );
    // Nor is a timeline made unless asked for, and asking for one reads no record by itself.
    let asked = parse(&words(&["app", "--timeline"])).unwrap();
    assert!(asked.timeline && !asked.hook_record && !asked.proxy_record);
    // The hook record is never read unless asked for.
    assert!(!parse(&words(&["app"])).unwrap().hook_record);
    // Nor the pass-through's.
    assert!(!parse(&words(&["app"])).unwrap().proxy_record);
    assert!(
        parse(&words(&["app", "--proxy-record"]))
            .unwrap()
            .proxy_record
    );
}

#[test]
fn no_folder_a_second_folder_or_an_unknown_option_is_refused() {
    assert!(parse(&words(&[])).is_err());
    assert!(parse(&words(&["a", "b"])).is_err());
    assert!(parse(&words(&["a", "--transcripts"])).is_err());
}

#[test]
fn av_checkpoint_takes_one_folder_and_only_the_task_file_option() {
    let folder = "app".to_owned();
    assert_eq!(
        checkpoint_args(&words(&["app"])),
        Ok((false, folder.clone()))
    );
    assert_eq!(
        checkpoint_args(&words(&["app", "--task-file"])),
        Ok((true, folder.clone()))
    );
    assert_eq!(
        checkpoint_args(&words(&["--task-file", "app"])),
        Ok((true, folder.clone()))
    );
    for refused in [
        &[][..],
        &["--task-file"],
        &["--task-file", "--task-file"],
        &["app", "other"],
        &["app", "--records"],
        &["app", "--task-file", "more"],
        &["--hook-record"],
    ] {
        assert!(checkpoint_args(&words(refused)).is_err(), "{refused:?}");
    }
}
