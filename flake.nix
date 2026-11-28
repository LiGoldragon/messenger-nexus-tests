{
  description = "The Messenger Nexus research prototype's separate acceptance tests.";
  inputs.base.url = "github:LiGoldragon/build-base";
  # checks.messenger-nexus-tests runs the core's operations under its default
  # features; checks.datom runs them with the core's datom feature on; and
  # checks.commander runs every test, the communication translator's with it.
  outputs = { self, base }:
    base.lib.workspaceOutputs {
      cargoNix = ./Cargo.nix;
      extraChecks = { check, ... }: {
        datom = check "messenger-nexus-tests" [ "datom" ];
        commander = check "messenger-nexus-tests" [ "commander" ];
      };
    };
}
