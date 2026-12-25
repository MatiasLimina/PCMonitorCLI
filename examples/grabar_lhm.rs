//! Graba lo que responde el auxiliar C# en esta PC y mide cuánto tarda. Es un
//! example para que la versión de distribución no lo incluya. Cómo se usa: `README.md`.
//!
//! `grabar_lhm [carpeta] [arranques] [pedidos]`. Busca el auxiliar en la subcarpeta
//! `auxiliar` de la carpeta, que por defecto es la del ejecutable de la app, y deja
//! en la subcarpeta `grabacion`:
//!
//! - `cruda.jsonl`: las dos primeras respuestas, tal cual. Puede tener datos personales.
//! - `limpia.jsonl`: las mismas, sin redes ni el uso de los discos. Hay que revisarla antes de subirla.
//! - `informe.txt`: los tiempos, o por qué falló: como administrador corre en una
//!   ventana que se cierra sola.

use std::error::Error;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

type Resultado<T> = Result<T, Box<dyn Error>>;

/// El refresco del dashboard.
const RITMO: Duration = Duration::from_secs(1);
/// Con dos alcanza para comparar una Instantánea con la siguiente.
const RESPUESTAS_GRABADAS: usize = 2;

fn main() -> ExitCode {
    let mut argumentos = std::env::args_os().skip(1);
    let carpeta = argumentos
        .next()
        .map_or_else(carpeta_de_la_app, PathBuf::from);
    let mut cantidad = |por_defecto| {
        argumentos.next().map_or(por_defecto, |argumento| {
            let numero = argumento.to_str().and_then(|texto| texto.parse().ok());
            numero.expect("las cantidades son números")
        })
    };
    let (arranques, pedidos) = (cantidad(5), cantidad(9));

    let salida = carpeta.join("grabacion");
    fs::create_dir_all(&salida).expect("no se pudo crear la carpeta de la grabación");
    let (informe, codigo) = match grabar(&carpeta, &salida, arranques, pedidos) {
        Ok(informe) => (informe, ExitCode::SUCCESS),
        Err(error) => (format!("Falló: {error}\n"), ExitCode::FAILURE),
    };
    print!("{informe}");
    fs::write(salida.join("informe.txt"), informe).expect("no se pudo guardar el informe");
    codigo
}

/// Los examples se compilan en `target/<perfil>/examples`, y la app un nivel más arriba.
fn carpeta_de_la_app() -> PathBuf {
    let ejecutable = std::env::current_exe().unwrap();
    ejecutable.ancestors().nth(2).unwrap().into()
}

fn grabar(carpeta: &Path, salida: &Path, arranques: usize, pedidos: usize) -> Resultado<String> {
    // La de una corrida anterior no tiene que pasar por la de esta.
    let limpia = salida.join("limpia.jsonl");
    if limpia.exists() {
        fs::remove_file(&limpia)?;
    }
    let auxiliar = carpeta.join("auxiliar").join("pcmonitor-auxiliar.exe");
    let mut respuestas = Vec::new();
    let mut primeros = Vec::new();
    let mut siguientes = Vec::new();
    for _ in 0..arranques {
        let arranque = medir(&auxiliar, pedidos)?;
        for (numero, (tiempo, respuesta)) in arranque.into_iter().enumerate() {
            let tiempos = if numero == 0 {
                &mut primeros
            } else {
                &mut siguientes
            };
            tiempos.push(tiempo);
            respuestas.push(respuesta);
        }
    }

    respuestas.truncate(RESPUESTAS_GRABADAS);
    let cruda = respuestas.concat();
    fs::write(salida.join("cruda.jsonl"), &cruda)?;
    fs::write(limpia, limpiar(&cruda)?)?;
    Ok(format!(
        "Primer pedido, contando el arranque: {}\nSiguientes, uno por segundo: {}\n",
        resumir(primeros),
        resumir(siguientes),
    ))
}

/// Lanza el auxiliar y devuelve cada respuesta con lo que tardó.
fn medir(auxiliar: &Path, pedidos: usize) -> Resultado<Vec<(Duration, String)>> {
    let mut inicio = Instant::now();
    let mut proceso = Command::new(auxiliar)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut stdin = proceso.stdin.take().unwrap();
    let mut stdout = BufReader::new(proceso.stdout.take().unwrap());
    let mut respuestas = Vec::new();
    for numero in 0..pedidos {
        if numero > 0 {
            thread::sleep(RITMO.saturating_sub(inicio.elapsed()));
            inicio = Instant::now();
        }
        // Si ya se cerró, lo que falta es la respuesta.
        let _ = stdin.write_all(b"\n");
        let mut respuesta = String::new();
        stdout.read_line(&mut respuesta)?;
        let tiempo = inicio.elapsed();
        if !respuesta.starts_with(r#"{"componentes":"#) {
            return Err(format!("el auxiliar respondió {respuesta:?}").into());
        }
        respuestas.push((tiempo, respuesta));
    }
    // Sin stdin, el auxiliar termina.
    drop(stdin);
    proceso.wait()?;
    Ok(respuestas)
}

fn resumir(mut tiempos: Vec<Duration>) -> String {
    tiempos.sort();
    let segundos = |tiempo: Option<&Duration>| tiempo.map_or(0.0, Duration::as_secs_f64);
    format!(
        "{} mediciones, mínimo {:.3} s, mediana {:.3} s, máximo {:.3} s",
        tiempos.len(),
        segundos(tiempos.first()),
        segundos(tiempos.get(tiempos.len() / 2)),
        segundos(tiempos.last()),
    )
}

/// Los Sensores de un disco que quedan. Los demás, como las horas encendido o el
/// espacio ocupado, cuentan cuánto lo usó su dueño.
const DE_DISCO: [&str; 7] = [
    "Temperature",
    "Total Space",
    "Read Activity",
    "Write Activity",
    "Total Activity",
    "Read Rate",
    "Write Rate",
];

/// Quita los Componentes de red (su nombre, su GUID y su tráfico son personales) y el
/// uso de los discos.
/// Falla si después queda el nombre de la máquina en algún lado.
fn limpiar(cruda: &str) -> Resultado<String> {
    let mut limpia = String::new();
    for linea in cruda.lines() {
        let mut respuesta: Value = serde_json::from_str(linea)?;
        let componentes = respuesta["componentes"].as_array_mut();
        let componentes = componentes.ok_or("la respuesta no tiene una lista de Componentes")?;
        componentes.retain(|componente| !es_de(componente, &["/nic/"]));
        for componente in componentes {
            if es_de(componente, &["/hdd/", "/ssd/", "/nvme/"])
                && let Some(sensores) = componente["sensores"].as_array_mut()
            {
                sensores.retain(|sensor| {
                    let nombre = sensor["nombre"].as_str();
                    nombre.is_some_and(|nombre| DE_DISCO.contains(&nombre))
                });
            }
        }
        limpia += &format!("{respuesta}\n");
    }
    let maquina = std::env::var("COMPUTERNAME")?.to_lowercase();
    if limpia.to_lowercase().contains(&maquina) {
        return Err("la respuesta tiene el nombre de la máquina: hay que quitarlo a mano".into());
    }
    Ok(limpia)
}

fn es_de(componente: &Value, prefijos: &[&str]) -> bool {
    let identificador = componente["identificador"].as_str().unwrap_or_default();
    prefijos
        .iter()
        .any(|prefijo| identificador.starts_with(prefijo))
}
