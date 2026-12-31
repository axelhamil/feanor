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
  perSystem = baseCheck "resolved" {
    machine.specialisation.forked.configuration.services.resolved.settings.Resolve.FallbackDNS =
      "192.0.2.1";
    testScripts = [ ./test.py ];
  };
}
