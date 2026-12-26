//! Compiles the screens; on Windows also gives the program its icon.

fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .with_style("fluent".into())
        // The tests look for parts by name.
        .with_debug_info(std::env::var("PROFILE").as_deref() == Ok("debug"));
    slint_build::compile_with_config("ui/app.slint", config).expect("compile ui/app.slint");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("ui/icon.ico")
            .set("ProductName", "HYPER-PRAY")
            .set("FileDescription", "HYPER-PRAY");
        res.compile().expect("add the icon to the program");
    }
}
