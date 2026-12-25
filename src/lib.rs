mod acumulado;
mod arbol;
pub mod dashboard;
pub mod fuente;

// Los datos falsos existen solo al desarrollar: con `--release` no se compilan.
#[cfg(debug_assertions)]
pub mod fuente_falsa;
