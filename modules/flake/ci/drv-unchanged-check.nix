{ lib, config, ... }:

let
  inherit (config.helpers) scriptCheck;
in
{
  perSystem =
    { pkgs, self', ... }:
    let
      fakeNix = pkgs.writeShellApplication {
        name = "nix";
        runtimeInputs = [ pkgs.coreutils ];
        text = ''
          [ "$1" = eval ] || exit 1
          ref=''${3%%#*}
          base=false
          [ "''${ref#git+file://}" = "$ref" ] || base=true

          if [ "$base" = true ] && [ -n "$NIX_FAIL_BASE" ]; then
            echo "error: the base does not evaluate" >&2
            exit 1
          fi

          case "$2 $3" in
            "--impure --raw") echo -n x86_64-linux ;;
            "--raw .#ci.hosts.x86_64-linux") echo -n "example example-server" ;;
            "--json "*)
              if [ "$base" = true ] && [ "$5" = "hosts: hosts ? \"$NIX_NO_HOST\"" ]; then
                echo false
              else
                echo true
              fi
              ;;
            "--raw "*"#nixosConfigurations."*)
              case "$5" in
                *'system.configurationRevision = lib.mkForce "pinned"'*) ;;
                *) exit 1 ;;
              esac
              side="head"
              [ "$base" = false ] || side="base"
              echo -n "/nix/store/aaaa-''${3##*.}-$(cat "$FAKE/$side").drv"
              ;;
            *) exit 1 ;;
          esac
        '';
      };

      test = pkgs.writeShellApplication {
        name = "drv-unchanged-test";
        runtimeInputs = [
          fakeNix
          pkgs.git
          pkgs.coreutils
          pkgs.gnugrep
        ];
        runtimeEnv.DRV_UNCHANGED = lib.getExe self'.packages.drv-unchanged;
        text = builtins.readFile ./drv-unchanged-test.sh;
      };
    in
    {
      checks = scriptCheck pkgs "drv-unchanged" test;
    };
}
