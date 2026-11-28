//! The one-shot command end to end against a stub commander and a stub flow
//! client, in a Place of its own: the binaries as a person runs them, each
//! given one datom pairing the Place with the input.

mod support;

use std::{
    path::Path,
    process::{Command, Output, Stdio},
};

use communication_commander::{
    FileMemory, OneShot, StateDirectory, StateLock, commander::UNREADABLE_NOTICE,
};
use messenger_core::{memory::Notice, operations::Remembering};
use datom_codec::{Datomizable, Path as DatomPath};
use protos::{Compactable, Protosizable};
use signal_flow::{
    Context, DeliveryCursor, Input, RequestId, SendableMessage, SendableRequest,
    SendableRequest_Living_Data, Verbatim, VisibleDeliveryState, VisibleSendAcceptance,
};
use support::{Scratch, Stub, one_stub_at_a_time};

/// A stub flow client printing signal-flow's SendAccepted, Queued, as the
/// flow client prints it: one compact datom line.
fn accepting_flow_client(scratch: &Scratch) -> Stub {
    let reply = signal_flow::Output::SendAccepted(VisibleSendAcceptance {
        request_id: RequestId("m2x9".into()),
        delivery_cursor: DeliveryCursor(0),
        visible_delivery_state: VisibleDeliveryState::Queued,
    });
    let printed = reply.datomize(DatomPath::new()).protosize().compact();
    Stub::new(scratch, &format!("printf '%s\\n' '{printed}'"))
}

/// The Living message of the flow client's one argument, decoded as the flow
/// client decodes it.
fn living_sent(stub: &Stub) -> (String, SendableRequest_Living_Data) {
    let argv = stub.argv().unwrap();
    let Ok(Input::Send(send)) = OneShot::read::<Input>(&argv[0]) else {
        panic!("no Send: {argv:?}");
    };
    let SendableMessage::MiddleAbrupt(SendableRequest::Living(living)) = send.sendable_message else {
        panic!("no MiddleAbrupt Living: {argv:?}");
    };
    (argv[0].clone(), living)
}

const COMMUNICATION: &str = env!("CARGO_BIN_EXE_communication");
const COMMUNICATION_META: &str = env!("CARGO_BIN_EXE_communication-meta");

/// The one datom of a one-shot call: the Place, whose State is `state`, paired
/// with the input.
fn placed(state: &Path, input: &str) -> String {
    format!(
        "{{ {{ «test» «{}» «{}» }} {input} }}",
        state.with_file_name("run").display(),
        state.display()
    )
}

fn run(program: &str, state: &Path, input: &str) -> Output {
    Command::new(program).arg(placed(state, input)).output().unwrap()
}

fn out(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn configure(state: &Path, datom: &str) {
    let output = run(COMMUNICATION_META, state, datom);
    assert_eq!(out(&output), "Configured", "{datom}");
    assert_eq!(output.status.code(), Some(0));
}

/// The sending device's credentials and store, configured under the State.
fn device_settings(state: &Path) -> [String; 2] {
    [
        format!("Configure.CredentialsPath.«{}»", state.join("sending/credentials.json").display()),
        format!("Configure.StorePath.«{}»", state.join("sending/store").display()),
    ]
}

fn configure_device(state: &Path) {
    for datom in device_settings(state) {
        configure(state, &datom);
    }
}

#[test]
fn open_without_configuration_is_refused_and_exits_non_zero() {
    let scratch = Scratch::new("unconfigured");
    let state = scratch.path().join("state");
    let output = run(COMMUNICATION, &state, "Open.{ { Mind core Sol } «Subject» Text.«Words» }");
    assert_eq!(out(&output), "Refused.Unconfigured");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn a_datom_that_does_not_read_exits_two_and_touches_nothing() {
    let scratch = Scratch::new("bad-datom");
    let state = scratch.path().join("state");
    let output = run(COMMUNICATION, &state, "Open.{ }");
    assert_eq!(output.status.code(), Some(2));
    assert!(!state.exists());
    let output = Command::new(COMMUNICATION).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn an_input_without_its_place_exits_two() {
    let output = Command::new(COMMUNICATION).arg("Unread.$utd").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let output = Command::new(COMMUNICATION_META).arg("Observe").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    // The old form, a state directory then the input, is two arguments: refused.
    let scratch = Scratch::new("two-arguments");
    let output = Command::new(COMMUNICATION).arg(scratch.path()).arg("Unread.$utd").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn configure_observe_open_say_and_hear_in_one_state() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("whole");
    let state = scratch.path().join("state");
    let commander = Stub::new(&scratch, r#"printf '%s\n' '{"event_id":"$root1","room_id":"!r"}'"#);
    let flow_scratch = Scratch::new("whole-flow");
    let flow_client = accepting_flow_client(&flow_scratch);

    configure(&state, "Configure.Homeserver.«https://matrix.org»");
    configure(&state, "Configure.RoomId.«#athena-communication-nexus:matrix.org»");
    configure(&state, "Configure.LivingUserId.«@li:matrix.org»");
    configure(&state, &format!("Configure.CommanderPath.«{}»", commander.program().display()));
    configure_device(&state);
    configure(&state, "Configure.Communicator.{ Psyche core Fable }");
    configure(&state, &format!("Configure.FlowClientPath.«{}»", flow_client.program().display()));

    let observed = run(COMMUNICATION_META, &state, "Observe");
    assert_eq!(observed.status.code(), Some(0));
    assert!(out(&observed).starts_with("Observed."), "{}", out(&observed));
    assert!(out(&observed).contains("https://matrix.org"));
    assert!(out(&observed).contains("sending/store"), "the store path is kept in the Memory");

    let opened = run(COMMUNICATION, &state, "Open.{ { Mind core Sol } «The reset rule» Text.«Reset.2 is published.» }");
    assert_eq!(out(&opened), "Opened.$root1", "{}", String::from_utf8_lossy(&opened.stderr));
    let argv = commander.argv().unwrap();
    assert_eq!(argv[..3], [
        format!("--credentials={}", state.join("sending/credentials.json").display()),
        format!("--store={}", state.join("sending/store").display()),
        "--room=#athena-communication-nexus:matrix.org".to_owned(),
    ]);

    let said = run(COMMUNICATION, &state, "Say.{ $root1 Text.«Landed.» }");
    // The stub prints the one event id for every post: Said carries it.
    assert_eq!(out(&said), "Said.$root1", "{}", String::from_utf8_lossy(&said.stderr));
    let thread_event: serde_json::Value = serde_json::from_str(&commander.stdin()).unwrap();
    assert_eq!(thread_event["content"]["body"], "Landed.");

    let unknown = run(COMMUNICATION, &state, "Say.{ $nothing Text.«Lost.» }");
    assert_eq!(out(&unknown), "Refused.UnknownThread.$nothing");
    assert_eq!(unknown.status.code(), Some(1));

    let heard = run(COMMUNICATION, &state, "Heard.{ Some.$root1 Text.«Use it.» }");
    assert_eq!(out(&heard), "HeardAccepted", "{}", String::from_utf8_lossy(&heard.stderr));
    assert_eq!(
        living_sent(&flow_client),
        (
            "Send.{ { Mind core Sol } MiddleAbrupt.Living.{ «The reset rule» «Use it.» } }".to_owned(),
            SendableRequest_Living_Data { context: Context("The reset rule".into()), verbatim: Verbatim("Use it.".into()) },
        )
    );

    let outside = run(COMMUNICATION, &state, "Heard.{ None Text.«Hello.» }");
    assert_eq!(out(&outside), "HeardAccepted");
    assert_eq!(
        living_sent(&flow_client),
        (
            "Send.{ { Psyche core Fable } MiddleAbrupt.Living.{ «outside any thread» Hello. } }".to_owned(),
            SendableRequest_Living_Data { context: Context("outside any thread".into()), verbatim: Verbatim("Hello.".into()) },
        )
    );

    // An Unread carries the event id it could not read; one notice at room level.
    let unread = run(COMMUNICATION, &state, "Unread.$utd1");
    assert_eq!(out(&unread), "UnreadAccepted", "{}", String::from_utf8_lossy(&unread.stderr));
    let again = run(COMMUNICATION, &state, "Unread.$utd2");
    assert_eq!(out(&again), "UnreadAccepted");

    assert!(state.join("memory").exists());
    assert!(state.join("lock").exists());
}

/// Waits up to ten seconds for `ready`, checking every 20 ms.
fn within_ten_seconds(mut ready: impl FnMut() -> bool) -> bool {
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(10) {
        if ready() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    false
}

#[test]
fn a_commander_whose_caller_is_killed_keeps_the_state_locked_until_it_ends() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("orphan");
    let state = scratch.path().join("state");
    let commander = Stub::new(
        &scratch,
        "touch \"$here/started\"\n\
         while [ ! -e \"$here/release\" ]; do sleep 0.02; done\n\
         touch \"$here/ended\"\n\
         printf '%s\\n' '{\"event_id\":\"$e\"}'",
    );
    configure(&state, "Configure.Homeserver.«h»");
    configure(&state, "Configure.RoomId.«!r:h»");
    configure(&state, &format!("Configure.CommanderPath.«{}»", commander.program().display()));
    configure_device(&state);
    let stub = scratch.path().join("stub");

    let mut caller = Command::new(COMMUNICATION)
        .arg(placed(&state, "Open.{ { Mind core Sol } «Subject» Text.«x» }"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    assert!(within_ten_seconds(|| stub.join("started").exists()), "the commander started");
    caller.kill().unwrap();
    caller.wait().unwrap();

    let directory = StateDirectory::new(&state);
    assert!(
        StateLock::try_acquire(&directory).unwrap().is_none(),
        "the orphaned commander still holds the lock"
    );
    std::fs::write(stub.join("release"), "").unwrap();
    assert!(
        within_ten_seconds(|| StateLock::try_acquire(&directory).unwrap().is_some()),
        "the lock is free once the commander has ended"
    );
    assert!(stub.join("ended").exists());
}

#[test]
fn a_killed_commander_is_answered_unobserved_typed() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("unobserved");
    let state = scratch.path().join("state");
    // The first run posts the root; every later run is killed by a signal.
    let commander = Stub::new(
        &scratch,
        r#"if [ "$run" = 1 ]; then printf '%s\n' '{"event_id":"$root1","room_id":"!r"}'; else kill -9 $$; fi"#,
    );
    configure(&state, "Configure.Homeserver.«https://matrix.org»");
    configure(&state, "Configure.RoomId.«#athena-communication-nexus:matrix.org»");
    configure(&state, &format!("Configure.CommanderPath.«{}»", commander.program().display()));
    configure_device(&state);

    let opened = run(COMMUNICATION, &state, "Open.{ { Mind core Sol } «Subject» Text.«Root.» }");
    assert_eq!(out(&opened), "Opened.$root1", "{}", String::from_utf8_lossy(&opened.stderr));

    let said = run(COMMUNICATION, &state, "Say.{ $root1 Text.«Lost?» }");
    assert_eq!(out(&said), "Refused.MatrixFailure.Unobserved", "{}", String::from_utf8_lossy(&said.stderr));
    assert_eq!(said.status.code(), Some(1));
    assert_eq!(commander.runs(), 2);
}

#[test]
fn a_typed_input_runs_as_its_datom_does() {
    use messenger_core::{EventId, signal::Input};
    let scratch = Scratch::new("typed");
    let state = scratch.path().join("state");
    // Unconfigured: the notice is refused the same way by both routes.
    let typed = OneShot::new(&state).ordinary_input(Input::Unread(EventId("$utd".into()))).unwrap();
    let text = OneShot::ordinary(&placed(&state, "Unread.$utd")).unwrap();
    assert_eq!(typed, text);
    assert_eq!(typed.text, "Refused.Unconfigured");
    assert!(typed.refused);
}

#[test]
fn two_calls_at_once_each_see_the_other_whole() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("concurrent");
    let state = scratch.path().join("state");
    let commander = Stub::new(&scratch, "sleep 1\nprintf '%s\\n' '{\"event_id\":\"$e\"}'");
    let [credentials, store] = device_settings(&state);
    for datom in [
        "Configure.Homeserver.«h»",
        "Configure.RoomId.«!r:h»",
        &format!("Configure.CommanderPath.«{}»", commander.program().display()),
        &credentials,
        &store,
    ] {
        assert_eq!(OneShot::meta(&placed(&state, datom)).unwrap().text, "Configured");
    }
    let handles: Vec<_> = (0..4)
        .map(|number| {
            let state = state.clone();
            std::thread::spawn(move || {
                let datom = format!("Open.{{ {{ Mind core Sol }} «Subject {number}» Text.«x» }}");
                OneShot::ordinary(&placed(&state, &datom)).unwrap().text
            })
        })
        .collect();
    for handle in handles {
        assert_eq!(handle.join().unwrap(), "Opened.$e");
    }
    // The memory kept every opening: none was lost to another's write.
    let kept = FileMemory::new(state.join("memory")).recall().unwrap();
    assert_eq!(kept.thread_vector.len(), 4);
}

/// The one-notice rule, as a person meets it through the command: the first
/// Unread posts one room-level notice, every further Unread is withheld until
/// a message has next been Heard, and the Unread after that posts again.
#[test]
fn unread_posts_one_notice_until_a_message_is_next_heard() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("one-notice");
    let state = scratch.path().join("state");
    // Each run of the commander adds one line to `posts` beside it.
    let commander = Stub::new(
        &scratch,
        r#"echo posted >> "$here/posts"
printf '%s\n' '{"event_id":"$notice","room_id":"!r"}'"#,
    );
    let posts = || {
        std::fs::read_to_string(commander.program().with_file_name("posts"))
            .map(|text| text.lines().count())
            .unwrap_or(0)
    };
    let flow_scratch = Scratch::new("one-notice-flow");
    let flow_client = accepting_flow_client(&flow_scratch);

    configure(&state, "Configure.Homeserver.«https://matrix.org»");
    configure(&state, "Configure.RoomId.«#athena-communication-nexus:matrix.org»");
    configure(&state, &format!("Configure.CommanderPath.«{}»", commander.program().display()));
    configure_device(&state);
    configure(&state, "Configure.Communicator.{ Psyche core Fable }");
    configure(&state, &format!("Configure.FlowClientPath.«{}»", flow_client.program().display()));
    let notice = || FileMemory::new(state.join("memory")).recall().unwrap().notice;

    let first = run(COMMUNICATION, &state, "Unread.$utd");
    assert_eq!(out(&first), "UnreadAccepted", "{}", String::from_utf8_lossy(&first.stderr));
    assert_eq!(first.status.code(), Some(0));
    assert_eq!(posts(), 1);
    assert!(commander.argv().unwrap().contains(&format!("--message={UNREADABLE_NOTICE}")));
    assert_eq!(notice(), Notice::Announced);

    for _ in 0..2 {
        let withheld = run(COMMUNICATION, &state, "Unread.$utd");
        assert_eq!(out(&withheld), "UnreadAccepted");
        assert_eq!(withheld.status.code(), Some(0));
    }
    assert_eq!(posts(), 1, "a withheld Unread calls the commander not at all");
    assert_eq!(notice(), Notice::Announced);

    let heard = run(COMMUNICATION, &state, "Heard.{ None Text.«Can you read this?» }");
    assert_eq!(out(&heard), "HeardAccepted", "{}", String::from_utf8_lossy(&heard.stderr));
    assert_eq!(notice(), Notice::Quiet);
    assert_eq!(posts(), 1, "a Heard posts nothing to the room");

    let again = run(COMMUNICATION, &state, "Unread.$utd");
    assert_eq!(out(&again), "UnreadAccepted");
    assert_eq!(posts(), 2);
    assert_eq!(notice(), Notice::Announced);
}

/// What the Nexus remembers of hearing is in the Memory alone: an event the
/// hearing translator admits runs once, is remembered once accepted, and a
/// refused one is not remembered.
#[test]
fn an_admitted_event_runs_once_and_is_remembered_in_the_memory() {
    use communication_commander::Admitting;
    use messenger_core::{
        EventId,
        memory::{Admission, Admitted, EventTime, Reached, Since, Waiting},
        signal::Input,
    };
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("admit");
    let state = scratch.path().join("state");
    let unread = Admitted { admission: Admission::Unread, event_id: EventId("$utd".into()) };
    let input = || Input::Unread(EventId("$utd".into()));

    // Unconfigured: refused, and not remembered.
    let refused = OneShot::new(&state).admit(unread.clone(), input()).unwrap();
    assert!(matches!(refused, Admitting::Answered(ref answer) if answer.refused), "{refused:?}");
    assert!(OneShot::new(&state).hearing().unwrap().admitted_vector.is_empty());

    let commander = Stub::new(&scratch, r#"printf '%s\n' '{"event_id":"$notice"}'"#);
    configure(&state, "Configure.Homeserver.«h»");
    configure(&state, "Configure.RoomId.«!r:h»");
    configure(&state, &format!("Configure.CommanderPath.«{}»", commander.program().display()));
    configure_device(&state);
    let accepted = OneShot::new(&state).admit(unread.clone(), input()).unwrap();
    assert!(matches!(accepted, Admitting::Answered(ref answer) if answer.text == "UnreadAccepted"), "{accepted:?}");
    assert_eq!(OneShot::new(&state).admit(unread.clone(), input()).unwrap(), Admitting::AlreadyAdmitted);
    assert_eq!(commander.runs(), 1, "an event admitted already runs nothing");
    assert_eq!(OneShot::new(&state).hearing().unwrap().admitted_vector, vec![unread]);

    OneShot::new(&state).begin_hearing(Since(42)).unwrap();
    assert_eq!(OneShot::new(&state).hearing().unwrap().since_option, Some(Since(42)));

    // What else is remembered of hearing is changed under the same lock, and
    // leaves the rest as it stood.
    let waiting = Waiting { event_id: EventId("$waits".into()), event_time: EventTime(43) };
    OneShot::new(&state)
        .remember_hearing(|hearing| {
            hearing.waiting_vector = vec![waiting.clone()];
            hearing.reached_option = Some(Reached(43));
        })
        .unwrap();
    let hearing = OneShot::new(&state).hearing().unwrap();
    assert_eq!(hearing.waiting_vector, vec![waiting]);
    assert_eq!(hearing.reached_option, Some(Reached(43)));
    assert_eq!(hearing.since_option, Some(Since(42)));
}
