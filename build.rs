//! Mete el icono en el .exe de Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/icono.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/icono.ico")
        .compile()
        .expect("no se pudo meter el icono en el .exe");
}
