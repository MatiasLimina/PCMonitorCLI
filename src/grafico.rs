//! El gráfico de columnas de un Sensor: una por Lectura, con la última a la derecha.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::acumulado::RECIENTES;
use crate::colores::{CIAN_MARCO, CIEGO, TINTA_APOYO, TINTA_FRIA, familia};
use crate::fuente::Sensor;
use crate::lienzo::{
    SIN_VALOR, Talla, acortar, ancho, cifras, medias_celdas, pon, pon_a_la_derecha,
};
use crate::principales::Principales;

/// Desde este alto, la Lectura va en cifras de bloques.
const ALTO_CON_CIFRA: u16 = 10;
/// Al lado de la cifra: la unidad, y arriba a la derecha el tiempo.
const AL_LADO: u16 = 14;

/// Los porcentajes van de 0 a 100; lo demás, de 0 a su Máx. `motivo` es por qué no hay
/// Lectura, si falta.
pub fn dibujar(
    buffer: &mut Buffer,
    area: Rect,
    sensor: &Sensor,
    principales: &Principales,
    motivo: &str,
) {
    let acumulado = principales.acumulado;
    let maximo = acumulado.min_max(&sensor.id).map_or(0.0, |e| e.max);
    let (tope, rotulo_del_tope) = match sensor.tipo.unidad() {
        "%" => (100.0, "100".into()),
        // Si no llega a verse más que un cero, no se lo agranda.
        _ if maximo < 0.1 => (1.0, "1".into()),
        _ => (maximo, sensor.tipo.numero(maximo)),
    };
    let columnas = area.width.saturating_sub(ancho(&rotulo_del_tope) + 1);
    let columnas = columnas.min(RECIENTES as u16);
    let visibles = acumulado.recientes(&sensor.id).take(columnas.into());
    let lecturas: Vec<_> = visibles.collect();

    let aire = u16::from(area.height >= ALTO_CON_CIFRA);
    let y = area.y + aire;
    let (fin, filas) = lectura(buffer, Rect { y, ..area }, sensor, principales, motivo);
    let segundos = acumulado.hace(lecturas.len().saturating_sub(1));
    let tiempo = format!("últimos {} s", segundos.as_secs_f64().round());
    // Abajo a la derecha de la cifra. Si ahí no entra, arriba.
    let ultima = y + filas - 1;
    let renglon = if fin + ancho(&tiempo) < area.right() {
        ultima
    } else {
        y
    };
    let ciego = Style::new().fg(CIEGO);
    if lecturas.len() > 1 {
        pon_a_la_derecha(buffer, area.right(), renglon, &tiempo, ciego);
    }

    let arriba = ultima + 1 + aire;
    let alto = area.bottom().saturating_sub(arriba);
    if alto == 0 || columnas == 0 {
        return;
    }
    let tonos = familia(sensor.tipo);
    let medias = alto * 2;
    for x in 0..columnas {
        let edad = usize::from(columnas - 1 - x);
        // El 0 se ve como un piso, para distinguirlo de una Lectura ausente.
        let llega = lecturas.get(edad).copied().flatten().map_or(0, |lectura| {
            let parte = lectura / tope * f64::from(medias);
            (parte.round() as u16).clamp(1, medias)
        });
        let cuerpo = if x * 3 >= columnas * 2 {
            tonos.medio
        } else {
            tonos.apagado
        };
        let color = |media: u16| match llega {
            _ if media >= llega => None,
            _ if media + 1 == llega => Some(tonos.vivo),
            _ => Some(cuerpo),
        };
        for fila in 0..alto {
            let (columna, renglon) = (area.x + x, arriba + fila);
            // Se cuentan desde abajo.
            let base = (alto - 1 - fila) * 2;
            if color(base).is_some() {
                let (arriba, abajo) = (color(base + 1), color(base));
                medias_celdas(buffer, columna, renglon, arriba, abajo, principales.nivel);
            } else if x % 8 == 0 && fila % 2 == 0 {
                pon(buffer, columna, renglon, "·", Style::new().fg(CIAN_MARCO));
            }
        }
    }
    let x = area.x + columnas + 1;
    pon(buffer, x, arriba, &rotulo_del_tope, ciego);
    if alto > 1 {
        pon(buffer, x, area.bottom() - 1, "0", ciego);
    }
}

/// La Lectura actual, en cifras si entran. Devuelve dónde termina y las filas que ocupa.
fn lectura(
    buffer: &mut Buffer,
    area: Rect,
    sensor: &Sensor,
    principales: &Principales,
    motivo: &str,
) -> (u16, u16) {
    let (x, y) = (area.x, area.y);
    let fuerte = Style::new().fg(TINTA_FRIA).bold();
    let apoyo = Style::new().fg(TINTA_APOYO);
    let con_cifra = area.height >= ALTO_CON_CIFRA;
    let talla = Talla::CHICA;
    let filas = if con_cifra { talla.alto() } else { 1 };
    let Some(lectura) = sensor.lectura else {
        let texto = acortar(&format!("{SIN_VALOR}  {motivo}"), area.width);
        return (pon(buffer, x, y, &texto, fuerte), filas);
    };
    let numero = sensor.tipo.numero(lectura);
    let color = familia(sensor.tipo).vivo;
    let (marca, cuanto) = principales.acumulado.cambio(sensor).unwrap_or_default();
    if con_cifra && talla.ancho_de(&numero) + AL_LADO <= area.width {
        let x = cifras(buffer, x, y, &numero, talla, color, principales.nivel) + 1;
        pon(buffer, x, y + 1, sensor.tipo.unidad(), apoyo);
        let cambio = format!("{marca} {cuanto}");
        let entra = x + ancho(&cambio) <= area.right();
        let cambio = if entra { &cambio } else { marca };
        return (pon(buffer, x, y + 2, cambio, fuerte), filas);
    }
    let texto = format!("{numero} {} {marca}", sensor.tipo.unidad());
    let valor = Style::new().fg(color).bold();
    let fin = pon(buffer, x, y, &acortar(&texto, area.width), valor);
    (fin, filas)
}
