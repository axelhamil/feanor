{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs feanor; }) baseCheck;
in
{
  perSystem = baseCheck "journald" { testScripts = [ ./test.py ]; };
}
