{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs feanor; }) profileCheck;
in
{
  perSystem = profileCheck "laptop" {
    testScripts = [
      ../desktop/test.py
      ./test.py
    ];
  };
}
