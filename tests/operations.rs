use flow::{Address, Aspect, Model, Topic};
use messenger_core::{
    Channel, CommanderPath, Configuration, Content, CredentialsPath, EventId, FlowClientPath,
    Homeserver, StorePath,
    LivingUserId, MatrixFailure, Reason, Refusal, RoomId, Setting, Subject, Text, ThreadId,
    emission::{
        About, Announcing_Data, Deliver_Data, Delivery_Data, Emission, PostInThread_Data,
        PostRoot_Data, PostUnreadable_Data, Posting_Data, Rooting_Data,
    },
    memory::{self, Notice, State},
    operation::{
        Configuring_Data, Observing_Data, Operation, Operation_Hearing_Data,
        Operation_Opening_Data, Operation_Saying_Data, Outcome, Outcome_Hearing_Data,
        Outcome_Opening_Data, Outcome_Saying_Data, Unreadable_Data,
    },
    signal::Output,
    operations::{
        Attempting, Configuring, Emitting, Hearing, Messenger, Opening, Remembering, Saying,
        Unreading,
    },
};

/// The channel the fixture's configuration gives: what every room emission carries.
fn fixture_channel() -> Channel {
    Channel {
        homeserver: Homeserver("http://127.0.0.1".into()),
        room_id: RoomId("!isolated:fixture.invalid".into()),
        commander_path: CommanderPath("/fixture/matrix-commander".into()),
        credentials_path: CredentialsPath("/fixture/sending/credentials.json".into()),
        store_path: StorePath("/fixture/sending/store".into()),
    }
}

fn fixture_flow_client_path() -> FlowClientPath {
    FlowClientPath("/fixture/flow".into())
}

struct CellMemory {
    state: State,
    recall_failure: Option<Refusal>,
    replacement_failure: Option<Refusal>,
}
impl Remembering for CellMemory {
    fn recall(&mut self) -> Result<State, Refusal> {
        match &self.recall_failure {
            Some(refusal) => Err(refusal.clone()),
            None => Ok(self.state.clone()),
        }
    }
    fn replace(&mut self, state: State) -> Result<(), Refusal> {
        match &self.replacement_failure {
            Some(refusal) => Err(refusal.clone()),
            None => {
                self.state = state;
                Ok(())
            }
        }
    }
}

struct RecordingEmission {
    seen: Vec<Emission>,
    rooting: Rooting_Data,
    posting: Posting_Data,
    delivery: Delivery_Data,
    announcing: Announcing_Data,
}
impl Emitting for RecordingEmission {
    async fn post_root(&mut self, request: PostRoot_Data) -> Rooting_Data {
        self.seen.push(Emission::PostRoot(request));
        self.rooting.clone()
    }
    async fn post_in_thread(&mut self, request: PostInThread_Data) -> Posting_Data {
        self.seen.push(Emission::PostInThread(request));
        self.posting.clone()
    }
    async fn deliver(&mut self, request: Deliver_Data) -> Delivery_Data {
        self.seen.push(Emission::Deliver(request));
        self.delivery.clone()
    }
    async fn post_unreadable(&mut self, request: PostUnreadable_Data) -> Announcing_Data {
        self.seen.push(Emission::PostUnreadable(request));
        self.announcing.clone()
    }
}

struct Fixture {
    messenger: Messenger<CellMemory, RecordingEmission>,
    opener: Address,
}
impl Default for Fixture {
    fn default() -> Self {
        let opener = Address {
            aspect: Aspect::Mind,
            topic: Topic("subjectOwner".into()),
            model: Model::Sol,
        };
        let communicator = Address {
            aspect: Aspect::Psyche,
            topic: Topic("core".into()),
            model: Model::Fable,
        };
        Self {
            opener,
            messenger: Messenger {
                memory: CellMemory {
                    state: State {
                        thread_vector: Vec::new(),
                        notice: Notice::Quiet,
                        hearing: memory::Hearing {
                            since_option: None,
                            admitted_vector: Vec::new(),
                            waiting_vector: Vec::new(),
                            undecrypted_vector: Vec::new(),
                            reached_option: None,
                        },
                        configuration: Configuration {
                            homeserver_option: Some(Homeserver("http://127.0.0.1".into())),
                            room_id_option: Some(RoomId("!isolated:fixture.invalid".into())),
                            living_user_id_option: Some(LivingUserId(
                                "@living:fixture.invalid".into(),
                            )),
                            commander_path_option: Some(CommanderPath(
                                "/fixture/matrix-commander".into(),
                            )),
                            address_option: Some(communicator),
                            flow_client_path_option: Some(FlowClientPath("/fixture/flow".into())),
                            credentials_path_option: Some(CredentialsPath(
                                "/fixture/sending/credentials.json".into(),
                            )),
                            store_path_option: Some(StorePath("/fixture/sending/store".into())),
                        },
                    },
                    recall_failure: None,
                    replacement_failure: None,
                },
                emission: RecordingEmission {
                    seen: Vec::new(),
                    rooting: Rooting_Data::Rooted(ThreadId("$root".into())),
                    posting: Posting_Data::Posted(EventId("$said".into())),
                    delivery: Delivery_Data::Delivered,
                    announcing: Announcing_Data::Posted(EventId("$notice".into())),
                },
            },
        }
    }
}

#[tokio::test]
async fn open_records_root_subject_and_explicit_owner() {
    let mut fixture = Fixture::default();
    let subject = Subject("One subject".into());
    let result = fixture
        .messenger
        .open(Operation_Opening_Data {
            address: fixture.opener.clone(),
            subject: subject.clone(),
            content: Content::Text(Text("opening".into())),
        })
        .await;
    assert_eq!(
        result,
        Outcome_Opening_Data::Opened(ThreadId("$root".into()))
    );
    let records = &fixture.messenger.memory.state.thread_vector;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].address, fixture.opener);
    assert_eq!(records[0].subject, subject);
    assert_eq!(
        fixture.messenger.emission.seen,
        vec![Emission::PostRoot(PostRoot_Data {
            channel: fixture_channel(),
            subject,
            content: Content::Text(Text("opening".into())),
        })]
    );
}

#[tokio::test]
async fn thread_heard_uses_owner_subject_and_verbatim_text() {
    let mut fixture = Fixture::default();
    fixture
        .messenger
        .open(Operation_Opening_Data {
            address: fixture.opener.clone(),
            subject: Subject("A subject".into()),
            content: Content::Text(Text("root".into())),
        })
        .await;
    fixture.messenger.emission.seen.clear();
    let text = Text("  Original words\n«untouched»  ".into());
    let result = fixture
        .messenger
        .hear(Operation_Hearing_Data {
            thread_id_option: Some(ThreadId("$root".into())),
            content: Content::Text(text.clone()),
        })
        .await;
    assert_eq!(result, Outcome_Hearing_Data::Delivered);
    assert_eq!(
        fixture.messenger.emission.seen,
        vec![Emission::Deliver(Deliver_Data {
            flow_client_path: fixture_flow_client_path(),
            address: fixture.opener,
            about: About::Subject(Subject("A subject".into())),
            text,
        })]
    );
}

#[tokio::test]
async fn room_level_heard_uses_configured_communicator() {
    let mut fixture = Fixture::default();
    let configuration = fixture.messenger.memory.state.configuration.clone();
    let result = fixture
        .messenger
        .hear(Operation_Hearing_Data {
            thread_id_option: None,
            content: Content::Text(Text("new subject".into())),
        })
        .await;
    assert_eq!(result, Outcome_Hearing_Data::Delivered);
    assert_eq!(
        fixture.messenger.emission.seen,
        vec![Emission::Deliver(Deliver_Data {
            flow_client_path: fixture_flow_client_path(),
            address: configuration.address_option.unwrap(),
            about: About::Outside,
            text: Text("new subject".into()),
        })]
    );
}

#[tokio::test]
async fn unknown_thread_is_refused_without_an_external_call() {
    let mut fixture = Fixture::default();
    let result = fixture
        .messenger
        .hear(Operation_Hearing_Data {
            thread_id_option: Some(ThreadId("$unknown".into())),
            content: Content::Text(Text("reply".into())),
        })
        .await;
    assert_eq!(
        result,
        Outcome_Hearing_Data::Refused(Refusal::UnknownThread(ThreadId("$unknown".into())))
    );
    assert!(fixture.messenger.emission.seen.is_empty());
}

#[tokio::test]
async fn failed_root_does_not_create_a_thread_record() {
    let mut fixture = Fixture::default();
    fixture.messenger.emission.rooting = Rooting_Data::Unrooted(MatrixFailure::Forbidden);
    let result = fixture
        .messenger
        .open(Operation_Opening_Data {
            address: fixture.opener,
            subject: Subject("subject".into()),
            content: Content::Text(Text("root".into())),
        })
        .await;
    assert_eq!(
        result,
        Outcome_Opening_Data::Refused(Refusal::MatrixFailure(MatrixFailure::Forbidden))
    );
    assert!(fixture.messenger.memory.state.thread_vector.is_empty());
}

#[tokio::test]
async fn failed_record_commit_is_not_answered_as_opened() {
    let mut fixture = Fixture::default();
    let refusal = Refusal::Memory(Reason("fixture write failure".into()));
    fixture.messenger.memory.replacement_failure = Some(refusal.clone());
    let result = fixture
        .messenger
        .open(Operation_Opening_Data {
            address: fixture.opener,
            subject: Subject("subject".into()),
            content: Content::Text(Text("root".into())),
        })
        .await;
    assert_eq!(result, Outcome_Opening_Data::Refused(refusal));
    assert!(fixture.messenger.memory.state.thread_vector.is_empty());
    assert_eq!(fixture.messenger.emission.seen.len(), 1);
}

#[tokio::test]
async fn an_image_opens_a_thread_as_text_does() {
    let mut fixture = Fixture::default();
    let subject = Subject("subject".into());
    let image = Content::Image(messenger_core::FilePath("/fixture/image.png".into()));
    let result = fixture
        .messenger
        .open(Operation_Opening_Data {
            address: fixture.opener.clone(),
            subject: subject.clone(),
            content: image.clone(),
        })
        .await;
    assert_eq!(
        result,
        Outcome_Opening_Data::Opened(ThreadId("$root".into()))
    );
    assert_eq!(fixture.messenger.memory.state.thread_vector.len(), 1);
    assert_eq!(
        fixture.messenger.emission.seen,
        vec![Emission::PostRoot(PostRoot_Data {
            channel: fixture_channel(),
            subject,
            content: image,
        })]
    );
}

#[test]
fn configuration_changes_only_the_selected_value() {
    let mut fixture = Fixture::default();
    let before = fixture.messenger.memory.state.configuration.clone();
    let result = fixture
        .messenger
        .configure(Setting::RoomId(RoomId("!new:fixture.invalid".into())));
    assert_eq!(result, Configuring_Data::Configured);
    let mut expected = before;
    expected.room_id_option = Some(RoomId("!new:fixture.invalid".into()));
    assert_eq!(fixture.messenger.memory.state.configuration, expected);
}

/// The sending device's credentials and store are configured like any other
/// value, and a channel is not made without them: the translator keeps none.
#[tokio::test]
async fn the_credentials_and_store_are_configured_and_carried_in_the_channel() {
    let mut fixture = Fixture::default();
    let credentials = CredentialsPath("/place/state/sending/credentials.json".into());
    let store = StorePath("/place/state/sending/store".into());
    assert_eq!(
        fixture.messenger.configure(Setting::CredentialsPath(credentials.clone())),
        Configuring_Data::Configured
    );
    assert_eq!(
        fixture.messenger.configure(Setting::StorePath(store.clone())),
        Configuring_Data::Configured
    );
    let channel = fixture.messenger.memory.state.configuration.channel().unwrap();
    assert_eq!((channel.credentials_path, channel.store_path), (credentials, store));

    fixture.messenger.memory.state.configuration.store_path_option = None;
    let result = fixture
        .messenger
        .open(Operation_Opening_Data {
            address: fixture.opener.clone(),
            subject: Subject("No store".into()),
            content: Content::Text(Text("x".into())),
        })
        .await;
    assert_eq!(result, Outcome_Opening_Data::Refused(Refusal::Unconfigured));
    assert!(fixture.messenger.emission.seen.is_empty());
}

#[tokio::test]
async fn observation_failure_keeps_its_own_attempt_kind() {
    let mut fixture = Fixture::default();
    let refusal = Refusal::Memory(Reason("fixture read failure".into()));
    fixture.messenger.memory.recall_failure = Some(refusal.clone());
    let outcome = fixture.messenger.attempt(Operation::Observing).await;
    assert_eq!(
        outcome,
        Outcome::Observing(Observing_Data::Refused(refusal))
    );
}

#[tokio::test]
async fn saying_answers_the_event_id_of_its_post_in_the_thread() {
    let mut fixture = Fixture::default();
    fixture
        .messenger
        .open(Operation_Opening_Data {
            address: fixture.opener.clone(),
            subject: Subject("Subject".into()),
            content: Content::Text(Text("root".into())),
        })
        .await;
    let said = fixture
        .messenger
        .say(Operation_Saying_Data {
            thread_id: ThreadId("$root".into()),
            content: Content::Text(Text("reply".into())),
        })
        .await;
    assert_eq!(said, Outcome_Saying_Data::Said(EventId("$said".into())));
    assert_eq!(
        Output::try_from(Outcome::Saying(said)),
        Ok(Output::Said(EventId("$said".into())))
    );
}

#[tokio::test]
async fn an_unobserved_post_in_the_thread_is_refused_typed() {
    let mut fixture = Fixture::default();
    fixture
        .messenger
        .open(Operation_Opening_Data {
            address: fixture.opener.clone(),
            subject: Subject("Subject".into()),
            content: Content::Text(Text("root".into())),
        })
        .await;
    fixture.messenger.emission.posting = Posting_Data::Unposted(MatrixFailure::Unobserved);
    assert_eq!(
        fixture
            .messenger
            .say(Operation_Saying_Data {
                thread_id: ThreadId("$root".into()),
                content: Content::Text(Text("reply".into())),
            })
            .await,
        Outcome_Saying_Data::Refused(Refusal::MatrixFailure(MatrixFailure::Unobserved))
    );
}

#[tokio::test]
async fn saying_to_unknown_root_does_not_post() {
    let mut fixture = Fixture::default();
    let result = fixture
        .messenger
        .say(Operation_Saying_Data {
            thread_id: ThreadId("$unknown".into()),
            content: Content::Text(Text("reply".into())),
        })
        .await;
    assert_eq!(
        result,
        Outcome_Saying_Data::Refused(Refusal::UnknownThread(ThreadId("$unknown".into())))
    );
    assert!(fixture.messenger.emission.seen.is_empty());
}

#[tokio::test]
async fn changing_communicator_changes_room_destination_but_keeps_thread_owner() {
    let mut fixture = Fixture::default();
    fixture
        .messenger
        .open(Operation_Opening_Data {
            address: fixture.opener.clone(),
            subject: Subject("Existing subject".into()),
            content: Content::Text(Text("root".into())),
        })
        .await;
    let communicator = Address {
        aspect: Aspect::Psyche,
        topic: Topic("core".into()),
        model: Model::Opus,
    };
    assert_eq!(
        fixture
            .messenger
            .configure(Setting::Communicator(communicator.clone())),
        Configuring_Data::Configured
    );
    fixture.messenger.emission.seen.clear();
    for thread_id_option in [None, Some(ThreadId("$root".into()))] {
        assert_eq!(
            fixture
                .messenger
                .hear(Operation_Hearing_Data {
                    thread_id_option,
                    content: Content::Text(Text("words".into())),
                })
                .await,
            Outcome_Hearing_Data::Delivered
        );
    }
    assert_eq!(
        fixture.messenger.emission.seen,
        vec![
            Emission::Deliver(Deliver_Data {
                flow_client_path: fixture_flow_client_path(),
                address: communicator,
                about: About::Outside,
                text: Text("words".into()),
            }),
            Emission::Deliver(Deliver_Data {
                flow_client_path: fixture_flow_client_path(),
                address: fixture.opener,
                about: About::Subject(Subject("Existing subject".into())),
                text: Text("words".into()),
            }),
        ]
    );
}

#[tokio::test]
async fn room_message_requires_a_configured_communicator() {
    let mut fixture = Fixture::default();
    fixture.messenger.memory.state.configuration.address_option = None;
    assert_eq!(
        fixture
            .messenger
            .hear(Operation_Hearing_Data {
                thread_id_option: None,
                content: Content::Text(Text("words".into())),
            })
            .await,
        Outcome_Hearing_Data::Refused(Refusal::Unconfigured)
    );
    assert!(fixture.messenger.emission.seen.is_empty());
}

#[tokio::test]
async fn first_unread_announces_once_and_emits_one_post() {
    let mut fixture = Fixture::default();
    assert_eq!(
        fixture.messenger.unread(EventId("$utd".into())).await,
        Unreadable_Data::Announced(EventId("$notice".into()))
    );
    assert_eq!(
        fixture.messenger.emission.seen,
        vec![Emission::PostUnreadable(PostUnreadable_Data { channel: fixture_channel() })]
    );
    assert_eq!(fixture.messenger.memory.state.notice, Notice::Announced);
}

#[tokio::test]
async fn second_unread_is_withheld_without_an_emission() {
    let mut fixture = Fixture::default();
    fixture.messenger.unread(EventId("$utd".into())).await;
    fixture.messenger.emission.seen.clear();
    assert_eq!(
        fixture.messenger.unread(EventId("$utd".into())).await,
        Unreadable_Data::Withheld
    );
    assert!(fixture.messenger.emission.seen.is_empty());
}

#[tokio::test]
async fn an_admitted_heard_lifts_the_rule_so_the_next_unread_announces_again() {
    let mut fixture = Fixture::default();
    fixture.messenger.unread(EventId("$utd".into())).await;
    assert_eq!(
        fixture
            .messenger
            .hear(Operation_Hearing_Data {
                thread_id_option: None,
                content: Content::Text(Text("said again".into())),
            })
            .await,
        Outcome_Hearing_Data::Delivered
    );
    assert_eq!(fixture.messenger.memory.state.notice, Notice::Quiet);
    fixture.messenger.emission.seen.clear();
    assert_eq!(
        fixture.messenger.attempt(Operation::Unread(EventId("$utd".into()))).await,
        Outcome::Unreadable(Unreadable_Data::Announced(EventId("$notice".into())))
    );
    assert_eq!(
        fixture.messenger.emission.seen,
        vec![Emission::PostUnreadable(PostUnreadable_Data { channel: fixture_channel() })]
    );
}

#[tokio::test]
async fn a_heard_that_is_refused_still_lifts_the_rule() {
    let mut fixture = Fixture::default();
    fixture.messenger.unread(EventId("$utd".into())).await;
    assert_eq!(
        fixture
            .messenger
            .hear(Operation_Hearing_Data {
                thread_id_option: Some(ThreadId("$unknown".into())),
                content: Content::Text(Text("reply".into())),
            })
            .await,
        Outcome_Hearing_Data::Refused(Refusal::UnknownThread(ThreadId("$unknown".into())))
    );
    assert_eq!(fixture.messenger.memory.state.notice, Notice::Quiet);
}

#[tokio::test]
async fn an_unposted_notice_is_not_recorded_so_the_next_unread_tries_again() {
    let mut fixture = Fixture::default();
    fixture.messenger.emission.announcing = Announcing_Data::Unposted(MatrixFailure::Forbidden);
    assert_eq!(
        fixture.messenger.unread(EventId("$utd".into())).await,
        Unreadable_Data::Refused(Refusal::MatrixFailure(MatrixFailure::Forbidden))
    );
    assert_eq!(fixture.messenger.memory.state.notice, Notice::Quiet);
    fixture.messenger.emission.announcing = Announcing_Data::Posted(EventId("$notice".into()));
    assert_eq!(
        fixture.messenger.unread(EventId("$utd".into())).await,
        Unreadable_Data::Announced(EventId("$notice".into()))
    );
    assert_eq!(fixture.messenger.emission.seen.len(), 2);
}

#[tokio::test]
async fn unread_without_configuration_is_refused_without_an_external_call() {
    let mut fixture = Fixture::default();
    fixture.messenger.memory.state.configuration.room_id_option = None;
    assert_eq!(
        fixture.messenger.unread(EventId("$utd".into())).await,
        Unreadable_Data::Refused(Refusal::Unconfigured)
    );
    assert!(fixture.messenger.emission.seen.is_empty());
    assert_eq!(fixture.messenger.memory.state.notice, Notice::Quiet);
}
