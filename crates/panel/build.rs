fn main() {
    #[cfg(any(feature = "desktop", feature = "flipper"))]
    slint_build::compile("src/panel.slint").expect("compile performance panel");
}
