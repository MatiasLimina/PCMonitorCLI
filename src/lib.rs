mod acumulado;
mod arbol;
pub mod dashboard;
pub mod elevacion;
mod filas;
pub mod fuente;
pub mod fuente_lhm;
mod lista;
mod panel_dividido;
mod principales_lhm;
pub mod sistema;

// Los datos falsos existen solo al desarrollar: con `--release` no se compilan.
#[cfg(debug_assertions)]
pub mod fuente_falsa;
