fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/app.ico");
        println!("cargo:rerun-if-changed=assets/app.manifest");
        winresource::WindowsResource::new()
            .set("ProductName", "MiniTranslation")
            .set("FileDescription", "MiniTranslation")
            .set("OriginalFilename", "MiniTranslation.exe")
            .set_icon("assets/app.ico")
            .set_manifest_file("assets/app.manifest")
            .compile()
            .expect("Compile Windows resources");
    }
}
