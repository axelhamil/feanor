{ lib }:

let
  hostTests = [
    {
      suffix = "toplevel";
      proves = "the system builds";
    }
    {
      suffix = "boots";
      proves = "it starts and every user can log in";
    }
    {
      suffix = "disk";
      proves = "it installs on an encrypted disk, wipes / at boot and takes a snapshot";
    }
    {
      suffix = "wipe-home";
      proves = "with wipe-home added, it installs and starts each boot with an empty /home";
    }
    {
      suffix = "installer";
      proves = "the USB installer installs it";
    }
    {
      suffix = "sd-image";
      proves = "the SD card image builds";
    }
  ];

  moduleLayers = [
    "base"
    "feature"
    "profile"
    "hardware"
    "app"
  ];

  otherChecks = {
    treefmt = "the code is formatted";
    facter = "a hardware report from the installer configures the machine";
    options-doc = "docs/reference/options.md matches the options the modules declare, and each has a description";
    docs = "every link and anchor of the docs resolves, every page is in the docs index, and no new page names an example of the starter or leaves a module without a section";
    sync-develop = "merging main back into develop hides no pending commit from the next release, and main still fast-forwards to develop";
    imports = "every file is imported by hand: a module is named by modules/default.nix, its check by modules/checks.nix, any other file by the default.nix of its folder";
    boundaries = "imports go one way: modules/ takes only lib/ and its own folder, lib/ only itself, and hosts/ and users/ nothing of tooling/";
    init = "`nix run .#init` writes a first host and person whose system evaluates";
    feature-auto-upgrade-signed = "a machine with signers applies only a deploy commit they signed for it, never an older one";
    feature-auto-upgrade-sources = "a mirror that is not https, ssh or a local path stops the build, and one over ssh warns that it needs a root key and known host";
    example-hosts = "every example host has a line for every profile, feature, hardware module and app the starter ships";
    apps-once = "an app imported by the host, a profile and a person counts once";
    base-accounts = "in the VM of a host, every normal user logs in with the password `test` alone, however the host sets theirs";
    installer-accounts = "the installer asks the password of the users who log in with /persist/passwords/<user>, and of no other";
    guided-installer = "a VM answers the guided ISO in English up to the summary and its disk stays blank, then in French on an AZERTY keyboard: the machine installs from a local binary cache, boots and holds its repository";
    guided-installer-size = "the guided ISO stays under its size budget";
    other-flake = "another flake imports the modules of this one with the arguments the docs give";
    state-version = "a host without `system.stateVersion` does not build";
    fork-overrides = "a fork overrides the shipped policy values with plain definitions, a nixos-hardware profile keeps its NVIDIA choice, and firmware and plymouth evaluate on a Raspberry Pi";
    agents-rules = "a machine installs only the agents it names, trusts their cache and allows an unfree one only then, and refuses an unknown agent or a default it does not install";
    agents-catalogue = "every agent of the catalogue builds, starts offline with the arguments `feanor agent` gives it, and reads its limits";
    hyprland-alone = "hyprland alone evaluates, warns that no terminal is registered, and binds no key to an app or to audio the host lacks";
    feature-dual-boot = "Windows on its own disk starts from the systemd-boot menu under Secure Boot, with or without BitLocker or its firmware entry, its disk unchanged and readable from NixOS read-only";
    feature-dual-boot-same-disk = "NixOS installs beside Windows on one disk over an old LUKS header, refuses an ESP too small, keeps the Windows boot manager when another Windows disk comes and goes, and starts Windows from its menu under Secure Boot with the Windows partitions unchanged";
    feature-dual-boot-systemd-boot = "without secure-boot, Windows on its own disk starts from the plain systemd-boot menu, with or without BitLocker or its firmware entry";
    feature-dual-boot-hook-failure = "with lanzaboote, a boot loader install that fails makes the switch fail instead of passing";
    feature-migration = "a machine running `example` from the base revision keeps its state after switching to this version";
    perf-regression = "the base revision and this one boot in turn in one VM, measured for boot time, idle RAM, closure size, running services and CPU, memory and disk benchmarks";
    feature-migration-without-disk = "an `example` host without `disk`, here or on the base, gets no migration check and still evaluates";
    feature-rollback-failed-unit = "a generation whose service fails after boot is not blessed and is rolled back";
    rust-clippy = "clippy, pedantic lints included, finds nothing in the Rust code";
    rust-fmt = "the Rust code is formatted";
    rust-deny = "every Rust dependency has an allowed license and comes from crates.io";
    rust-audit = "no Rust dependency has a RustSec advisory";
    rust-machete = "no Rust crate declares a dependency it does not use";
    feanor-reference = "docs/reference/feanor.md documents every built-in command of feanor, and no other";
    rust-tests = "every Rust test and snapshot passes";
    base-feanor = "feanor runs a command a host lists with its arguments and exit code, lists it in its help, refuses one of another contract and names an unknown one";
  };

  provesOnHost =
    hostChecks: check:
    let
      host = lib.findFirst (name: lib.elem check hostChecks.${name}) null (lib.attrNames hostChecks);
      test = lib.findFirst (test: "${host}-${test.suffix}" == check) null hostTests;
    in
    if host == null then null else test.proves;

  provesAsModule =
    check:
    let
      parts = builtins.match "([a-z]+)-(.+)" check;
    in
    if parts != null && lib.elem (lib.head parts) moduleLayers then
      "${lib.last parts} works in a VM"
    else
      null;
in
{
  hostChecksOf =
    checks: name:
    lib.filter (check: checks ? ${check}) (map (test: "${name}-${test.suffix}") hostTests);

  describe =
    hostChecks: check:
    lib.findFirst (proves: proves != null) "its own test passes" [
      (otherChecks.${check} or null)
      (provesOnHost hostChecks check)
      (provesAsModule check)
    ];
}
