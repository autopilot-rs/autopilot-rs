fn main() {
    #[cfg(all(target_os = "linux", feature = "x11"))]
    {
        pkg_config::Config::new().atleast_version("1").probe("x11").unwrap();
        pkg_config::Config::new().atleast_version("1").probe("xtst").unwrap();
    }
}
