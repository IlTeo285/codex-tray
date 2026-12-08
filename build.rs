fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=ambienti.ico");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=settings.rc");
    winresource::WindowsResource::new()
        .append_rc_content(include_str!("settings.rc"))
        .set_manifest_file("app.manifest")
        .set_icon("ambienti.ico")
        .compile()?;
    Ok(())
}
