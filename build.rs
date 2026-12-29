fn main() {
    println!("cargo:rerun-if-changed=res");
    // The icon, the manifest and the version details.
    #[cfg(windows)]
    embed_resource::compile("res/app.rc", embed_resource::NONE).manifest_required().unwrap();
}
