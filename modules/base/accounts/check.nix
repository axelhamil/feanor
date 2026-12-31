{
  lib,
  inputs,
  feanor,
  ...
}:

let
  inherit (import ../../../lib/testing { inherit lib inputs feanor; }) hostMachine;

  passwords = {
    password = "changeme";
    hashedPassword = "!";
    hashedPasswordFile = "/run/secrets-for-users/password";
    initialPassword = "changeme";
    initialHashedPassword = "!";
  };

  vmOf =
    mutableUsers:
    (hostMachine "base-accounts" {
      users = {
        inherit mutableUsers;
        users = lib.mapAttrs (field: value: {
          isNormalUser = true;
          ${field} = value;
        }) passwords;
      };
    }).virtualisation.vmVariant;

  passwordsOf =
    user: lib.filterAttrs (_: value: value != null) (lib.getAttrs (lib.attrNames passwords) user);

  others =
    vm:
    lib.filter (name: passwordsOf vm.users.users.${name} != { password = "test"; }) (
      [ "tester" ] ++ lib.attrNames passwords
    );

  onMutable = others (vmOf true);
  onImmutable = others (vmOf false);
in
{
  evalChecks.base-accounts = {
    text = "in the VM of a host, every normal user logs in with the password test alone";
    expect = {
      "in the VM, `test` is not the only password of ${lib.concatStringsSep ", " onMutable}" =
        onMutable == [ ];
      "in the VM of a host with `users.mutableUsers = false`, `test` is not the only password of ${lib.concatStringsSep ", " onImmutable}" =
        onImmutable == [ ];
    };
  };
}
