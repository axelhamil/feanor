{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../lib { inherit lib; }) mkHost;
  inherit (import ../../lib/testing { inherit lib; }) testStateVersion;

  refusalsOf =
    host:
    lib.filter (lib.hasInfix "system.stateVersion") (
      map (failed: failed.message) (
        lib.filter (entry: !entry.assertion)
          (mkHost inputs feanor "state-version" {
            imports = [ host ];
            nixpkgs.hostPlatform = "x86_64-linux";
          }).config.assertions
      )
    );
in
{
  evalChecks.state-version = {
    text = "a host without system.stateVersion does not build";
    expect = {
      "a host without `system.stateVersion` builds, on the release of the day" = refusalsOf { } != [ ];
      "a host with `system.stateVersion` is refused" =
        refusalsOf { system.stateVersion = testStateVersion; } == [ ];
    };
  };
}
