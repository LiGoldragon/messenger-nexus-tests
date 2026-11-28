//! The Commander against stub executables written by the test: no network, no
//! Matrix. Each proves the exact argv, the standard input, and how the call's
//! end is mapped.

mod support;

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use communication_commander::{
    Commander, FlowClient, SUBPROCESS_TIME_LIMIT, StateDirectory, StateLock, TimeLimit,
    flow_client::Reply,
    commander::{
        ImageType, UNREADABLE_NOTICE, Upload, event_id, root_event, root_text, thread_event,
    },
    one_shot::block_on,
};
use messenger_core::{
    Content, EventId, ExitStatus, FilePath, FlowFailure, FlowClientPath, MatrixFailure, Subject, Text,
    ThreadId,
    emission::{
        About, Announcing_Data, Deliver_Data, Delivery_Data, PostInThread_Data, PostRoot_Data,
        PostUnreadable_Data, Posting_Data, Rooting_Data,
    },
    operations::Emitting,
};
use datom_codec::{Actualizing, Budget, Datomizable, Path as DatomPath, Potential};
use protos::{Compactable, Protosizable, ReaderBudget};
use signal_flow::{
    Context, DeliveryCursor, Input, Output, RequestId, RetryCause, SendRequest, SendableMessage,
    SendableRequest, SendableRequest_Living_Data, Verbatim, VisibleDeliveryState, VisibleRefusal,
    VisibleSendAcceptance, VisibleSendFailure, VisibleSendFailureReason, VisibleSendReceipt,
};
use support::{CREDENTIALS, ROOM, STORE, Scratch, Stub, channel, one_stub_at_a_time};

const EVENT_LINE: &str = r#"printf '%s\n' '{"event_id":"$x","room_id":"!r"}'"#;

/// The lock a Commander runs under, over a scratch state of its own; its file
/// is the commander's standard input.
fn locked(scratch: &Scratch) -> StateLock {
    StateLock::acquire(&StateDirectory::new(scratch.path().join("state"))).unwrap()
}

fn commander(lock: &StateLock) -> Commander<'_> {
    Commander::new(lock)
}

/// The credentials and store come from the channel the emission carries.
fn paths() -> [String; 2] {
    [format!("--credentials={CREDENTIALS}"), format!("--store={STORE}")]
}

fn expected(rest: &[&str]) -> Vec<String> {
    let mut words: Vec<String> = paths().into();
    words.push(format!("--room={ROOM}"));
    words.extend(rest.iter().map(|word| (*word).to_owned()));
    words
}

fn text(words: &str) -> Content {
    Content::Text(Text(words.into()))
}

fn root(scratch: &Scratch, body: &str, words: &str) -> (Stub, Rooting_Data) {
    let stub = Stub::new(scratch, body);
    let rooted = block_on(commander(&locked(scratch)).post_root(PostRoot_Data {
        channel: channel(&stub.program()),
        subject: Subject("The reset rule".into()),
        content: text(words),
    }));
    (stub, rooted)
}

#[test]
fn post_root_calls_the_commander_with_the_exact_argv() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("root");
    let (stub, rooted) = root(&scratch, EVENT_LINE, "Reset.2 is published.\nSay \"yes\" or no.");
    assert_eq!(rooted, Rooting_Data::Rooted(ThreadId("$x".into())));
    assert_eq!(
        stub.argv().unwrap(),
        expected(&["--event=-", "--print-event-id", "--output=json"])
    );
    let standard_input = stub.stdin();
    assert!(!standard_input.contains('\n'), "one line of JSON: {standard_input}");
    let event: serde_json::Value = serde_json::from_str(&standard_input).unwrap();
    assert_eq!(
        event,
        serde_json::json!({
            "type": "m.room.message",
            "content": {
                "msgtype": "m.text",
                "body": "The reset rule\nReset.2 is published.\nSay \"yes\" or no.",
            },
        })
    );
    assert_eq!(standard_input, root_event("The reset rule", "Reset.2 is published.\nSay \"yes\" or no."));
}

#[test]
fn no_body_of_a_post_is_on_the_commanders_command_line() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("root-argv");
    let (stub, _) = root(&scratch, EVENT_LINE, "a private body");
    assert!(stub.argv().unwrap().iter().all(|word| !word.contains("private body")));
}

#[test]
fn the_root_text_is_the_subject_on_the_first_line_then_the_content() {
    assert_eq!(root_text("Subject", "one\ntwo"), "Subject\none\ntwo");
}

#[test]
fn post_in_thread_sends_the_thread_event_as_escaped_json_on_standard_input() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("thread");
    let stub = Stub::new(&scratch, EVENT_LINE);
    let words = "He said \"hi\"\nsecond line, a backslash \\ too";
    let posted = block_on(commander(&locked(&scratch)).post_in_thread(PostInThread_Data {
        channel: channel(&stub.program()),
        thread_id: ThreadId("$root:matrix.org".into()),
        content: text(words),
    }));
    assert_eq!(posted, Posting_Data::Posted(EventId("$x".into())));
    assert_eq!(
        stub.argv().unwrap(),
        expected(&["--event=-", "--print-event-id", "--output=json"])
    );
    let standard_input = stub.stdin();
    assert!(standard_input.contains(r#"\"hi\""#), "{standard_input}");
    assert!(standard_input.contains(r"\n"), "{standard_input}");
    assert!(!standard_input.contains('\n'), "one line of JSON: {standard_input}");
    let event: serde_json::Value = serde_json::from_str(&standard_input).unwrap();
    assert_eq!(
        event,
        serde_json::json!({
            "type": "m.room.message",
            "content": {
                "msgtype": "m.text",
                "body": words,
                "m.relates_to": { "rel_type": "m.thread", "event_id": "$root:matrix.org" },
            },
        })
    );
    assert_eq!(standard_input, thread_event(&ThreadId("$root:matrix.org".into()), words));
}

#[test]
fn post_unreadable_posts_the_notice_at_room_level_and_returns_its_event_id() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("unreadable");
    let stub = Stub::new(&scratch, EVENT_LINE);
    let announced = block_on(commander(&locked(&scratch)).post_unreadable(PostUnreadable_Data {
        channel: channel(&stub.program()),
    }));
    assert_eq!(announced, Announcing_Data::Posted(EventId("$x".into())));
    assert_eq!(
        stub.argv().unwrap(),
        expected(&[
            &format!("--message={UNREADABLE_NOTICE}"),
            "--print-event-id",
            "--output=json",
        ])
    );
}

#[test]
fn a_notice_that_prints_no_event_id_or_is_killed_is_unobserved() {
    let _one = one_stub_at_a_time();
    for (name, body) in [("unreadable-silent", "exit 0"), ("unreadable-killed", "kill -9 $$")] {
        let scratch = Scratch::new(name);
        let stub = Stub::new(&scratch, body);
        let announced = block_on(commander(&locked(&scratch)).post_unreadable(PostUnreadable_Data {
            channel: channel(&stub.program()),
        }));
        assert_eq!(announced, Announcing_Data::Unposted(MatrixFailure::Unobserved), "{name}");
    }
}

#[test]
fn the_event_id_is_read_from_the_first_json_line_that_carries_one() {
    assert_eq!(
        event_id("a log line\n[1,2]\n{\"room_id\":\"!r\"}\n{\"event_id\":\"$a\",\"room_id\":\"!r\"}\n{\"event_id\":\"$b\"}\n"),
        Some("$a".to_owned())
    );
    assert_eq!(event_id("{\"event_id\":7}\n"), None);
    assert_eq!(event_id("no json here\n"), None);
    assert_eq!(event_id(""), None);
}

fn other(failure: &MatrixFailure) -> &str {
    match failure {
        MatrixFailure::Other(words) => words,
        refused => panic!("expected Other, found {refused:?}"),
    }
}

#[test]
fn exit_one_is_a_matrix_failure_with_its_status_and_its_words() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("exit-one");
    let (_, rooted) = root(&scratch, "echo 'E150: no room' >&2\nexit 1", "x");
    let Rooting_Data::Unrooted(failure) = rooted else {
        panic!("expected Unrooted, found {rooted:?}");
    };
    assert!(other(&failure).contains("status 1"), "{failure:?}");
    assert!(other(&failure).contains("E150: no room"), "{failure:?}");
}

#[test]
fn a_commander_killed_by_a_signal_is_unobserved() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("killed");
    let (_, rooted) = root(&scratch, "kill -9 $$", "x");
    assert_eq!(rooted, Rooting_Data::Unrooted(MatrixFailure::Unobserved));

    let scratch = Scratch::new("killed-thread");
    let stub = Stub::new(&scratch, "kill -9 $$");
    let posted = block_on(commander(&locked(&scratch)).post_in_thread(PostInThread_Data {
        channel: channel(&stub.program()),
        thread_id: ThreadId("$root".into()),
        content: text("x"),
    }));
    assert_eq!(posted, Posting_Data::Unposted(MatrixFailure::Unobserved));
}

#[test]
fn an_exit_without_an_event_id_is_unobserved() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("no-event");
    let (_, rooted) = root(&scratch, "echo 'nothing to see'", "x");
    assert_eq!(rooted, Rooting_Data::Unrooted(MatrixFailure::Unobserved));

    let scratch = Scratch::new("no-event-thread");
    let stub = Stub::new(&scratch, "exit 0");
    let posted = block_on(commander(&locked(&scratch)).post_in_thread(PostInThread_Data {
        channel: channel(&stub.program()),
        thread_id: ThreadId("$root".into()),
        content: text("x"),
    }));
    assert_eq!(posted, Posting_Data::Unposted(MatrixFailure::Unobserved));
}

#[test]
fn a_subject_text_or_room_that_begins_with_a_dash_is_a_value_and_never_an_option() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("dash");
    let stub = Stub::new(&scratch, EVENT_LINE);
    let mut dashed = channel(&stub.program());
    dashed.room_id.0 = "-r".into();
    let rooted = block_on(commander(&locked(&scratch)).post_root(PostRoot_Data {
        channel: dashed,
        subject: Subject("-m".into()),
        content: text("--version -h"),
    }));
    assert_eq!(rooted, Rooting_Data::Rooted(ThreadId("$x".into())));
    let argv = stub.argv().unwrap();
    let mut words: Vec<String> = paths().into();
    words.extend([
        "--room=-r".to_owned(),
        "--event=-".to_owned(),
        "--print-event-id".to_owned(),
        "--output=json".to_owned(),
    ]);
    assert_eq!(argv, words);
    let event: serde_json::Value = serde_json::from_str(&stub.stdin()).unwrap();
    assert_eq!(event["content"]["body"], "-m\n--version -h", "the words go on standard input");
    for word in &argv {
        assert!(
            word == "--print-event-id" || (word.starts_with("--") && word.contains('=')),
            "every value is joined to its option: {word:?}"
        );
    }
}

#[test]
fn an_event_id_printed_before_a_failing_exit_is_the_post_made() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("posted-then-failed");
    let (_, rooted) = root(&scratch, &format!("{EVENT_LINE}\necho 'E999 late' >&2\nexit 1"), "x");
    assert_eq!(rooted, Rooting_Data::Rooted(ThreadId("$x".into())));

    let scratch = Scratch::new("posted-then-killed");
    let stub = Stub::new(&scratch, &format!("{EVENT_LINE}\nkill -9 $$"));
    let posted = block_on(commander(&locked(&scratch)).post_in_thread(PostInThread_Data {
        channel: channel(&stub.program()),
        thread_id: ThreadId("$root".into()),
        content: text("x"),
    }));
    assert_eq!(posted, Posting_Data::Posted(EventId("$x".into())));

    let scratch = Scratch::new("notice-then-killed");
    let stub = Stub::new(&scratch, &format!("{EVENT_LINE}\nkill -9 $$"));
    let announced = block_on(commander(&locked(&scratch)).post_unreadable(PostUnreadable_Data {
        channel: channel(&stub.program()),
    }));
    assert_eq!(announced, Announcing_Data::Posted(EventId("$x".into())));
}

#[test]
fn the_commander_reads_its_input_from_the_locked_file_which_is_emptied_after() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("locked-input");
    let stub = Stub::new(&scratch, &format!("ls -l /proc/$$/fd/0 > \"$here/fd0\"\n{EVENT_LINE}"));
    let posted = block_on(commander(&locked(&scratch)).post_in_thread(PostInThread_Data {
        channel: channel(&stub.program()),
        thread_id: ThreadId("$root".into()),
        content: text("words"),
    }));
    assert_eq!(posted, Posting_Data::Posted(EventId("$x".into())));
    let lock_path = scratch.path().join("state").join("lock");
    let descriptor = std::fs::read_to_string(scratch.path().join("stub/fd0")).unwrap();
    assert!(descriptor.trim_end().ends_with(lock_path.to_str().unwrap()), "{descriptor}");
    assert!(stub.stdin().contains("words"));
    assert_eq!(std::fs::read_to_string(&lock_path).unwrap(), "", "the text is not kept on disk");
}

#[test]
fn a_commander_that_does_not_start_is_a_matrix_failure() {
    let scratch = Scratch::new("absent");
    let absent = scratch.path().join("no-such-commander");
    let rooted = block_on(commander(&locked(&scratch)).post_root(PostRoot_Data {
        channel: channel(&absent),
        subject: Subject("s".into()),
        content: text("x"),
    }));
    let Rooting_Data::Unrooted(failure) = rooted else {
        panic!("expected Unrooted, found {rooted:?}");
    };
    assert!(other(&failure).contains("did not start"), "{failure:?}");
}

const UPLOAD_LINE: &str = r#"{"content_uri": "mxc://matrix.org/up", "decryption_dict": {"v": "v2", "key": {"kty": "oct", "alg": "A256CTR", "ext": true, "k": "somekey", "key_ops": ["encrypt", "decrypt"]}, "iv": "someiv", "hashes": {"sha256": "someSHA"}}, "uuid": "", "start_time": 1.5, "end_time": 2.5, "timeout": 0}"#;

/// A commander that answers an upload with its URI and keys and any other call
/// with an event id.
fn image_commander_body() -> String {
    format!("case \"$3\" in --upload=*) printf '%s\\n' '{UPLOAD_LINE}';; *) {EVENT_LINE};; esac")
}

fn image(scratch: &Scratch, name: &str) -> String {
    let path = scratch.path().join(name);
    std::fs::write(&path, b"\x89PNG\r\n\x1a\n0123456789").unwrap();
    path.to_str().unwrap().to_owned()
}

fn encrypted_file() -> serde_json::Value {
    serde_json::json!({
        "url": "mxc://matrix.org/up",
        "v": "v2",
        "key": { "kty": "oct", "alg": "A256CTR", "ext": true, "k": "somekey", "key_ops": ["encrypt", "decrypt"] },
        "iv": "someiv",
        "hashes": { "sha256": "someSHA" },
    })
}

fn upload_words(path: &str) -> Vec<String> {
    let mut words: Vec<String> = paths().into();
    words.extend([format!("--upload={path}"), "--output=json".to_owned()]);
    words
}

#[test]
fn a_root_image_is_an_encrypted_upload_then_an_image_event_captioned_by_the_subject() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("root-image");
    let stub = Stub::new(&scratch, &image_commander_body());
    let path = image(&scratch, "Picture.PNG");
    let rooted = block_on(commander(&locked(&scratch)).post_root(PostRoot_Data {
        channel: channel(&stub.program()),
        subject: Subject("The reset rule".into()),
        content: Content::Image(FilePath(path.clone())),
    }));
    assert_eq!(rooted, Rooting_Data::Rooted(ThreadId("$x".into())));
    assert_eq!(stub.runs(), 2);
    assert_eq!(stub.argv_of(1).unwrap(), upload_words(&path));
    assert_eq!(stub.stdin_of(1), "", "an upload sends nothing on standard input");
    assert_eq!(
        stub.argv_of(2).unwrap(),
        expected(&["--event=-", "--print-event-id", "--output=json"])
    );
    let event: serde_json::Value = serde_json::from_str(&stub.stdin_of(2)).unwrap();
    assert_eq!(
        event,
        serde_json::json!({
            "type": "m.room.message",
            "content": {
                "msgtype": "m.image",
                "body": "The reset rule",
                "filename": "Picture.PNG",
                "info": { "mimetype": "image/png", "size": 18 },
                "file": encrypted_file(),
            },
        })
    );
}

#[test]
fn an_image_in_a_thread_is_an_encrypted_upload_then_an_image_event_with_the_thread_relation() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("thread-image");
    let stub = Stub::new(&scratch, &image_commander_body());
    let path = image(&scratch, "photo.jpg");
    let posted = block_on(commander(&locked(&scratch)).post_in_thread(PostInThread_Data {
        channel: channel(&stub.program()),
        thread_id: ThreadId("$root:matrix.org".into()),
        content: Content::Image(FilePath(path.clone())),
    }));
    assert_eq!(posted, Posting_Data::Posted(EventId("$x".into())));
    assert_eq!(stub.runs(), 2);
    assert_eq!(stub.argv_of(1).unwrap(), upload_words(&path));
    assert_eq!(
        stub.argv_of(2).unwrap(),
        expected(&["--event=-", "--print-event-id", "--output=json"])
    );
    let standard_input = stub.stdin_of(2);
    assert!(!standard_input.contains('\n'), "one line of JSON: {standard_input}");
    let event: serde_json::Value = serde_json::from_str(&standard_input).unwrap();
    assert_eq!(
        event,
        serde_json::json!({
            "type": "m.room.message",
            "content": {
                "msgtype": "m.image",
                "body": "photo.jpg",
                "filename": "photo.jpg",
                "info": { "mimetype": "image/jpeg", "size": 18 },
                "file": encrypted_file(),
                "m.relates_to": { "rel_type": "m.thread", "event_id": "$root:matrix.org" },
            },
        })
    );
}

#[test]
fn an_upload_without_its_uri_and_keys_posts_nothing() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("upload-empty");
    let stub = Stub::new(&scratch, "echo 'nothing to see'");
    let path = image(&scratch, "picture.png");
    let posted = block_on(commander(&locked(&scratch)).post_in_thread(PostInThread_Data {
        channel: channel(&stub.program()),
        thread_id: ThreadId("$root".into()),
        content: Content::Image(FilePath(path)),
    }));
    let Posting_Data::Unposted(failure) = posted else {
        panic!("expected Unposted, found {posted:?}");
    };
    assert!(other(&failure).contains("no content URI"), "{failure:?}");
    assert_eq!(stub.runs(), 1, "no event was posted after the upload");
}

#[test]
fn an_image_that_is_absent_or_of_no_known_type_is_refused_without_a_call() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("image-refused");
    let stub = Stub::new(&scratch, &image_commander_body());
    let unknown = image(&scratch, "notes.txt");
    let absent = scratch.path().join("absent.png").to_str().unwrap().to_owned();
    for (path, words) in [(unknown, "is not a png"), (absent, "could not be read")] {
        let rooted = block_on(commander(&locked(&scratch)).post_root(PostRoot_Data {
            channel: channel(&stub.program()),
            subject: Subject("s".into()),
            content: Content::Image(FilePath(path)),
        }));
        let Rooting_Data::Unrooted(failure) = rooted else {
            panic!("expected Unrooted, found {rooted:?}");
        };
        assert!(other(&failure).contains(words), "{failure:?}");
    }
    assert_eq!(stub.runs(), 0, "the commander never ran");
}

#[test]
fn the_image_type_is_known_by_the_extension() {
    for (name, mimetype) in [
        ("a.png", Some("image/png")),
        ("a.JPG", Some("image/jpeg")),
        ("a.jpeg", Some("image/jpeg")),
        ("a.gif", Some("image/gif")),
        ("a.webp", Some("image/webp")),
        ("a.svg", None),
        ("a", None),
    ] {
        assert_eq!(ImageType::of(Path::new(name)).map(ImageType::mimetype), mimetype, "{name}");
    }
}

#[test]
fn the_upload_is_read_from_the_first_json_line_that_carries_a_uri_and_keys() {
    let upload = Upload::from_output(&format!("a log line\n{{\"content_uri\":\"mxc://a\"}}\n{UPLOAD_LINE}\n")).unwrap();
    assert_eq!(upload.content_uri, "mxc://matrix.org/up");
    assert_eq!(upload.encrypted_file(), encrypted_file());
    assert_eq!(Upload::from_output("{\"content_uri\":\"mxc://a\",\"decryption_dict\":null}\n"), None);
}

fn deliver_request(stub: &Stub, about: About) -> Deliver_Data {
    Deliver_Data {
        flow_client_path: FlowClientPath(stub.program().to_str().unwrap().into()),
        address: flow::Address {
            aspect: flow::Aspect::Psyche,
            topic: flow::Topic("core".into()),
            model: flow::Model::Fable,
        },
        about,
        text: Text("The answer \"yes\".".into()),
    }
}

/// A signal-flow reply as the flow client prints it: the Output datomized and
/// compacted, one line.
fn printed(reply: &Output) -> String {
    reply.datomize(DatomPath::new()).protosize().compact()
}

/// A stub flow client that prints the reply and exits 0.
fn replying(scratch: &Scratch, reply: &Output) -> Stub {
    Stub::new(scratch, &format!("printf '%s\\n' '{}'", printed(reply)))
}

fn acceptance(state: VisibleDeliveryState) -> VisibleSendAcceptance {
    VisibleSendAcceptance {
        request_id: RequestId("m2x9".into()),
        delivery_cursor: DeliveryCursor(17),
        visible_delivery_state: state,
    }
}

fn accepted(state: VisibleDeliveryState) -> Output {
    Output::SendAccepted(acceptance(state))
}

/// The argument the flow client is given, decoded as signal-flow's Input, as
/// the flow client decodes it.
fn decoded(argument: &str) -> Input {
    let mut budget = Budget {
        remaining: 65_536,
        reader: ReaderBudget::try_from(65_536).unwrap(),
        depth: 0,
        maximum_depth: 1_024,
    };
    Potential::<Input>::from(argument).actualize(&mut budget).unwrap()
}

fn living(context: &str) -> Input {
    Input::Send(SendRequest {
        address: signal_flow::Address {
            aspect: signal_flow::Aspect::Psyche,
            topic: signal_flow::Topic("core".into()),
            model: signal_flow::Model::Fable,
        },
        sendable_message: SendableMessage::MiddleAbrupt(SendableRequest::Living(
            SendableRequest_Living_Data {
                context: Context(context.into()),
                verbatim: Verbatim("The answer \"yes\".".into()),
            },
        )),
    })
}

#[test]
fn deliver_runs_the_flow_client_with_a_middle_abrupt_living_message() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("deliver");
    let stub = replying(&scratch, &accepted(VisibleDeliveryState::Queued));
    let request = deliver_request(&stub, About::Subject(Subject("The reset rule".into())));
    let delivered = block_on(commander(&locked(&scratch)).deliver(request));
    assert_eq!(delivered, Delivery_Data::Delivered);
    let argv = stub.argv().unwrap();
    assert_eq!(
        argv,
        vec![
            "Send.{ { Psyche core Fable } MiddleAbrupt.Living.{ «The reset rule» «The answer \"yes\".» } }"
                .to_owned()
        ]
    );
    assert_eq!(decoded(&argv[0]), living("The reset rule"));
}

#[test]
fn deliver_outside_any_thread_says_so_in_one_place() {
    let scratch = Scratch::new("outside");
    let stub = Stub::new(&scratch, "exit 0");
    let request = deliver_request(&stub, About::Outside);
    assert_eq!(FlowClient::request(&request), living("outside any thread"));
    assert_eq!(
        FlowClient::argument(&request),
        "Send.{ { Psyche core Fable } MiddleAbrupt.Living.{ «outside any thread» «The answer \"yes\".» } }"
    );
}

#[test]
fn deliver_maps_a_refusing_reply_and_an_exit_status() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("refused");
    let refusal = Output::SendRefused(VisibleRefusal::NotConfigured);
    let stub = replying(&scratch, &refusal);
    let delivered = block_on(commander(&locked(&scratch)).deliver(deliver_request(&stub, About::Outside)));
    assert_eq!(
        delivered,
        Delivery_Data::Undelivered(FlowFailure::Refused(printed(&refusal)))
    );
    let scratch = Scratch::new("exited");
    let stub = Stub::new(&scratch, "exit 3");
    let delivered = block_on(commander(&locked(&scratch)).deliver(deliver_request(&stub, About::Outside)));
    assert_eq!(
        delivered,
        Delivery_Data::Undelivered(FlowFailure::Exited(ExitStatus(3)))
    );
}

/// The Flow client's status-0 replies, each decoded as signal-flow's Output
/// and read as accepted, refused or unrecognised; none but an admitted,
/// ongoing Send is accepted.
#[test]
fn a_flow_reply_is_decoded_as_signal_flow_output() {
    let ongoing = [
        VisibleDeliveryState::Queued,
        VisibleDeliveryState::Attempting,
        VisibleDeliveryState::Retryable(RetryCause::HistoryAbsent),
        VisibleDeliveryState::Uncertain,
        VisibleDeliveryState::Delivered,
        VisibleDeliveryState::Read,
        VisibleDeliveryState::Archived,
    ];
    for state in ongoing {
        let reply = accepted(state.clone());
        assert_eq!(Reply::read(&printed(&reply)), Reply::Accepted(acceptance(state)), "{reply:?}");
    }
    let refusing = [
        accepted(VisibleDeliveryState::Failed(VisibleRefusal::Locked)),
        accepted(VisibleDeliveryState::Withdrawn),
        accepted(VisibleDeliveryState::Abandoned),
        Output::SendRefused(VisibleRefusal::Asleep),
        Output::Failed(VisibleSendFailure::Unadmitted(VisibleSendFailureReason::ReceiptUncertain)),
    ];
    for reply in refusing {
        assert_eq!(Reply::read(&printed(&reply)), Reply::Refused(Box::new(reply.clone())), "{reply:?}");
    }
    let queued = printed(&accepted(VisibleDeliveryState::Queued));
    let unrecognised = [
        String::new(),
        "ok".into(),
        "SendAccepted".into(),
        "SendAcceptedLater".into(),
        "SendAccepted.{ m2x9 zero Queued }".into(),
        "SendAccepted.{ m2x9 0 Sleeping }".into(),
        format!("{queued}\n{queued}"),
        printed(&Output::Sent(VisibleSendReceipt(RequestId("m2x9".into())))),
    ];
    for reply in unrecognised {
        assert_eq!(Reply::read(&reply), Reply::Unrecognised, "{reply:?}");
    }
}

#[test]
fn deliver_reports_an_empty_or_unforeseen_reply_with_what_came_back() {
    let _one = one_stub_at_a_time();
    let sent = Output::Sent(VisibleSendReceipt(RequestId("m2x9".into())));
    let ended = accepted(VisibleDeliveryState::Failed(VisibleRefusal::Asleep));
    for (name, body, failure) in [
        ("empty", "exit 0".to_owned(), FlowFailure::Unrecognised(String::new())),
        ("garbled", "echo 'SendAccepted.{'".to_owned(), FlowFailure::Unrecognised("SendAccepted.{".into())),
        (
            "unforeseen",
            format!("printf '%s\\n' '{}'", printed(&sent)),
            FlowFailure::Unrecognised(printed(&sent)),
        ),
        (
            "ended",
            format!("printf '%s\\n' '{}'", printed(&ended)),
            FlowFailure::Refused(printed(&ended)),
        ),
    ] {
        let scratch = Scratch::new(name);
        let stub = Stub::new(&scratch, &body);
        let delivered = block_on(commander(&locked(&scratch)).deliver(deliver_request(&stub, About::Outside)));
        assert_eq!(delivered, Delivery_Data::Undelivered(failure), "{name}");
    }
}

/// A stub that notes its process id, then becomes a sleep that outlives every
/// limit a test sets: `exec`, so killing it leaves no grandchild behind.
const HANGING: &str = "echo $$ > \"$here/pid\"\nexec sleep 30";

/// A time limit short enough for a test.
const SHORT: TimeLimit = TimeLimit(Duration::from_millis(300));

fn stub_process(stub: &Stub) -> PathBuf {
    let pid = std::fs::read_to_string(stub.program().with_file_name("pid")).unwrap();
    PathBuf::from(format!("/proc/{}", pid.trim()))
}

#[test]
fn the_default_time_limit_is_the_named_constant() {
    assert_eq!(TimeLimit::default(), SUBPROCESS_TIME_LIMIT);
    assert_eq!(SUBPROCESS_TIME_LIMIT, TimeLimit(Duration::from_secs(120)));
}

#[test]
fn a_commander_past_its_time_limit_is_killed_and_unobserved_and_gone_before_the_lock_is_free() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("root-hangs");
    let stub = Stub::new(&scratch, HANGING);
    let state = StateDirectory::new(scratch.path().join("state"));
    let lock = StateLock::acquire(&state).unwrap();
    let begun = Instant::now();
    let rooted = block_on(
        Commander::new(&lock)
            .with_time_limit(SHORT)
            .post_root(PostRoot_Data {
                channel: channel(&stub.program()),
                subject: Subject("The reset rule".into()),
                content: text("Reset.2 is published."),
            }),
    );
    assert_eq!(rooted, Rooting_Data::Unrooted(MatrixFailure::Unobserved));
    assert!(begun.elapsed() < Duration::from_secs(10), "the call ends at its limit, not the stub's");
    assert!(!stub_process(&stub).exists(), "the commander is killed and reaped before the call returns");
    drop(lock);
    assert!(
        StateLock::try_acquire(&state).unwrap().is_some(),
        "no commander holds the lock once the call has returned"
    );
}

#[test]
fn an_image_upload_past_its_time_limit_is_unobserved_too() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("upload-hangs");
    let stub = Stub::new(&scratch, HANGING);
    let image = scratch.path().join("picture.png");
    std::fs::write(&image, b"not really a png").unwrap();
    let lock = locked(&scratch);
    let posted = block_on(commander(&lock).with_time_limit(SHORT).post_in_thread(PostInThread_Data {
        channel: channel(&stub.program()),
        thread_id: ThreadId("$root".into()),
        content: Content::Image(FilePath(image.to_str().unwrap().into())),
    }));
    assert_eq!(posted, Posting_Data::Unposted(MatrixFailure::Unobserved));
    assert_eq!(stub.runs(), 1, "nothing is posted after an upload that did not end");
    assert!(!stub_process(&stub).exists());
}

#[test]
fn a_commander_within_its_time_limit_posts_as_before() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("root-in-time");
    let stub = Stub::new(&scratch, &format!("sleep 0.1\n{EVENT_LINE}"));
    let lock = locked(&scratch);
    let rooted = block_on(commander(&lock).with_time_limit(TimeLimit(Duration::from_secs(10))).post_root(PostRoot_Data {
        channel: channel(&stub.program()),
        subject: Subject("The reset rule".into()),
        content: text("Reset.2 is published."),
    }));
    assert_eq!(rooted, Rooting_Data::Rooted(ThreadId("$x".into())));
}

#[test]
fn a_flow_client_past_its_time_limit_is_killed_and_signalled() {
    let _one = one_stub_at_a_time();
    let scratch = Scratch::new("deliver-hangs");
    let stub = Stub::new(&scratch, HANGING);
    let request = deliver_request(&stub, About::Outside);
    let begun = Instant::now();
    let delivered = FlowClient::new(SHORT).deliver(request.clone());
    assert_eq!(delivered, Delivery_Data::Undelivered(FlowFailure::Signalled));
    assert!(begun.elapsed() < Duration::from_secs(10));
    assert!(!stub_process(&stub).exists(), "the client is killed and reaped before the call returns");
    let lock = locked(&scratch);
    let through_commander = block_on(commander(&lock).with_time_limit(SHORT).deliver(request));
    assert_eq!(through_commander, Delivery_Data::Undelivered(FlowFailure::Signalled));
}
