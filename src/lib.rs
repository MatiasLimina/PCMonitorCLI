mod acomodo;
mod acumulado;
mod ayuda;
mod caracteres;
mod colores;
pub mod dashboard;
mod desplegable;
pub mod elevacion;
mod explorador;
pub mod fuente;
pub mod fuente_lhm;
mod grafico;
mod grande;
pub mod guardado;
mod historial;
mod instrumentos;
mod lienzo;
mod lista;
mod marco;
mod menu;
mod minimo;
mod plano;
mod principales;
mod principales_lhm;
pub mod registro;
mod renglones;
pub mod sistema;
mod tablero;
mod tarjetas;
mod ventilador;

// Los datos falsos existen solo al desarrollar: con `--release` no se compilan.
#[cfg(debug_assertions)]
pub mod fuente_falsa;
