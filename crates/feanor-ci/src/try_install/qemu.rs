use std::path::Path;

use feanor_kit::Invocation;

use super::infra::State;

pub(super) fn tpm(state: &Path, socket: &Path, pid_file: &Path) -> Invocation {
    Invocation::new(
        "swtpm",
        &[
            "socket",
            "--tpmstate",
            &format!("dir={}", state.display()),
            "--ctrl",
            &format!("type=unixio,path={}", socket.display()),
            "--pid",
            &format!("file={}", pid_file.display()),
            "--tpm2",
            "--terminate",
            "--daemon",
        ],
    )
}

pub(super) fn vm(
    name: &str,
    firmware: &Path,
    state: &State,
    tpm_socket: &Path,
    iso: &Path,
) -> Invocation {
    Invocation::new(
        "qemu-system-x86_64",
        &[
            "-name",
            &format!("try-install {name}"),
            "-machine",
            "q35,smm=on,accel=kvm",
            "-cpu",
            "max",
            "-smp",
            "4",
            "-m",
            "4096",
            "-global",
            "driver=cfi.pflash01,property=secure,value=on",
            "-drive",
            &format!(
                "if=pflash,format=raw,unit=0,readonly=on,file={}",
                firmware.display()
            ),
            "-drive",
            &format!(
                "if=pflash,format=raw,unit=1,file={}",
                state.variables().display()
            ),
            "-chardev",
            &format!("socket,id=chrtpm,path={}", tpm_socket.display()),
            "-tpmdev",
            "emulator,id=tpm0,chardev=chrtpm",
            "-device",
            "tpm-tis,tpmdev=tpm0",
            "-drive",
            &format!(
                "if=none,id=disk,format=qcow2,file={}",
                state.disk().display()
            ),
            "-device",
            "virtio-blk-pci,drive=disk,bootindex=1",
            "-drive",
            &format!(
                "if=none,id=iso,media=cdrom,readonly=on,file={}",
                iso.display()
            ),
            "-device",
            "ide-cd,drive=iso,bootindex=2",
            "-nic",
            "user,model=virtio-net-pci",
            "-vga",
            "none",
            "-device",
            "virtio-gpu-pci",
            "-device",
            "qemu-xhci",
            "-device",
            "usb-tablet",
        ],
    )
}
