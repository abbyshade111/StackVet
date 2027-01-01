//! Tests of the judge the hostile folders are put to.

use super::*;

/// Backlog 1024: the time a program is given is not spent waiting for dozens of others.
#[test]
fn no_more_programs_run_at_once_than_there_are_turns() {
    let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..Turn::all() * 5 {
            scope.spawn(|| {
                let _turn = Turn::next();
                most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(20));
                now.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    assert_eq!(most.into_inner(), Turn::all());
    assert_eq!(*TAKEN.lock().unwrap(), 0, "every turn was given back");
}
