//! Ocupa el lugar del auxiliar C# en los tests de la Fuente real. Es un example
//! para que `cargo test` lo compile y `cargo build` no.
//!
//! Por cada pedido responde la línea que sigue de `guion.txt`, que está junto al
//! ejecutable. Cuando el guion se acaba, termina. En `entorno.txt` deja los nombres
//! de las variables de entorno que recibió.

use std::fs::{self, File};
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::thread;
use std::time::Duration;

/// Línea del guion: deja de atender y no termina, aunque se cierre stdin.
const COLGARSE: &str = "!colgarse";
/// Comienzo de una línea del guion que se responde sin esperar un pedido.
const SIN_PEDIDO: &str = "!sin-pedido ";
/// Comienzo de una línea del guion que hace una pausa de esos milisegundos.
const DEMORAR: &str = "!demorar ";
/// Línea que separa el guion del primer lanzamiento del de los siguientes. Si no
/// está, todos hacen lo mismo.
const AL_RELANZAR: &str = "!al-relanzar";

fn main() {
    let ejecutable = std::env::current_exe().unwrap();
    let carpeta = ejecutable.parent().unwrap();
    // El CI busca "auxiliar de mentira" para comprobar que no se distribuye.
    let guion =
        fs::read_to_string(carpeta.join("guion.txt")).expect("auxiliar de mentira: falta el guion");
    let entorno: Vec<_> = std::env::vars_os().map(|(nombre, _)| nombre).collect();
    fs::write(carpeta.join("entorno.txt"), format!("{entorno:?}")).unwrap();
    let lineas: Vec<_> = guion.lines().collect();
    let mut partes = lineas.split(|linea| *linea == AL_RELANZAR);
    let primera = partes.next().unwrap_or_default();
    let lanzamiento = contar_lanzamiento(carpeta);
    let mias = match partes.next() {
        Some(al_relanzar) if lanzamiento > 1 => al_relanzar,
        _ => primera,
    };
    atender(mias);
}

/// Anota su número de proceso en `lanzamientos.txt` y devuelve cuántos van.
fn contar_lanzamiento(carpeta: &Path) -> usize {
    let ruta = carpeta.join("lanzamientos.txt");
    let mut archivo = File::options()
        .append(true)
        .create(true)
        .open(&ruta)
        .unwrap();
    writeln!(archivo, "{}", std::process::id()).unwrap();
    fs::read_to_string(ruta).unwrap().lines().count()
}

fn atender(guion: &[&str]) {
    let mut pedidos = io::stdin().lock().lines();
    for respuesta in guion {
        if *respuesta == COLGARSE {
            loop {
                thread::park();
            }
        }
        if let Some(pausa) = respuesta.strip_prefix(DEMORAR) {
            thread::sleep(Duration::from_millis(pausa.parse().unwrap()));
            continue;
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
