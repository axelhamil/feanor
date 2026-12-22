{
  lib,
  inputs,
  forge,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs forge; }) appCheck;
in
{
  perSystem = appCheck "firefox" { testScripts = [ ./test.py ]; };
}
