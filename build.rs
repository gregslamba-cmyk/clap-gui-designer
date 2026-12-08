// build.rs per `greg_gui_core`.
// Forza la ricompilazione del crate ogni volta che un asset PNG sotto
// `assets/` viene sostituito, disattivando la cache di cargo sulle texture
// embeddate tramite `include_bytes!` in `texture_skin.rs` e `gui_layout_audit.rs`.
fn main() {
    println!("cargo:rerun-if-changed=../../assets");
}
