//! El Tablero cuando no entra ni el recuadro de un panel: cada uno es una Tira, de uno o dos
//! renglones.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::colores::{CHAPA, CIEGO, FILA_ACTIVA, GRAFITO, TINTA_APOYO, TINTA_FRIA, familia};
use crate::lienzo::{ancho, pon};
use crate::lista;
use crate::marco;
use crate::minimo::Minimo;
use crate::principales::{Contexto, Principales, Renglon, con_su_clase};
use crate::tarjetas::{MARCA_DE_ELEGIDA, nombre_corto};

/// Con menos, una tira es un nombre y una Lectura.
const ANCHO_CON_DATOS: u16 = 66;
/// Lo que ocupa el nombre de un Componente en su tira, en 80 columnas.
const NOMBRE: u16 = 20;
/// Lo menos que ocupa la columna de los rótulos, para que no baile al cambiar los datos.
const ROTULO: u16 = 23;
/// Lo que siguen al rótulo de un dato la Lectura, el cambio y la regla más corta.
const DESPUES_DEL_ROTULO: u16 = 23;
/// Lo que necesitan un nombre corto y una Lectura.
const ANCHO_DE_LA_LECTURA: u16 = 13;

/// Las de esas tarjetas, con uno o dos datos según el lugar. `foco` es la posición de la elegida
/// en `paneles`. Si no entran, van las más cercanas a ella y cuántas faltan a cada lado.
pub fn dibujar(
    buffer: &mut Buffer,
    mut area: Rect,
    paneles: &[usize],
    foco: usize,
    contexto: Contexto,
) {
    let (total, alto) = (paneles.len(), usize::from(area.height));
    if alto == 0 || total == 0 {
        return;
    }
    // Es una lista de un renglón por panel, salvo que sobre mucho alto.
    let renglones = if total * 3 <= alto { 2 } else { 1 };
    // Con un solo renglón, es para el elegido.
    let solo_el_elegido = alto == 1 && total > 1;
    let entran = match total <= alto {
        true => total,
        false if solo_el_elegido => 1,
        false => alto - 1,
    };
    let desde = lista::desde(Some(foco), total, entran as u16);
    let visibles = &paneles[desde..desde + entran];
    let elegida = paneles.get(foco).copied();
    let lados = [("↑", desde), ("↓", total - desde - entran)];
    let faltan = |separacion: &str, despues: &str| {
        let lados = lados.iter().filter(|(_, cuantos)| *cuantos > 0);
        let textos: Vec<_> = lados
            .map(|(marca, cuantos)| format!("{marca}{separacion}{cuantos}{despues}"))
            .collect();
        textos.join(if despues.is_empty() { " " } else { "   " })
    };
    let apoyo = Style::new().fg(TINTA_APOYO);
    if solo_el_elegido {
        let nota = faltan("", "");
        if area.width > ANCHO_DE_LA_LECTURA + ancho(&nota) {
            let x = area.right() - ancho(&nota);
            pon(buffer, x, area.y, &nota, apoyo);
            area.width -= ancho(&nota) + 1;
        }
    }
    if area.width < ANCHO_CON_DATOS {
        minimas(buffer, area, visibles, elegida, renglones, contexto);
        if entran < total && !solo_el_elegido {
            let textos = [faltan(" ", " más"), faltan("", "")];
            let texto = textos.iter().find(|texto| ancho(texto) <= area.width);
            let y = area.y + entran as u16;
            pon(buffer, area.x, y, texto.map_or("…", |t| t), apoyo);
        }
        return;
    }

    let datos: Vec<_> = visibles
        .iter()
        .map(|tarjeta| {
            let principales = contexto.principales(*tarjeta);
            (*tarjeta, principales, datos(&principales, renglones))
        })
        .collect();
    // El número, como en las tarjetas, y el nombre.
    let digitos = contexto.tarjetas.cantidad().to_string().len();
    let x_del_nombre = area.x + 4 + digitos as u16;
    let x = x_del_nombre + NOMBRE + area.width.saturating_sub(marco::ANCHO_MINIMO) / 2;
    // Con poco ancho, el que cede es el nombre.
    let x = x.min(area.right() - 2 - ROTULO - DESPUES_DEL_ROTULO);
    let ancho_de_los_datos = area.right() - 2 - x;
    let rotulos = datos.iter().flat_map(|(_, _, renglones)| renglones);
    let rotulo = rotulos.map(|r| ancho(&r.rotulo) + 1).max().unwrap_or(0);
    let columna = rotulo.clamp(ROTULO, ancho_de_los_datos - DESPUES_DEL_ROTULO);

    let mut y = area.y;
    for (tarjeta, principales, datos) in &datos {
        let tira = Rect {
            x: area.x + 1,
            y,
            width: area.width - 2,
            height: 1,
        };
        buffer.set_style(tira, Style::new().bg(CHAPA));
        let fuerte = Style::new().fg(TINTA_FRIA).bold();
        let (marca, estilo) = marca(Some(*tarjeta) == elegida);
        let numero = format!("{marca}{:<digitos$} ", tarjeta + 1);
        pon(buffer, tira.x, y, &numero, estilo);
        let nombre = nombre_corto(&principales.tarjeta.nombre, x - x_del_nombre - 1);
        pon(buffer, x_del_nombre, y, &nombre, fuerte);
        for (dato, y) in datos.iter().zip(y..) {
            let lugar = Rect::new(x, y, ancho_de_los_datos, 1);
            let color = dato.sensor.map_or(CIEGO, |s| familia(s.tipo).vivo);
            principales.fila(buffer, lugar, dato, columna, color);
        }
        y += renglones as u16;
    }
    if entran < total && !solo_el_elegido {
        pon(buffer, area.x + 2, y, &faltan(" ", " más"), apoyo);
    }
}

/// El nombre de cada Componente con su Lectura principal y, si van dos renglones, el dato que
/// sigue.
fn minimas(
    buffer: &mut Buffer,
    area: Rect,
    visibles: &[usize],
    elegida: Option<usize>,
    renglones: usize,
    contexto: Contexto,
) {
    let digitos = contexto.tarjetas.cantidad().to_string().len();
    for (tarjeta, fila) in visibles.iter().zip(area.rows().step_by(renglones)) {
        let principales = contexto.principales(*tarjeta);
        let elegido = Some(*tarjeta) == elegida;
        let fondo = if elegido { FILA_ACTIVA } else { CHAPA };
        buffer.set_style(fila, Style::new().bg(fondo));
        let (marca, estilo_de_la_marca) = marca(elegido);
        let datos = datos(&principales, renglones);
        let dato = datos.first();
        // En el renglón del Componente no hay otro lugar para decir qué Sensor es.
        let elegida = principales.cifra_elegida().map(|cifra| {
            let clase = principales.tarjeta.clase;
            let nombre = con_su_clase(clase, &cifra.nombre());
            (nombre, format!("{}{MARCA_DE_ELEGIDA}", clase.nombre()))
        });
        let (nombre, corto) = match &elegida {
            Some((nombre, corto)) => (nombre.as_str(), corto.as_str()),
            None => {
                let tarjeta = principales.tarjeta;
                (tarjeta.nombre.as_str(), tarjeta.clase.nombre())
            }
        };
        let minimo = Minimo {
            marca: format!("{marca}{:<digitos$} ", tarjeta + 1),
            estilo_de_la_marca,
            nombre,
            acortar: nombre_corto,
            corto,
            estilo: Style::new().fg(TINTA_FRIA).bold(),
            sensor: dato.and_then(|dato| dato.sensor),
            motivo: dato.map_or("sin Lectura", |dato| dato.motivo),
        };
        minimo.dibujar(buffer, fila, contexto.acumulado);
        if let Some(dato) = datos.get(1) {
            let fila = Rect {
                y: fila.y + 1,
                ..fila
            };
            let segundo = Minimo {
                marca: " ".repeat(ancho(&minimo.marca).into()),
                estilo_de_la_marca: Style::new(),
                nombre: &dato.rotulo,
                corto: "",
                estilo: Style::new().fg(TINTA_APOYO),
                sensor: dato.sensor,
                motivo: dato.motivo,
                ..minimo
            };
            segundo.dibujar(buffer, fila, contexto.acumulado);
        }
    }
}

/// Lo que va antes del número, y con qué estilo.
fn marca(elegido: bool) -> (&'static str, Style) {
    if elegido {
        ("►", Style::new().fg(GRAFITO).bg(TINTA_APOYO).bold())
    } else {
        (" ", Style::new().fg(TINTA_FRIA).bg(GRAFITO).bold())
    }
}

/// Los primeros. Si va uno solo y no tiene Lectura, la Carga. A la cifra elegida no la
/// reemplaza nadie.
fn datos<'a>(principales: &Principales<'a>, cuantos: usize) -> Vec<Renglon<'a>> {
    let elegida = principales.cifra_elegida();
    let elegida = elegida.map(|cifra| principales.renglon_de(cifra));
    let mut datos = principales.datos_sin_la_elegida();
    if cuantos == 1 && elegida.is_none() {
        datos = Vec::from_iter(principales.principal_o_carga());
    }
    let renglones = datos.into_iter().map(|dato| {
        let rotulo = dato.rotulo(principales.tarjeta.clase);
        dato.renglon(principales, rotulo)
    });
    elegida.into_iter().chain(renglones).take(cuantos).collect()
}
