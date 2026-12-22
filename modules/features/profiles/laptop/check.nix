{
  lib,
  inputs,
  config,
  ...
}:

let
  inherit (import ../../../../lib/testing { inherit lib inputs config; }) profileCheck;
in
{
  perSystem = profileCheck "laptop" {
    testScripts = [
      ../desktop/test.py
      ./test.py
    ];
  };
}
