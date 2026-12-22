{
  lib,
  inputs,
  forge,
  ...
}:

let
  inherit (import ../../../../lib/testing { inherit lib inputs forge; }) baseCheck;
in
{
  perSystem = baseCheck "journald" { testScripts = [ ./test.py ]; };
}
