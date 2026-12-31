{ lib, self }:

let
  inherit (import ../../lib { inherit lib; }) wrapFeanor;
in
{
  command,
  environment,
  runtimeInputs ? _: [ ],
}:
{ pkgs, config, ... }:
{
  environment.systemPackages = [
    (wrapFeanor pkgs self.packages.${pkgs.stdenv.hostPlatform.system}.feanor {
      inherit environment;
      runtimeInputs = [
        pkgs.coreutils
        pkgs.util-linux
        pkgs.cryptsetup
        pkgs.mkpasswd
        pkgs.nixos-facter
        config.system.build.nixos-install
      ]
      ++ runtimeInputs pkgs;
    })
  ];

  programs.bash.loginShellInit = ''
    if [ "$(tty)" = /dev/tty1 ] && [ "$(id -u)" -ne 0 ]; then
      feanor ${command} || echo "Run feanor ${command} to start again."
    fi
  '';
}
