{
  lib,
  inputs,
  forge,
  ...
}:

let
  inherit (import ../../../../lib/testing { inherit lib inputs forge; }) profileCheck;
in
{
  perSystem = profileCheck "laptop" {
    testScripts = [
      ../desktop/test.py
      ./test.py
    ];
  };
}
