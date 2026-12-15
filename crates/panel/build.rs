#[cfg(feature = "link")]
fn build_link() {
    use std::path::Path;
    let root = Path::new("../..");
    let archive = root.join("packaging/link");
    let (link, asio) = if archive.exists() {
        (archive, root.join("packaging/asio"))
    } else {
        let checkouts = root.join(".local/upstream");
        (
            checkouts.join("Ableton/link"),
            checkouts.join("chriskohlhoff/asio"),
        )
    };
    assert!(
        link.join("include/ableton/Link.hpp").is_file() && asio.join("include/asio.hpp").is_file(),
        "Run scripts/upstreams to fetch the pinned Ableton Link and Asio headers"
    );
    println!("cargo:rerun-if-changed=../../upstream.lock");
    println!("cargo:rerun-if-changed=src/link_bridge.cpp");
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .include(link.join("include"))
        .include(asio.join("include"))
        .define("LINK_PLATFORM_LINUX", "1")
        .define("LINK_PLATFORM_UNIX", "1")
        .define("ASIO_STANDALONE", "1")
        .define("ASIO_NO_TYPEID", "1")
        .define("ASIO_VERSION_NAMESPACE", "link_asio_1_38_2")
        .flag_if_supported("-Wno-multichar")
        .file("src/link_bridge.cpp")
        .compile("holding_pattern_link");
    println!("cargo:rustc-link-lib=atomic");
    println!("cargo:rustc-link-lib=pthread");
}

fn main() {
    #[cfg(feature = "link")]
    build_link();
    #[cfg(any(feature = "desktop", feature = "flipper"))]
    slint_build::compile("src/panel.slint").expect("compile performance panel");
}
