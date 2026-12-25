//! Ocupa el lugar del auxiliar C# en los tests de la Fuente real. Es un example
//! para que `cargo test` lo compile y `cargo build` no.
//!
//! Por cada pedido responde la línea que sigue de `guion.txt`, que está junto al
//! ejecutable. Cuando el guion se acaba, termina.

use std::io::{self, BufRead};
use std::{fs, thread};

/// Línea del guion: deja de atender y no termina, aunque se cierre stdin.
const COLGARSE: &str = "!colgarse";
/// Comienzo de una línea del guion que se responde sin esperar un pedido.
const SIN_PEDIDO: &str = "!sin-pedido ";

fn main() {
    let ruta = std::env::current_exe().unwrap().with_file_name("guion.txt");
    // El CI busca "auxiliar de mentira" para comprobar que no se distribuye.
    let guion = fs::read_to_string(ruta).expect("auxiliar de mentira: falta el guion");
    let mut pedidos = io::stdin().lock().lines();
    for respuesta in guion.lines() {
        if respuesta == COLGARSE {
            loop {
                thread::park();
            }
        }
        if let Some(respuesta) = respuesta.strip_prefix(SIN_PEDIDO) {
            println!("{respuesta}");
            continue;
        }
        if pedidos.next().is_none() {
            return;
        }
        println!("{respuesta}");
    }
}
