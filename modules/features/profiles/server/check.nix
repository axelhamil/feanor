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
  perSystem = profileCheck "server" { testScripts = [ ./test.py ]; };
}
