//! The one lock over the state: a second holder waits.

mod support;

use std::{sync::mpsc, thread, time::Duration};

use communication_commander::{StateDirectory, StateLock};
use support::Scratch;

#[test]
fn a_held_lock_is_not_given_again_until_it_is_dropped() {
    let scratch = Scratch::new("lock-try");
    let state = StateDirectory::new(scratch.path());
    let held = StateLock::acquire(&state).unwrap();
    assert!(StateLock::try_acquire(&state).unwrap().is_none());
    drop(held);
    let again = StateLock::try_acquire(&state).unwrap();
    assert!(again.is_some());
}

#[test]
fn a_second_locker_waits_for_the_first() {
    let scratch = Scratch::new("lock-wait");
    let state = StateDirectory::new(scratch.path());
    let held = StateLock::acquire(&state).unwrap();
    let (acquired, waiting) = mpsc::channel();
    let second = StateDirectory::new(scratch.path());
    let waiter = thread::spawn(move || {
        let lock = StateLock::acquire(&second).unwrap();
        acquired.send(()).unwrap();
        drop(lock);
    });
    assert!(
        waiting.recv_timeout(Duration::from_millis(400)).is_err(),
        "the second locker must wait while the first holds the lock"
    );
    drop(held);
    waiting
        .recv_timeout(Duration::from_secs(10))
        .expect("the second locker takes the lock once the first lets go");
    waiter.join().unwrap();
}

#[test]
fn the_file_given_to_a_commander_holds_its_input_and_the_lock_after_the_holder_is_dropped() {
    let scratch = Scratch::new("lock-given");
    let state = StateDirectory::new(scratch.path());
    let held = StateLock::acquire(&state).unwrap();
    let mut given = held.standard_input("the event").unwrap();
    drop(held);
    assert!(
        StateLock::try_acquire(&state).unwrap().is_none(),
        "the descriptor given away still holds the lock"
    );
    let mut input = String::new();
    std::io::Read::read_to_string(&mut given, &mut input).unwrap();
    assert_eq!(input, "the event");
    drop(given);
    assert!(StateLock::try_acquire(&state).unwrap().is_some());
}

#[test]
fn the_state_directory_and_the_lock_are_their_owners_alone() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("lock-modes");
    let root = scratch.path().join("state");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    let state = StateDirectory::new(&root);
    let held = StateLock::acquire(&state).unwrap();
    let mode = |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&root), 0o700, "a state directory made 755 before is made 700");
    assert_eq!(mode(&state.lock_path()), 0o600);
    drop(held);
}
