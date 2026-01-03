fn main() {
    // Tell cargo about our custom cfg
    println!("cargo::rustc-check-cfg=cfg(has_tdlib)");
    println!("cargo::rustc-check-cfg=cfg(has_rlottie)");

    let mut tdlib_found = false;
    let mut rlottie_found = false;
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();

    // First, check for local TDLib in project directory
    let local_tdlib = format!("{}/tdlib/lib", manifest_dir);
    let local_lib_path = format!("{}/libtdjson.so", local_tdlib);

    if std::path::Path::new(&local_lib_path).exists() {
        println!("cargo:rustc-link-search=native={}", local_tdlib);
        // Set rpath so the binary can find the library at runtime
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", local_tdlib);
        tdlib_found = true;
    } else if let Ok(lib) = pkg_config::Config::new()
        .atleast_version("1.8.0")
        .probe("tdjson")
    {
        // Try pkg-config
        for path in lib.link_paths {
            println!("cargo:rustc-link-search=native={}", path.display());
        }
        tdlib_found = true;
    } else {
        // TDLib not found via pkg-config, try common locations
        let search_paths = [
            "/usr/lib",
            "/usr/lib64",
            "/usr/local/lib",
            "/usr/local/lib64",
            "/app/lib", // Flatpak
        ];

        for path in search_paths {
            let lib_path = format!("{}/libtdjson.so", path);
            if std::path::Path::new(&lib_path).exists() {
                println!("cargo:rustc-link-search=native={}", path);
                tdlib_found = true;
                break;
            }
        }
    }

    if tdlib_found {
        println!("cargo:rustc-cfg=has_tdlib");
        println!("cargo:rustc-link-lib=tdjson");
    } else {
        println!("cargo:warning=TDLib (libtdjson) not found. Building without Telegram support.");
        println!("cargo:warning=Install TDLib to enable Telegram features.");
    }

    // Check for local rlottie in project directory
    let local_rlottie = format!("{}/rlottie/lib", manifest_dir);
    let local_rlottie_path = format!("{}/librlottie.so", local_rlottie);

    if std::path::Path::new(&local_rlottie_path).exists() {
        println!("cargo:rustc-link-search=native={}", local_rlottie);
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", local_rlottie);
        rlottie_found = true;
    } else if pkg_config::Config::new().probe("rlottie").is_ok() {
        rlottie_found = true;
    }

    if rlottie_found {
        println!("cargo:rustc-cfg=has_rlottie");
        println!("cargo:rustc-link-lib=rlottie");
    } else {
        println!("cargo:warning=rlottie not found. Animated stickers will not be supported.");
    }

    // Re-run if these change
    println!("cargo:rerun-if-env-changed=LIBRARY_PATH");
    println!("cargo:rerun-if-env-changed=LD_LIBRARY_PATH");
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");
}
