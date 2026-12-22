{ lib, config, ... }:

let
  inherit (import ../../../../lib/testing { inherit lib config; }) profileCheck;
in
{
  perSystem = profileCheck "server" { testScripts = [ ./test.py ]; };
}
