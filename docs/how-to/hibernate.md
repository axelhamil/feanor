# Hibernate (`hibernate`)

Close the lid, walk away, come back to the same session days later. A host with `disk` that imports `feanor.features.hibernate` can hibernate. Closing the lid suspends, then hibernates after a while. This page covers what it sets up, how to add it to a machine already installed, and how it lives with Secure Boot.

```nix
imports = [
  feanor.features.disk
  feanor.features.hibernate
];

hibernate.swapSize = "32G";
```

## What it sets

| | |
|---|---|
| Swap | a `@swap` btrfs subvolume on `/swap`, inside LUKS, holding `/swap/swapfile` of `hibernate.swapSize` (`16G` by default: match the RAM). Not snapshotted by btrbk, not touched by the rollback of `/`. |
| zram | when the profile brings it (`desktop`, `laptop`, `pi`), stays first: its priority (5) is above the swap file's (0), so the swap file only fills when zram is full, and at hibernation. |
| Resume | the systemd initrd resumes from the `HibernateLocation` EFI variable that systemd writes at hibernation: no `resume=` nor `resume_offset` on the kernel command line, so nothing to compute after the install. |
| Lid | `HandleLidSwitch = "suspend-then-hibernate"` (a default you can override), hibernating after `hibernate.delay` (`2h`) asleep. |

At resume, in order:

1. The initrd unlocks the disk (passphrase, or the TPM2 when enrolled).
2. systemd-hibernate-resume restores the image.
3. The rollback of `/` (and of `/home` with `wipe-home`) runs after that step, so it never touches a hibernated system.

A resume keeps `/` as it was; only a normal boot wipes it. The module asserts this ordering. The `feature-hibernate` check installs a machine, hibernates it and resumes it with `/` and its processes intact. Then it boots it normally and finds `/` wiped.

## Add it to an installed machine

disko creates the swap file at install only. On a machine installed without it, create it by hand, then add the feature and switch:

```sh
sudo mount -o subvol=/ /dev/mapper/cryptroot /mnt
sudo btrfs subvolume create /mnt/@swap
sudo btrfs filesystem mkswapfile --size 16G /mnt/@swap/swapfile
sudo umount /mnt
```

Changing `hibernate.swapSize` later also takes a new swap file: `swapoff /swap/swapfile`, delete it, `mkswapfile` again, `swapon`.

## Check it worked

After the switch (or the first boot of a new install), the swap file is on and hibernation is allowed. Save your work before the first try: a resume that fails boots a fresh session, and what was open is lost.

```sh
swapon --show                  # lists /swap/swapfile, beside /dev/zram0 when the profile brings zram
systemctl hibernate            # the machine powers off; at the next start, unlock the disk and the session comes back
```

When the machine stays on instead, `journalctl -b -u systemd-hibernate.service` says why.

## Secure Boot and the TPM2

Linux refuses to hibernate under kernel lockdown, since nothing signs the image. NixOS kernels are built without the lockdown module (`SECURITY_LOCKDOWN_LSM` off) and lanzaboote does not turn it on, so hibernation works with `secure-boot`. A kernel built with that module and booted with `lockdown=integrity` or `confidentiality` loses it.

The image sits inside LUKS, so it is encrypted at rest. With a TPM2 token, the disk opens on its own at resume like at boot: the session is then guarded by the screen lock, which the `lock` app turns on before sleeping when the host or the person lists it.
