{
  description = "The Messenger Nexus research prototype's separate acceptance tests.";
  inputs.base.url = "github:LiGoldragon/build-base";
  # checks.messenger-nexus-tests runs the core's operations under its default
  # features; checks.commander runs every test, the communication
  # translator's with it.
  outputs = { self, base }:
    base.lib.workspaceOutputs {
      cargoNix = ./Cargo.nix;
      extraChecks = { check, ... }: {
        commander = check "messenger-nexus-tests" [ "commander" ];
      };
    };
}
