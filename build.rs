fn main() {
    println!("cargo:rustc-check-cfg=cfg(has_xvfb)");
    #[cfg(all(target_os = "linux", feature = "x11"))]
    {
        use std::os::unix::fs::PermissionsExt;

        pkg_config::Config::new().atleast_version("1").probe("x11").unwrap();
        pkg_config::Config::new().atleast_version("1").probe("xtst").unwrap();

        println!("cargo:rerun-if-env-changed=PATH");
        let path = std::env::var_os("PATH").unwrap_or_default();
        let available = ["Xvfb", "xvfb-run", "xauth"].iter().all(|tool| {
            let executable = std::env::split_paths(&path)
                .map(|directory| directory.join(tool))
                .find(|path| path.metadata().is_ok_and(|metadata| {
                    metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
                }));
            if let Some(executable) = executable {
                println!("cargo:rerun-if-changed={}", executable.display());
                true
            } else {
                // Detect tools installed later into an existing PATH directory.
                for directory in std::env::split_paths(&path).filter(|path| path.is_dir()) {
                    println!("cargo:rerun-if-changed={}", directory.display());
                }
                false
            }
        });
        if available {
            println!("cargo:rustc-cfg=has_xvfb");
        }
    }
}
