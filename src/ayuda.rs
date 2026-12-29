//! La ayuda de la tecla `?`: todas las teclas y qué dicen los colores.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::colores::{
    CHAPA, CIEGO, FOSFORO_VIVO, GRAFITO, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO, familia,
};
use crate::fuente::TipoDeSensor;
use crate::lienzo::{marco_doble, pon, pon_a_la_derecha};
use crate::marco::{ANCHO_MINIMO, Marco, ayudas};

/// El título y cada tecla con lo que hace.
type Grupo = (&'static str, &'static [(&'static str, &'static str)]);

// En ASCII, `← →` se ve igual que `< >`, que es otra tecla: por eso aclara "flechas".
const IZQUIERDA: &[Grupo] = &[
    (
        "Tablero (se acomoda desde 120x34)",
        &[
            ("1 a 9", "traer, elegir o agrandar"),
            ("Tab flechas", "elegir un panel"),
            ("Enter", "ponerlo en grande"),
            ("< >", "moverlo; o Alt y flechas"),
            ("+ -", "cambiar su ancho"),
            ("n", "sumar un Componente"),
            ("d", "quitarlo"),
            ("u", "deshacer el último cambio"),
            ("R", "volver al acomodo inicial"),
            ("v", "frenar el ventilador"),
        ],
    ),
    (
        "En todas las vistas",
        &[
            ("/", "buscar entre los Sensores"),
            ("r", "borrar Mín/Máx/historial"),
            ("g", "cambiar los caracteres"),
            ("Esc", "volver o borrar el filtro"),
            ("q Ctrl+C", "salir"),
        ],
    ),
];
const DERECHA: &[Grupo] = &[
    (
        "En grande",
        &[
            ("1-9 Tab ← →", "otro Componente (flechas)"),
            ("s, flecha ↓", "abrir la lista de Sensores"),
            ("Enter", "en la lista, a la cifra"),
            ("0", "datos por defecto"),
            ("p", "fijar en su panel o soltar"),
            ("v", "frenar el ventilador"),
        ],
    ),
    (
        "Explorador",
        &[
            ("A-Z 0-9", "son texto en el filtro"),
            ("flechas ← →", "filtrar por Tipo de sensor"),
            ("1 a 9 Tab", "filtrar por Componente"),
            ("Enter", "a la lista; ahí, en grande"),
            ("p", "fijar en su panel o soltar"),
        ],
    ),
    (
        "Listas de Sensores, además de flechas",
        &[
            ("RePág AvPág", "pasar de página"),
            ("Inicio Fin", "ir al principio o al final"),
        ],
    ),
];

/// Lo que ocupa la columna de las teclas.
const TECLA: u16 = 12;
/// Dónde empieza la segunda columna.
const SEGUNDA: u16 = 38;
/// El alto de la explicación de los colores.
const ALTO_DE_LOS_COLORES: u16 = 3;

/// En el centro de `cuerpo`. Si no entra, tapa también las Limitaciones, que vuelven al
/// cerrarla.
pub fn dibujar(buffer: &mut Buffer, cuerpo: Rect, marco: &Marco) {
    let teclas = alto(IZQUIERDA).max(alto(DERECHA));
    let justo = teclas + ALTO_DE_LOS_COLORES + 2;
    let lugar = if cuerpo.height > justo {
        cuerpo
    } else {
        // Todo menos la cabecera.
        Rect::new(cuerpo.x, 1, cuerpo.width, cuerpo.bottom() - 1)
    };
    // Con un renglón de aire antes de los colores, si sobra y no tapa la barra.
    let aire = u16::from(lugar.height > justo + 1);
    let alto = justo + aire;
    let caja = Rect {
        x: lugar.x + (lugar.width - ANCHO_MINIMO) / 2,
        y: lugar.y + (lugar.height - alto) / 2,
        width: ANCHO_MINIMO,
        height: alto,
    };
    // En la ventana más baja la caja llega hasta la barra: queda vacía, no a medias.
    let con_barra = caja.bottom() < cuerpo.bottom();
    marco.barra(
        buffer,
        ayudas(&[
            (con_barra, "Esc", "cerrar", 0),
            (con_barra, "g", "caracteres", 0),
            (con_barra, "q", "salir", 0),
        ]),
    );
    // Saca también la negrita de lo que tapa.
    let vacio = " ".repeat(caja.width.into());
    for y in caja.y..caja.bottom() {
        pon(buffer, caja.x, y, &vacio, Style::reset().bg(GRAFITO));
    }
    marco_doble(buffer, caja);
    let chapa = Style::new().bg(CHAPA);
    let titulo = chapa.fg(TINTA_FRIA).bold();
    pon(buffer, caja.x + 2, caja.y, " Teclas ", titulo);
    let mando = chapa.fg(TINTA_MANDO);
    pon_a_la_derecha(buffer, caja.right() - 2, caja.y, " Esc o ? cierra ", mando);

    let (x, y) = (caja.x + 2, caja.y + 1);
    columna(buffer, x, y, IZQUIERDA);
    columna(buffer, x + SEGUNDA, y, DERECHA);
    colores(buffer, x, y + teclas + aire);
}

/// Con un renglón entre grupos.
fn alto(grupos: &[Grupo]) -> u16 {
    let renglones: usize = grupos.iter().map(|(_, teclas)| teclas.len() + 2).sum();
    renglones as u16 - 1
}

fn columna(buffer: &mut Buffer, x: u16, mut y: u16, grupos: &[Grupo]) {
    for (titulo, teclas) in grupos {
        pon(buffer, x, y, titulo, Style::new().fg(CIEGO));
        for (tecla, hace) in *teclas {
            y += 1;
            pon(buffer, x, y, tecla, Style::new().fg(TINTA_MANDO).bold());
            pon(buffer, x + TECLA, y, hace, Style::new().fg(TINTA_APOYO));
        }
        y += 2;
    }
}

fn colores(buffer: &mut Buffer, x: u16, y: u16) {
    let explicacion = "El color dice qué mide un Sensor. Nunca indica peligro.";
    pon(buffer, x, y, explicacion, Style::new().fg(TINTA_FRIA));
    let calor = familia(TipoDeSensor::Temperatura).vivo;
    let frio = familia(TipoDeSensor::Ventilador).vivo;
    let muestra = |buffer: &mut Buffer, (x, y), color, nombre, que_es| {
        let x = pon(buffer, x, y, nombre, Style::new().fg(color).bold());
        pon(buffer, x + 2, y, que_es, Style::new().fg(TINTA_APOYO))
    };
    let fin = muestra(
        buffer,
        (x, y + 1),
        calor,
        "█ ámbar",
        "Temperatura, Carga y Consumo",
    );
    let resto = "los demás Tipos de sensor";
    muestra(buffer, (fin + 3, y + 1), frio, "█ cian", resto);
    let amarillo = "la cifra elegida y las Limitaciones";
    muestra(buffer, (x, y + 2), FOSFORO_VIVO, "█ amarillo", amarillo);
}
