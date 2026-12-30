//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    println!("cargo:rerun-if-changed=../../.git/logs/HEAD");
    // How many steps it took to get here from Smooth 0.6.0. Built from the packed source there is no such number.
    let n = std::process::Command::new("git").args(["rev-list", "--count", "f8599a83c7216d11eca02cb884f4af203839281f^..HEAD"]).output().ok().filter(|o| o.status.success());
    println!("cargo:rustc-env=BUILD={}", n.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default());
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/charmillion.ico")
        .set_manifest_file("res/smooth.manifest")
        .set("ProductName", "Charmillion")
        .set("FileDescription", "Charmillion")
        .set("CompanyName", "Smooth contributors")
        .set("OriginalFilename", "charmillion.exe")
        .set("InternalName", "charmillion")
        .set("LegalCopyright", "Smooth contributors, GPL-3.0. Charmillion is a modified version.");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
