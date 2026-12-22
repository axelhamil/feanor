{ lib, config, ... }:

let
  inherit (import ../../../../lib/testing { inherit lib config; }) profileCheck;
in
{
  perSystem = profileCheck "desktop" {
    machine.environment.persistence."/persist".enable = true;
    testScripts = [
      ./test.py
      ./persistence-test.py
    ];
  };
}
