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
  perSystem = profileCheck "server" { testScripts = [ ./test.py ]; };
}
