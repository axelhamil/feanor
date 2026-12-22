{
  lib,
  inputs,
  config,
  ...
}:

let
  inherit (import ../../../../lib/testing { inherit lib inputs config; }) baseCheck;
in
{
  perSystem = baseCheck "journald" { testScripts = [ ./test.py ]; };
}
