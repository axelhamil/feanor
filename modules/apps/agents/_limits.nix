{ lib }:

let
  programs = names: map (name: [ name ]) names;
in
rec {
  commands =
    programs [
      "sudo"
      "doas"
      "pkexec"
      "run0"
      "su"
      "nixos-rebuild"
      "nixos-install"
    ]
    ++ [
      [
        "nh"
        "os"
      ]
      [
        "feanor"
        "update"
      ]
      [
        "feanor"
        "auto-upgrade"
      ]
      [
        "feanor"
        "enroll"
      ]
      [
        "feanor"
        "install"
      ]
    ]
    ++ programs [
      "disko"
      "mkfs"
      "mkfs.btrfs"
      "mkfs.ext4"
      "mkfs.fat"
      "wipefs"
      "fdisk"
      "sfdisk"
      "sgdisk"
      "parted"
      "dd"
      "cryptsetup"
      "systemd-cryptenroll"
      "bootctl"
      "efibootmgr"
      "sbctl"
      "fwupdmgr"
    ]
    ++ programs [
      "rm"
      "shred"
      "truncate"
    ]
    ++ [
      [
        "git"
        "clean"
      ]
      [
        "git"
        "reset"
      ]
      [
        "git"
        "restore"
      ]
      [
        "git"
        "checkout"
      ]
      [
        "git"
        "stash"
        "drop"
      ]
      [
        "git"
        "stash"
        "clear"
      ]
    ]
    ++ programs [
      "sops"
      "age"
      "gpg"
      "secret-tool"
      "ssh-keygen"
    ]
    ++ [
      [
        "git"
        "push"
      ]
    ]
    ++ programs [
      "gh"
      "glab"
      "ssh"
      "scp"
      "rsync"
      "mail"
      "sendmail"
    ];

  secretDirectories = [
    "/run/secrets"
    "/run/secrets.d"
    "~/.ssh"
    "~/.gnupg"
    "~/.config/sops"
    "~/.config/gh"
  ];

  phrases = map (lib.concatStringsSep " ") commands;

  secretFragments = map (lib.removePrefix "~") secretDirectories;
}
