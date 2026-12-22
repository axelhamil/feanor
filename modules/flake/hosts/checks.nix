{
  lib,
  inputs,
  config,
  hosts,
  forge,
  ...
}:

let
  inherit (import ../../../lib { inherit lib; }) hostArgs hostModule;
  inherit (import ../../../lib/testing { inherit lib; }) testRevision diskTest;
  inherit (import ./_queries.nix { inherit lib config; }) hostsOn hasDisk;
in
{
  perSystem =
    { pkgs, system, ... }:
    {
      checks = lib.concatMapAttrs (
        name: _:
        let
          nixos = config.flake.nixosConfigurations.${name}.config;
          tested =
            (config.flake.nixosConfigurations.${name}.extendModules { modules = [ testRevision ]; }).config;
          homeManagerUnits = lib.filter (lib.hasPrefix "home-manager-") (
            lib.attrNames nixos.systemd.services
          );
          ownTest = hosts.${name} + "/test.py";
          hasSdImage = nixos.system.build ? sdImage;
          waitForUnit = unit: "machine.wait_for_unit(${builtins.toJSON unit})";

          withoutDisko =
            { options, ... }:
            {
              imports = [
                (hostModule forge name hosts.${name})
                testRevision
              ];
              config = lib.optionalAttrs (options ? disko) { disko.enableConfig = false; };
            };
        in
        {
          "${name}-toplevel" = nixos.system.build.toplevel;
        }
        // (
          if hasSdImage then
            {
              "${name}-sd-image" = pkgs.runCommand "${name}-sd-image" { } ''
                for image in ${tested.system.build.sdImage}/sd-image/*.img*; do
                  test -s "$image"
                  echo "$(basename "$image") $(stat -c %s "$image")" >> $out
                done
              '';
            }
          else
            {
              "${name}-boots" = pkgs.testers.runNixOSTest {
                name = "${name}-boots";
                globalTimeout = 800;
                node.pkgsReadOnly = false;
                node.specialArgs = hostArgs inputs forge;
                nodes.machine = withoutDisko;
                testScript = lib.concatLines (
                  [ (waitForUnit "multi-user.target") ]
                  ++ map waitForUnit homeManagerUnits
                  ++ [
                    (builtins.readFile ./measure-boot.py)
                    (builtins.readFile ./boot-time.py)
                  ]
                  ++ lib.optional (lib.pathExists ownTest) (builtins.readFile ownTest)
                );
              };
            }
        )
        // lib.optionalAttrs (hasDisk name) {
          "${name}-disk" = diskTest 1500 tested.system.build.installTest;
        }
      ) (hostsOn system);
    };
}
