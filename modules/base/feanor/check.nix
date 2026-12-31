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
  perSystem = baseCheck "feanor" {
    machine =
      { pkgs, ... }:
      let
        command =
          name: contract:
          pkgs.writeShellApplication {
            name = "feanor-${name}";
            text = ''
              if [ "''${1:-}" = --feanor-describe ]; then
                echo '{"contract":${toString contract},"name":"${name}","summary":"Prints its arguments"}'
                exit 0
              fi
              echo "${name} $* contract=$FEANOR_CONTRACT"
              exit 3
            '';
          };
      in
      {
        feanor.commands = [
          (command "hello" 1)
          (command "future" 2)
        ];
      };
    testScripts = [ ./test.py ];
  };
}
