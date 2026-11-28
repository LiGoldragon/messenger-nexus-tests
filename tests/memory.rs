//! The file Memory: a round trip, a blank start, and a refusal on a bad file.

mod support;

use communication_commander::FileMemory;
use messenger_core::{
    CommanderPath, Configuration, CredentialsPath, EventId, StorePath, Homeserver, Refusal, RoomId, Subject, Thread, ThreadId,
    memory::{
        Admission, Admitted, Ciphertext, EventTime, Hearing, Notice, Reached, Since, State, Undecrypted, Waiting,
    },
    operations::Remembering,
};
use support::Scratch;

fn address() -> flow::Address {
    flow::Address {
        aspect: flow::Aspect::Mind,
        topic: flow::Topic("subjectOwner".into()),
        model: flow::Model::Sol,
    }
}

fn state() -> State {
    State {
        thread_vector: vec![Thread {
            thread_id: ThreadId("$root:matrix.org".into()),
            address: address(),
            subject: Subject("The reset rule".into()),
        }],
        configuration: Configuration {
            homeserver_option: Some(Homeserver("https://matrix.org".into())),
            room_id_option: Some(RoomId("#room:matrix.org".into())),
            living_user_id_option: None,
            commander_path_option: Some(CommanderPath("/bin/matrix-commander".into())),
            address_option: Some(address()),
            flow_client_path_option: None,
            credentials_path_option: Some(CredentialsPath("/state/sending/credentials.json".into())),
            store_path_option: Some(StorePath("/state/sending/store".into())),
        },
        notice: Notice::Announced,
        hearing: Hearing {
            since_option: Some(Since(1_700_000_000_000)),
            admitted_vector: vec![Admitted {
                admission: Admission::Unread,
                event_id: EventId("$utd:matrix.org".into()),
            }],
            waiting_vector: vec![Waiting {
                event_id: EventId("$waits:matrix.org".into()),
                event_time: EventTime(1_700_000_000_500),
            }],
            undecrypted_vector: vec![Undecrypted {
                event_id: EventId("$utd:matrix.org".into()),
                event_time: EventTime(1_700_000_000_400),
                ciphertext: Ciphertext(r#"{"content":{"ciphertext":"sealed"}}"#.into()),
            }],
            reached_option: Some(Reached(1_700_000_000_500)),
        },
    }
}

#[test]
fn a_replaced_state_is_recalled_by_a_new_memory_of_the_same_file() {
    let scratch = Scratch::new("round-trip");
    let path = scratch.path().join("memory");
    let mut memory = FileMemory::new(&path);
    memory.replace(state()).unwrap();
    assert_eq!(memory.recall().unwrap(), state());
    assert_eq!(FileMemory::new(&path).recall().unwrap(), state());
    let mut changed = state();
    changed.notice = Notice::Quiet;
    changed.thread_vector.clear();
    memory.replace(changed.clone()).unwrap();
    assert_eq!(FileMemory::new(&path).recall().unwrap(), changed);
    assert!(!scratch.path().join("memory.writing").exists(), "no temporary file is left");
}

#[test]
fn a_memory_nothing_was_kept_in_is_blank() {
    let scratch = Scratch::new("blank");
    let recalled = FileMemory::new(scratch.path().join("memory")).recall().unwrap();
    assert!(recalled.thread_vector.is_empty());
    assert_eq!(recalled.notice, Notice::Quiet);
    assert_eq!(recalled.configuration.homeserver_option, None);
    assert_eq!(recalled.configuration.commander_path_option, None);
    assert_eq!(recalled.hearing.since_option, None);
    assert!(recalled.hearing.admitted_vector.is_empty());
    assert!(recalled.hearing.waiting_vector.is_empty());
    assert!(recalled.hearing.undecrypted_vector.is_empty());
    assert_eq!(recalled.hearing.reached_option, None);
}

#[test]
fn a_file_that_is_not_a_memory_is_refused() {
    let scratch = Scratch::new("corrupt");
    let path = scratch.path().join("memory");
    std::fs::write(&path, b"not an archive").unwrap();
    assert!(matches!(
        FileMemory::new(&path).recall(),
        Err(Refusal::Memory(_))
    ));
}

#[test]
fn the_memory_file_is_its_owners_alone() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("memory-mode");
    let path = scratch.path().join("memory");
    std::fs::write(scratch.path().join("memory.writing"), b"left by an earlier run").unwrap();
    std::fs::set_permissions(scratch.path().join("memory.writing"), std::fs::Permissions::from_mode(0o644)).unwrap();
    FileMemory::new(&path).replace(state()).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
}
