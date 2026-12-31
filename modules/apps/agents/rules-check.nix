{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs feanor; }) hostMachine;

  machineOf =
    agents:
    hostMachine "agents" {
      imports = [ feanor.apps.agents ];
      inherit agents;
    };

  refused = agents: !(builtins.tryEval (builtins.toJSON (machineOf agents).agents.installed)).success;

  failedAssertions =
    machine: map (failed: failed.message) (lib.filter (rule: !rule.assertion) machine.assertions);

  trustsNumtide =
    machine: lib.any (lib.hasInfix "numtide") machine.nix.settings.extra-substituters or [ ];

  allowsUnfree = machine: lib.elem "cursor-cli" (machine.nixpkgs.config.allowUnfreePackages or [ ]);

  persisted =
    machine:
    map (
      entry: entry.directory or entry
    ) machine.home-manager.users.tester.home.persistence."/persist".directories;

  none = machineOf { };
  cursor = machineOf { installed = [ "cursor-cli" ]; };
  two = machineOf {
    installed = [
      "opencode"
      "claude-code"
    ];
  };
  strayDefault = machineOf {
    installed = [ "opencode" ];
    default = "amp";
  };
in
{
  evalChecks.agents-rules = {
    text = "agents are installed by name, and their cache and unfree licence are accepted only for them";
    expect = {
      "a machine without an agent trusts the cache of Numtide" = !trustsNumtide none;
      "a machine with only Cursor, from nixpkgs, trusts the cache of Numtide" = !trustsNumtide cursor;
      "a machine with an agent of Numtide does not trust its cache" = trustsNumtide two;
      "Cursor is not allowed as an unfree package once chosen" = allowsUnfree cursor;
      "Cursor is allowed as an unfree package without being chosen" = !allowsUnfree two;
      "the first agent is not the default one" = two.agents.default == "opencode";
      "an unknown agent is accepted" = refused { installed = [ "clippy" ]; };
      "a default that is not installed is accepted" = lib.any (lib.hasInfix "agents.default") (
        failedAssertions strayDefault
      );
      "the login of an agent is lost with wipe-home, or that of an agent left out is kept" =
        lib.elem ".claude" (persisted two) && !lib.elem ".factory" (persisted two);
    };
  };
}
