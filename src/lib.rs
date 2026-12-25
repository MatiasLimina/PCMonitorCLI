mod acumulado;
mod arbol;
pub mod dashboard;
mod filas;
pub mod fuente;
mod lista;
mod panel_dividido;

// Los datos falsos existen solo al desarrollar: con `--release` no se compilan.
#[cfg(debug_assertions)]
pub mod fuente_falsa;
