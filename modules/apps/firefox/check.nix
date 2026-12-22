{ lib, config, ... }:

let
  inherit (import ../../../lib/testing { inherit lib config; }) appCheck;
in
{
  perSystem = appCheck "firefox" { testScripts = [ ./test.py ]; };
}
