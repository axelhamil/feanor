{
  lib,
  pkgs,
  options,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib; }) secureMachineScript;
in
{
  config = lib.optionalAttrs (options ? disko) {
    disko.tests.extraChecks = lib.mkIf pkgs.stdenv.hostPlatform.isx86_64 (
      lib.mkAfter ''
        ${secureMachineScript pkgs}
        ${builtins.readFile ./secure-boot-test.py}
      ''
    );
  };
}
