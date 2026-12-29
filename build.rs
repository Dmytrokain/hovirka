fn main() {
    println!("cargo:rerun-if-changed=res");
    // The icon, the manifest, the version details and the settings dialog.
    embed_resource::compile("res/app.rc", embed_resource::NONE).manifest_required().unwrap();
}
