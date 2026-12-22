{
  lib,
  inputs,
  config,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs; }) vmCheck;

  inherit (config) base features;
in
{
  perSystem = vmCheck "feature-ssh" {
    nodes = {
      server = {
        imports = [
          base
          features.ssh
        ];
        environment.persistence."/persist".enable = true;
        users.users.tester = {
          isNormalUser = true;
          password = "test";
        };
      };

      client = { };
    };
    testScripts = [ ./test.py ];
  };
}
