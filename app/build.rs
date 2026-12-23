fn main() {
    println!("cargo:rerun-if-changed=busycrab.rc");
    println!("cargo:rerun-if-changed=../tray/busycrab.ico");
    embed_resource::compile("busycrab.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("the Windows resource compiler (rc.exe) is needed for the icon and version info");
}
