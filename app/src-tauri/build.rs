fn main() {
    // Regenerate the embedded Windows resource when the desktop icon changes.
    println!("cargo:rerun-if-changed=icons/icon.ico");
    tauri_build::build()
}
