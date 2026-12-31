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
  perSystem = profileCheck "desktop" {
    machine.environment.persistence."/persist".enable = true;
    testScripts = [
      ./test.py
      ./persistence-test.py
    ];
  };
}
