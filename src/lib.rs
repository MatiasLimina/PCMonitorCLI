mod acomodo;
mod acumulado;
mod arbol;
mod colores;
pub mod dashboard;
mod desplegable;
pub mod elevacion;
mod filas;
pub mod fuente;
pub mod fuente_lhm;
mod grafico;
mod grande;
mod historial;
mod instrumentos;
mod lienzo;
mod lista;
mod marco;
mod menu;
mod panel_dividido;
mod principales;
mod principales_lhm;
pub mod sistema;
mod tablero;
mod tarjetas;
mod ventilador;

// Los datos falsos existen solo al desarrollar: con `--release` no se compilan.
#[cfg(debug_assertions)]
pub mod fuente_falsa;
