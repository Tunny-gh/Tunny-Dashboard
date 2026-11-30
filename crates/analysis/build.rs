fn main() {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let libs_dir = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("libs");
    // Link directly to the pre-built LightGBM shared library.
    // On Windows (MSVC): links lib_lightgbm.lib (import library generated from lib_lightgbm.dll).
    if cfg!(target_os = "macos") {
        // Export the library dependency through the rlib metadata as well as
        // linking this package's own test binaries. Entries retain their rpath.
        println!("cargo:rustc-link-search=native={}", libs_dir.display());
        println!("cargo:rustc-link-lib=dylib=_lightgbm");
        println!("cargo:rustc-link-arg=-Wl,-L{}", libs_dir.display());
        println!("cargo:rustc-link-arg=-Wl,-l_lightgbm");
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", libs_dir.display());
    } else if cfg!(target_os = "windows") {
        // Windows (MSVC): links lib_lightgbm.lib (import library from the DLL).
        // The literal file name is lib_lightgbm.lib, so the link name is `lib_lightgbm`.
        println!("cargo:rustc-link-search=native={}", libs_dir.display());
        println!("cargo:rustc-link-lib=dylib=lib_lightgbm");
    } else {
        // Linux: the shared object is `lib_lightgbm.so`. `rustc-link-lib=dylib=NAME`
        // links `libNAME.so`, so NAME must be `_lightgbm` (→ lib_lightgbm.so).
        // The previous `lib_lightgbm` wrongly resolved to `liblib_lightgbm.so`.
        println!("cargo:rustc-link-search=native={}", libs_dir.display());
        println!("cargo:rustc-link-lib=dylib=_lightgbm");
        // -rpath lets the produced binary/test locate the .so at runtime, matching
        // the macOS branch above.
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", libs_dir.display());
    }

    // Windows loads the DLL from the executable's directory or PATH.
    if cfg!(target_os = "windows") {
        let dll_src = libs_dir.join("lib_lightgbm.dll");
        println!("cargo:rerun-if-changed={}", dll_src.display());
        if dll_src.exists() {
            let out_dir =
                std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR not set"));
            // Cargo 1.100 split the package and hash into separate directories under build/.
            if let Some(profile_dir) = out_dir
                .ancestors()
                .find(|dir| dir.file_name().is_some_and(|name| name == "build"))
                .and_then(std::path::Path::parent)
            {
                let _ = std::fs::copy(&dll_src, profile_dir.join("lib_lightgbm.dll"));
                let deps_dir = profile_dir.join("deps");
                if deps_dir.exists() {
                    let _ = std::fs::copy(&dll_src, deps_dir.join("lib_lightgbm.dll"));
                }
            }
        }
    }

    println!("cargo:rerun-if-changed=build.rs");
}
