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
  perSystem = profileCheck "server" { testScripts = [ ./test.py ]; };
}
