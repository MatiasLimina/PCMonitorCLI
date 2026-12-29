//! La línea con las últimas Lecturas de un Sensor, de izquierda a derecha.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};

use crate::acumulado::RECIENTES;
use crate::caracteres::Nivel;
use crate::colores::{CIAN_MARCO, CIEGO, FOSFORO_VIVO, TINTA_APOYO, familia};
use crate::fuente::Sensor;
use crate::lienzo::{ancho, medias_celdas, pon, pon_a_la_derecha};
use crate::principales::Principales;

/// Con menos no se distingue la forma de la línea.
const MINIMO: (u16, u16) = (20, 5);
/// Cuántas columnas ocupa lo más nuevo, que va encendido.
const ENCENDIDAS: u16 = 4;
const AHORA: &str = "ahora";

/// Va del Mín al Máx de la sesión, que se leen a la derecha, y se corta donde faltó la
/// Lectura. Si no entra, devuelve `false` y no dibuja nada.
pub fn dibujar(
    buffer: &mut Buffer,
    area: Rect,
    sensor: &Sensor,
    principales: &Principales,
) -> bool {
    let acumulado = principales.acumulado;
    // Sin extremos no hubo ninguna Lectura.
    let Some(extremos) = acumulado.min_max(&sensor.id) else {
        return false;
    };
    let numero = |valor| sensor.tipo.numero(valor);
    let max = format!("Máx {}", numero(extremos.max));
    let min = format!("Mín {}", numero(extremos.min));
    let rotulos = ancho(&max).max(ancho(&min)) + 1;
    let linea = Rect {
        width: area.width.saturating_sub(rotulos),
        height: area.height.saturating_sub(1),
        ..area
    };
    if linea.width < MINIMO.0 || area.height < MINIMO.1 {
        return false;
    }

    // Cada Lectura tiene su lugar aunque todavía no haya sesenta. Sin ancho para
    // todas, quedan afuera las más viejas.
    let lugares = usize::from(linea.width).min(RECIENTES);
    let lecturas: Vec<_> = acumulado.recientes(&sensor.id).take(lugares).collect();
    let mas_vieja = lecturas.len().saturating_sub(1);
    let ultima = linea.width - 1;
    let columna = |edad: usize| {
        let desde_ahora = edad as f64 * f64::from(ultima) / (lugares - 1) as f64;
        ultima - desde_ahora.round() as u16
    };
    let recorrido = extremos.max - extremos.min;
    let medias = linea.height * 2;
    // En medias celdas desde arriba.
    let altura = |lectura: f64| {
        let parte = if recorrido > 0.0 {
            (extremos.max - lectura) / recorrido
        } else {
            0.5
        };
        parte * f64::from(medias - 1)
    };

    let mut alturas = vec![None; linea.width.into()];
    for (edad, lectura) in lecturas.iter().enumerate() {
        let Some(actual) = lectura.map(altura) else {
            continue;
        };
        let hasta = columna(edad);
        alturas[usize::from(hasta)] = Some(actual.round() as u16);
        // Entre dos Lecturas seguidas, una recta.
        if let Some(anterior) = lecturas.get(edad + 1).copied().flatten().map(altura) {
            let desde = columna(edad + 1);
            for x in desde..hasta {
                let avance = f64::from(x - desde) / f64::from(hasta - desde);
                let y = anterior + (actual - anterior) * avance;
                alturas[usize::from(x)] = Some(y.round() as u16);
            }
        }
    }

    pintar(buffer, linea, &alturas, sensor, principales.nivel);
    let apoyo = Style::new().fg(TINTA_APOYO);
    pon(buffer, linea.right() + 1, linea.y, &max, apoyo);
    pon(buffer, linea.right() + 1, linea.bottom() - 1, &min, apoyo);

    let ciego = Style::new().fg(CIEGO);
    pon_a_la_derecha(buffer, linea.right(), linea.bottom(), AHORA, ciego);
    if mas_vieja > 0 {
        let segundos = acumulado.hace(mas_vieja).as_secs_f64().round();
        let texto = format!("−{segundos} s");
        // Debajo de la más vieja, sin pisar "ahora".
        let tope = linea.right() - ancho(AHORA) - 1 - ancho(&texto);
        let x = (linea.x + columna(mas_vieja)).min(tope);
        pon(buffer, x, linea.bottom(), &texto, ciego);
    }
    true
}

/// La línea con su sombra, sobre una grilla de puntos.
fn pintar(buffer: &mut Buffer, area: Rect, alturas: &[Option<u16>], sensor: &Sensor, nivel: Nivel) {
    let tonos = familia(sensor.tipo);
    let medias = area.height * 2;
    let mut anterior = None;
    for (x, altura) in (0..area.width).zip(alturas) {
        let mut colores: Vec<Option<Color>> = vec![None; medias.into()];
        if let Some(altura) = *altura {
            // Llega hasta la columna de al lado, para que no queden escalones sueltos.
            let desde = match anterior {
                Some(otra) if otra < altura => otra + 1,
                Some(otra) if otra > altura => otra - 1,
                _ => altura,
            };
            let color = if x + ENCENDIDAS >= area.width {
                FOSFORO_VIVO
            } else if x > area.width / 2 {
                tonos.vivo
            } else {
                tonos.medio
            };
            let (arriba, abajo) = (altura.min(desde), altura.max(desde));
            for y in 0..medias {
                colores[usize::from(y)] = match y {
                    _ if (arriba..=abajo).contains(&y) => Some(color),
                    // Se confundiría con la línea.
                    _ if nivel == Nivel::Ascii => None,
                    _ if y == abajo + 1 => Some(tonos.sombra),
                    _ if (abajo + 2..=abajo + 3).contains(&y) => Some(tonos.pista),
                    _ => None,
                };
            }
        }
        anterior = *altura;
        for (y, par) in (0..area.height).zip(colores.chunks(2)) {
            let (columna, fila) = (area.x + x, area.y + y);
            if par == [None, None] {
                if x % 8 == 0 && y % 3 == 1 {
                    pon(buffer, columna, fila, "·", Style::new().fg(CIAN_MARCO));
                }
            } else {
                medias_celdas(buffer, columna, fila, par[0], par[1], nivel);
            }
        }
    }
}
