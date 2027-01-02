fn main() {
    println!("cargo:rerun-if-changed=res");
    // The icon, the manifest and the version details.
    #[cfg(windows)]
    embed_resource::compile("res/app.rc", embed_resource::NONE).manifest_required().unwrap();

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        macos_ui();
    }
}

/// Compiles the native windows (SwiftUI) into a static library for the target's processor, and links it with
/// the Swift libraries that every Mac has.
fn macos_ui() {
    use std::process::Command;
    let dir = "src/platform/macos/ui";
    println!("cargo:rerun-if-changed={dir}");
    let out = std::env::var("OUT_DIR").unwrap();
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        a => a,
    }
    .to_string();
    let target = format!("{arch}-apple-macos14.6");
    let run = |c: &mut Command| {
        let o = c.output().unwrap_or_else(|e| panic!("can't run {c:?}: {e}"));
        if !o.status.success() {
            panic!("{c:?} failed:\n{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        }
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    };
    let sdk = run(Command::new("xcrun").args(["--sdk", "macosx", "--show-sdk-path"]));
    let swiftc = run(Command::new("xcrun").args(["--sdk", "macosx", "-f", "swiftc"]));
    let lib = format!("{out}/libtadui.a");
    let mut sources = Vec::new();
    swift_files(dir.as_ref(), &mut sources);
    sources.sort();
    run(Command::new(&swiftc).args([
        "-emit-library", "-static", "-parse-as-library", "-O", "-whole-module-optimization", "-swift-version", "5",
        "-module-name", "TADUI", "-target", &target, "-sdk", &sdk,
        "-I", dir, "-o", &lib,
    ]).args(&sources));
    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-lib=static=tadui");
    // The Swift runtime is part of macOS; the compatibility pieces come with the compiler.
    let toolchain = std::path::Path::new(&swiftc).parent().unwrap().parent().unwrap().join("lib/swift/macosx");
    println!("cargo:rustc-link-search=native={}", toolchain.display());
    println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    // `if #available` needs a helper from clang's runtime, which Rust doesn't link by itself.
    let rt = run(Command::new("xcrun").args(["--sdk", "macosx", "clang", "--print-runtime-dir"]));
    println!("cargo:rustc-link-search=native={rt}");
    println!("cargo:rustc-link-lib=static=clang_rt.osx");
    for f in ["SwiftUI", "AppKit", "AVFoundation", "Combine"] {
        println!("cargo:rustc-link-lib=framework={f}");
    }
}

fn swift_files(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            swift_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "swift") {
            found.push(path);
        }
    }
}
