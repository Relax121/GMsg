#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod core;
mod design;
#[cfg(windows)]
mod native;

#[cfg(windows)]
fn main() {
    std::process::exit(native::run());
}

#[cfg(not(windows))]
fn main() {
    eprintln!("GMsg requires Windows 11.");
}
#[cfg(all(windows, target_env = "gnu"))]
// The bundled GNU toolchain has no resource compiler. Embed RT_MANIFEST (24), ID 1.
::core::arch::global_asm!(
    r#"
    .section .rsrc,"dr"
    .balign 4
    .Lgmsg_resources:
    .long 0, 0, 0, 0x10000
    .long 24, 0x80000000 + (.Lgmsg_manifest_type - .Lgmsg_resources)
    .Lgmsg_manifest_type:
    .long 0, 0, 0, 0x10000
    .long 1, 0x80000000 + (.Lgmsg_manifest_id - .Lgmsg_resources)
    .Lgmsg_manifest_id:
    .long 0, 0, 0, 0x10000
    .long 0, .Lgmsg_manifest_data - .Lgmsg_resources
    .Lgmsg_manifest_data:
    .rva .Lgmsg_manifest
    .long .Lgmsg_manifest_end - .Lgmsg_manifest, 0, 0
    .Lgmsg_manifest:
    .incbin "src/native/gmsg.manifest"
    .Lgmsg_manifest_end:
    .balign 4
    .text
    "#,
);
