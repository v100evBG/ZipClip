fn main() {
    println!("cargo:rerun-if-changed=setup.manifest");
    winresource::WindowsResource::new()
        .set_icon("../src-tauri/icons/icon.ico")
        .set_manifest_file("setup.manifest")
        .set("ProductName", "ZipClip")
        .set("FileDescription", "ZipClip Setup")
        .compile()
        .expect("the Windows resources could not be built");
}
