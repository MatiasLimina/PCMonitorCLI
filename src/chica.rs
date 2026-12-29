//! El Tablero en una ventana chica: un Componente arriba y los demás en tiras.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::colores::{CHAPA, CIEGO, GRAFITO, TINTA_APOYO, TINTA_FRIA, familia};
use crate::lienzo::{aclarar_borde, ancho, pon, vigas};
use crate::lista;
use crate::marco::{self, Ayuda, titulo};
use crate::principales::{Contexto, Principales, Renglon};
use crate::tablero::Interior;
use crate::tarjetas::nombre_corto;
use crate::ventilador::Rotor;

/// Con este alto para la vista, el panel lleva aire.
const ALTO_COMODO: u16 = 22;
const PANEL_COMODO: u16 = 12;
const PANEL: u16 = 9;
/// Lo que ocupa el nombre de un Componente en su tira, en 80 columnas.
const NOMBRE: u16 = 20;
/// Lo menos que ocupa la columna de los rótulos, para que no baile al cambiar los datos.
const ROTULO: u16 = 23;
/// Lo que siguen al rótulo de un dato la Lectura, el cambio y la regla más corta.
const DESPUES_DEL_ROTULO: u16 = 23;

/// `arriba` es la posición de la tarjeta del panel, con lo que muestra. `None` si no hay
/// ninguna.
pub fn dibujar(
    buffer: &mut Buffer,
    zona: Rect,
    arriba: Option<(usize, Interior)>,
    contexto: Contexto,
    rotor: &mut Rotor,
) {
    let fria = Style::new().fg(TINTA_FRIA);
    let Some((tarjeta, interior)) = arriba else {
        let aviso = "No hay Componentes para el tablero. / muestra todos los Sensores";
        pon(buffer, zona.x + 1, zona.y + 1, aviso, fria);
        return;
    };
    if !marco::se_distingue(zona) {
        let aviso = "Falta lugar: agrandá la ventana";
        pon(buffer, zona.x, zona.y, aviso, fria);
        return;
    }
    let alto = if zona.height >= ALTO_COMODO {
        PANEL_COMODO
    } else {
        PANEL.min(zona.height)
    };
    let panel = Rect {
        height: alto,
        ..zona
    };
    vigas(buffer, &[panel]);
    aclarar_borde(buffer, panel, TINTA_APOYO);
    let ficha = interior.principales.tarjeta;
    let texto = format!("{} {}", tarjeta + 1, ficha.nombre);
    titulo(buffer, panel, &texto, &[ficha.clase.nombre()], true);
    let adentro = Rect {
        x: panel.x + 3,
        y: panel.y + 1,
        width: panel.width - 6,
        height: panel.height - 2,
    };
    interior.dibujar_apaisado(buffer, adentro, rotor);

    let abajo = Rect {
        y: panel.bottom(),
        height: zona.height - alto,
        ..zona
    };
    tiras(buffer, abajo, tarjeta, contexto);
}

/// Las de todos menos el de arriba, con uno o dos datos según el lugar. Si no entran, las más
/// cercanas a él y cuántas faltan a cada lado.
fn tiras(buffer: &mut Buffer, mut area: Rect, arriba: usize, contexto: Contexto) {
    let otros: Vec<_> = (0..contexto.tarjetas.cantidad())
        .filter(|tarjeta| *tarjeta != arriba)
        .collect();
    let (total, alto) = (otros.len(), usize::from(area.height));
    if alto == 0 {
        return;
    }
    let renglones = if total * 2 <= alto { 2 } else { 1 };
    let entran = if total <= alto { total } else { alto - 1 };
    // Un renglón de aire debajo del panel, si sobra.
    if entran == total && total * renglones < alto {
        area.y += 1;
    }
    // Antes que el de arriba hay tantos como su posición.
    let desde = lista::desde(Some(arriba), total, entran as u16);
    let visibles = &otros[desde..desde + entran];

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
    let x = x_del_nombre + NOMBRE + (area.width - marco::ANCHO_MINIMO) / 2;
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
        let numero = format!(" {:<digitos$} ", tarjeta + 1);
        pon(buffer, tira.x, y, &numero, fuerte.bg(GRAFITO));
        let nombre = nombre_corto(&principales.tarjeta.nombre, x - x_del_nombre - 1);
        pon(buffer, x_del_nombre, y, &nombre, fuerte);
        for (dato, y) in datos.iter().zip(y..) {
            let lugar = Rect::new(x, y, ancho_de_los_datos, 1);
            let color = dato.sensor.map_or(CIEGO, |s| familia(s.tipo).vivo);
            principales.fila(buffer, lugar, dato, columna, color);
        }
        y += renglones as u16;
    }
    if entran < total {
        let despues = total - desde - entran;
        let lados = [("↑", desde), ("↓", despues)];
        let textos = lados.iter().filter(|(_, cuantos)| *cuantos > 0);
        let textos: Vec<_> = textos.map(|(m, n)| format!("{m} {n} más")).collect();
        let apoyo = Style::new().fg(TINTA_APOYO);
        pon(buffer, area.x + 2, y, &textos.join("   "), apoyo);
    }
}

/// Los primeros. Si va uno solo y no tiene Lectura, la Carga.
fn datos<'a>(principales: &Principales<'a>, cuantos: usize) -> Vec<Renglon<'a>> {
    let mut datos = principales.datos();
    if cuantos == 1 {
        datos = Vec::from_iter(principales.principal_o_carga());
    }
    let datos = datos.into_iter().take(cuantos);
    let renglones = datos.map(|dato| {
        let rotulo = dato.rotulo(principales.tarjeta.clase);
        dato.renglon(principales, rotulo)
    });
    renglones.collect()
}

/// Las teclas que ahora hacen algo.
pub fn ayudas(tarjetas: usize) -> Vec<Ayuda> {
    let numeros = marco::numeros(tarjetas);
    let (hay, varios) = (tarjetas > 0, tarjetas > 1);
    marco::ayudas(&[
        (varios, &numeros, "subir", 0),
        (varios, "↑↓", "otro", 0),
        (hay, "Enter", "agrandar", 0),
        (true, "/", "Sensores", 0),
        (true, "r", "Mín/Máx", 2),
        (true, "g", "caracteres", 3),
        (true, "q", "salir", 1),
        marco::AYUDA,
    ])
}
