//! Pone el icono y los datos que Windows muestra en el Administrador de tareas y en Propiedades.
fn main() {
    println!("cargo:rerun-if-changed=atajo.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("atajo.ico").set("FileDescription", "Atajo").set("ProductName", "Atajo by Visox");
    r.compile().expect("rc.exe viene con las herramientas de compilación de Windows");
}
