//! Sign, manifest and the names that Windows shows. Only when it is built on Windows: elsewhere `cargo check` must work without a resource compiler.
fn main() {
    println!("cargo::rerun-if-changed=../../windows");
    println!("cargo::rerun-if-changed=../../texts.csv");
    if !cfg!(windows) || std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let texts = std::fs::read_to_string("../../texts.csv").expect("texts.csv");
    let name = texts
        .lines()
        .find_map(|line| line.strip_prefix("app.name,"))
        .and_then(|rest| rest.split(',').next())
        .expect("app.name in texts.csv");
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("../../windows/nomangle.ico")
        .set_manifest_file("../../windows/nomangle.manifest")
        .set("FileDescription", name) // Windows shows this one in "Open with"
        .set("ProductName", name);
    resource.compile().expect("the resources of the .exe");
}
