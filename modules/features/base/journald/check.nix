{ lib, config, ... }:

let
  inherit (import ../../../../lib/testing { inherit lib config; }) baseCheck;
in
{
  perSystem = baseCheck "journald" { testScripts = [ ./test.py ]; };
}
