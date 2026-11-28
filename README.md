# Messenger Nexus tests

This repository holds the Messenger research prototype's tests, apart from
its implementation in
[messenger-nexus](https://github.com/LiGoldragon/messenger-nexus). The
manifest pins `messenger-core` and `communication-commander` to one commit
of that repository.

`tests/operations.rs` specifies the pure operation behavior through
recording Emission and Memory implementations, the one-notice rule among
it: an `Unread` posts one room-level notice, a second is `Withheld` until a
message has next been Heard, and an `Unread` after that posts again.

Under the `commander` feature, which turns the core's `datom` feature on,
the communication translator is tested as well. `src/bin/` builds the two
one-shot commands from the translator's library, the same `Command` its own
binaries run:

```sh
communication '{ <Place> <Signal input> }'
communication-meta '{ <Place> <meta Signal input> }'
```

one datom each, a `OneShotInput` pairing the Place with the input, and the
tests run them against stub executables written by the test, in a
State of their own (`<state>/lock`, `<state>/memory`), the sending device's
credentials and store configured as `CredentialsPath` and `StorePath`:

- `tests/commander.rs`: each Matrix Commander call's exact arguments and
  standard input, an image's encrypted upload and its `m.image` event among
  them, every value joined to its option so a leading `-` is never an
  option, the locked file as its standard input, and how its end is mapped
  to a typed failure, an event id printed before a failing end among them;
  the time limit: a commander or a Flow client that outlives it is killed
  and reaped before the call returns, reported `MatrixFailure.Unobserved`
  or `FlowFailure.Signalled`, and leaves the lock free; and the Flow
  edge typed both ways by signal-flow: the argument a `Send` of
  `MiddleAbrupt.Living.{ Context Verbatim }`, the reply decoded as its
  `Output`, a reply that does not decode or is no Send reply
  `FlowFailure.Unrecognised`, never delivered;
- `tests/datom.rs`: the datoms the commands read, the one-shot's
  `OneShotInput`, an Open and every Configure Setting;
- `tests/lock.rs`: the one lock over the state, a second holder waiting,
  the file given to a commander holding the lock after its holder is
  dropped, and the state directory made 700 and the lock 600;
- `tests/memory.rs`: the file Memory's round trip and refusals, its
  `Hearing` (login time, events admitted, waiting and undecrypted, the time
  reached) among it, and the memory file made 600;
- `tests/one_shot.rs`: the commands end to end, two calls at once, a
  commander whose caller is killed keeping the state locked until it ends,
  `OneShot::admit` running an event once and remembering it only once
  accepted, `remember_hearing` changing one part of the `Hearing`, and the
  one-notice rule as a person meets it through `communication`.

No test reaches a homeserver or the network.

## Checks

`nix-fast-build` over `.#checks` (or `nix flake check`) runs:

- `messenger-nexus-tests`: the operations tests, the core's default
  features;
- `datom`: the operations tests with the core's `datom` feature on;
- `commander`: every test, the translator's with them;
- `cargo-nix`, `crate-versions`, `crate-features` from the build base, and
  `default` over all.

`crate-versions` and `crate-features`, and so `default`, fail while
`messenger-core` and `communication-commander` are not in the build base's
version and feature sets.

## Live acceptance, still to be built

Hearing, the matrix-sdk listener, is merged on research/d69736 of
messenger-nexus, in `crates/hearing`; its tests are still in that crate's
`tests/` directory, and no scenario here yet joins hearing, the one-shot
and the flow client. It hears only the configured `LivingUserId`, and
refuses to start without one. The live integration acceptance contract it is
to meet:

1. An isolated homeserver, two throwaway users and a private encrypted room.
2. Open posts a root and remembers its explicit prototype opener and subject.
3. Say posts an encrypted reply with an `m.thread` relation to that root.
4. A decrypted reply from the configured living-fixture user reaches the
   owner as Living, preserving the subject and the complete text.
5. A decrypted room-level message reaches the configured Communicator.
6. Other-room, other-sender, echo and duplicate event identities are ignored
   by the translator before Heard is formed.
7. After restart, the same device/SQLite crypto store can decrypt and reply;
   persisted thread records continue to select the same owner.
8. Transport loss, unknown roots, store failure and unsuccessful Flow CLI
   outcomes remain distinct typed failures.
9. Account credentials and crypto material remain in private scratch files.
10. All owned processes exit at fixture cleanup; no living account or room
    receives any message.
