{ lib, config, ... }:

let
  inherit (import ../../../../lib/testing { inherit lib config; }) profileCheck;
in
{
  perSystem = profileCheck "laptop" {
    testScripts = [
      ../desktop/test.py
      ./test.py
    ];
  };
}
