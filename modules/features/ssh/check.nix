{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs; }) vmCheck;

  inherit (feanor) base features;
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
