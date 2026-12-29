//! Lo básico para dibujar celda por celda: textos, vigas y cifras de bloques.

use std::collections::BTreeMap;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::Span;

use crate::caracteres::Nivel;
use crate::colores::{CHAPA, CIAN_VIGA, TINTA_APOYO, es_claro};

/// Lo que se muestra donde no hay Lectura, para distinguirlo de un cero.
pub const SIN_VALOR: &str = "—";

/// Escribe y devuelve la columna que sigue. Lo que no entra en la pantalla se pierde.
pub fn pon(buffer: &mut Buffer, x: u16, y: u16, texto: &str, estilo: Style) -> u16 {
    if !buffer.area.contains((x, y).into()) {
        return x;
    }
    buffer.set_stringn(x, y, texto, usize::MAX, estilo).0
}

/// Como `pon`, pero termina justo antes de `fin`.
pub fn pon_a_la_derecha(buffer: &mut Buffer, fin: u16, y: u16, texto: &str, estilo: Style) {
    pon(buffer, fin.saturating_sub(ancho(texto)), y, texto, estilo);
}

/// Cuántas columnas ocupa.
pub fn ancho(texto: &str) -> u16 {
    Span::raw(texto).width() as u16
}

/// El texto, con "…" al final si no entra en `columnas`.
pub fn acortar(texto: &str, columnas: u16) -> String {
    if ancho(texto) <= columnas {
        return texto.into();
    }
    let mut corto = String::new();
    for letra in texto.chars() {
        corto.push(letra);
        if ancho(&corto) >= columnas {
            corto.pop();
            break;
        }
    }
    if columnas > 0 {
        corto.push('…');
    }
    corto
}

const ARRIBA: u8 = 1;
const DERECHA: u8 = 2;
const ABAJO: u8 = 4;
const IZQUIERDA: u8 = 8;

/// El carácter para cada combinación de brazos.
const VIGAS: [&str; 16] = [
    " ", "╹", "╺", "┗", "╻", "┃", "┏", "┣", "╸", "┛", "━", "┻", "┓", "┫", "┳", "╋",
];

/// Dibuja los bordes. Los rectángulos que comparten uno se unen en las juntas.
pub fn vigas(buffer: &mut Buffer, rectangulos: &[Rect]) {
    let mut brazos = BTreeMap::<(u16, u16), u8>::new();
    let mut sumar = |x, y, brazo| *brazos.entry((x, y)).or_default() |= brazo;
    for r in rectangulos.iter().filter(|r| r.width > 1 && r.height > 1) {
        let (derecha, abajo) = (r.right() - 1, r.bottom() - 1);
        for x in r.x..derecha {
            for y in [r.y, abajo] {
                sumar(x, y, DERECHA);
                sumar(x + 1, y, IZQUIERDA);
            }
        }
        for y in r.y..abajo {
            for x in [r.x, derecha] {
                sumar(x, y, ABAJO);
                sumar(x, y + 1, ARRIBA);
            }
        }
    }
    let estilo = Style::new().fg(CIAN_VIGA).bg(CHAPA);
    for ((x, y), brazos) in brazos {
        pon(buffer, x, y, VIGAS[usize::from(brazos)], estilo);
    }
}

/// Cambia el color de un borde ya dibujado.
pub fn aclarar_borde(buffer: &mut Buffer, r: Rect, color: Color) {
    for celda in r.positions() {
        let en_el_borde = celda.x == r.x
            || celda.x + 1 == r.right()
            || celda.y == r.y
            || celda.y + 1 == r.bottom();
        if en_el_borde && let Some(celda) = buffer.cell_mut(celda) {
            celda.set_fg(color);
        }
    }
}

/// De línea doble, para que lo que tapa la vista no se confunda con las vigas de los paneles.
pub fn marco_doble(buffer: &mut Buffer, caja: Rect) {
    let estilo = Style::new().fg(TINTA_APOYO).bg(CHAPA);
    let (derecha, abajo) = (caja.right() - 1, caja.bottom() - 1);
    let linea = "═".repeat(usize::from(caja.width) - 2);
    pon(buffer, caja.x, caja.y, &format!("╔{linea}╗"), estilo);
    for y in caja.y + 1..abajo {
        pon(buffer, caja.x, y, "║", estilo);
        pon(buffer, derecha, y, "║", estilo);
    }
    pon(buffer, caja.x, abajo, &format!("╚{linea}╝"), estilo);
}

/// El tamaño de las cifras de bloques, en medias celdas de alto.
#[derive(Clone, Copy)]
pub struct Talla {
    ancho: u16,
    medias: u16,
    trazo: u16,
    /// Las columnas entre cifras.
    aire: u16,
}

impl Talla {
    pub const CHICA: Self = Self {
        ancho: 4,
        medias: 6,
        trazo: 1,
        aire: 1,
    };
    pub const MEDIANA: Self = Self {
        ancho: 6,
        medias: 10,
        trazo: 2,
        aire: 1,
    };
    pub const GRANDE: Self = Self {
        ancho: 10,
        medias: 16,
        trazo: 3,
        aire: 2,
    };
    pub const GIGANTE: Self = Self {
        ancho: 14,
        medias: 22,
        trazo: 4,
        aire: 2,
    };

    /// En filas de la terminal.
    pub fn alto(self) -> u16 {
        self.medias / 2
    }

    /// Lo que ocupa un número.
    pub fn ancho_de(self, numero: &str) -> u16 {
        let anchos = numero
            .chars()
            .map(|cifra| self.ancho_de_cifra(cifra) + self.aire);
        anchos.sum::<u16>().saturating_sub(self.aire)
    }

    fn ancho_de_cifra(self, cifra: char) -> u16 {
        if cifra == '.' { self.trazo } else { self.ancho }
    }

    /// Si esa media celda de la cifra va pintada.
    fn pintada(self, cifra: char, x: u16, y: u16) -> bool {
        let (ancho, alto, trazo) = (self.ancho, self.medias, self.trazo);
        let medio = (alto - trazo) / 2;
        if cifra == '.' {
            return y >= alto - trazo;
        }
        if cifra == '1' {
            let asta = (ancho - trazo) / 2;
            let margen = u16::from(ancho > 4);
            let bandera = u16::from(trazo > 1);
            return (asta..asta + trazo).contains(&x)
                || ((asta - trazo..asta).contains(&x) && (bandera..bandera + trazo).contains(&y))
                || (y >= alto - trazo && (margen..ancho - margen).contains(&x));
        }
        // Con un trazo grueso, las esquinas van cortadas.
        let borde_x = x.min(ancho - 1 - x);
        let borde_y = y.min(alto - 1 - y);
        let en_la_esquina = borde_x + borde_y + 1 < trazo;
        let cortada = if y < medio {
            !matches!(cifra, '4' | '-')
        } else {
            !matches!(cifra, '4' | '7' | '-')
        };
        if en_la_esquina && cortada {
            return false;
        }
        segmentos(cifra).chars().any(|segmento| match segmento {
            'a' => y < trazo,
            'b' => x >= ancho - trazo && y < medio + trazo,
            'c' => x >= ancho - trazo && y >= medio,
            'd' => y >= alto - trazo,
            'e' => x < trazo && y >= medio,
            'f' => x < trazo && y < medio + trazo,
            _ => (medio..medio + trazo).contains(&y),
        })
    }

    /// El carácter de esa celda en ASCII. No hay medias celdas: los trazos van de `#` y, en
    /// la talla chica, de `_` y `|`.
    fn en_ascii(self, cifra: char, x: u16, fila: u16) -> Option<&'static str> {
        let alto = self.alto();
        let hay = |segmento| segmentos(cifra).contains(segmento);
        if self.trazo == 1 {
            let (segmento, trazo) = match (x, fila) {
                (0, 2) if cifra == '.' => return Some("."),
                (1, 0) => ('a', "_"),
                (0, 1) => ('f', "|"),
                (1, 1) => ('g', "_"),
                (2, 1) => ('b', "|"),
                (0, 2) => ('e', "|"),
                (1, 2) => ('d', "_"),
                (2, 2) => ('c', "|"),
                _ => return None,
            };
            return hay(segmento).then_some(trazo);
        }
        let grueso = if self.trazo > 3 { 2 } else { 1 };
        let medio = (alto - grueso) / 2;
        let (izquierda, derecha) = (x < self.trazo, x >= self.ancho - self.trazo);
        let (arriba, abajo) = (fila < medio + grueso, fila >= medio);
        let pintada = (cifra == '.' && fila >= alto - grueso)
            || (hay('a') && fila < grueso)
            || (hay('b') && derecha && arriba)
            || (hay('c') && derecha && abajo)
            || (hay('d') && fila >= alto - grueso)
            || (hay('e') && izquierda && abajo)
            || (hay('f') && izquierda && arriba)
            || (hay('g') && arriba && abajo);
        pintada.then_some("#")
    }

    /// El carácter de esa celda, o `None` si no lleva nada.
    fn celda(self, nivel: Nivel, cifra: char, x: u16, fila: u16) -> Option<&'static str> {
        if nivel == Nivel::Ascii {
            return self.en_ascii(cifra, x, fila);
        }
        let [arriba, abajo] = [0, 1].map(|media| self.pintada(cifra, x, fila * 2 + media));
        match (arriba, abajo) {
            (true, true) => Some("█"),
            (true, false) => Some("▀"),
            (false, true) => Some("▄"),
            (false, false) => None,
        }
    }
}

/// Como en un visor de siete segmentos: `a` arriba y, girando a la derecha, hasta `f`.
/// `g` es el del medio.
fn segmentos(cifra: char) -> &'static str {
    match cifra {
        '0' => "abcdef",
        // Solo en ASCII: con bloques lleva bandera y base.
        '1' => "bc",
        '2' => "abged",
        '3' => "abgcd",
        '4' => "fgbc",
        '5' => "afgcd",
        '6' => "afgedc",
        '7' => "abc",
        '8' => "abcdefg",
        '9' => "abcdfg",
        '-' => "g",
        _ => "",
    }
}

/// Dibuja un número con bloques y devuelve la columna que sigue.
pub fn cifras(
    buffer: &mut Buffer,
    mut x: u16,
    y: u16,
    numero: &str,
    talla: Talla,
    color: Color,
    nivel: Nivel,
) -> u16 {
    let estilo = Style::new().fg(color);
    for cifra in numero.chars() {
        let ancho = talla.ancho_de_cifra(cifra);
        for fila in 0..talla.alto() {
            for columna in 0..ancho {
                if let Some(bloque) = talla.celda(nivel, cifra, columna, fila) {
                    pon(buffer, x + columna, y + fila, bloque, estilo);
                }
            }
        }
        x += ancho + talla.aire;
    }
    x.saturating_sub(talla.aire)
}

/// Pinta por separado la mitad de arriba y la de abajo de una celda. `None` deja ver el
/// fondo. En ASCII manda la de arriba, y el fondo no se pinta.
pub fn medias_celdas(
    buffer: &mut Buffer,
    x: u16,
    y: u16,
    arriba: Option<Color>,
    abajo: Option<Color>,
    nivel: Nivel,
) {
    if nivel == Nivel::Ascii {
        if let Some(color) = arriba.or(abajo).filter(|color| *color != CHAPA) {
            let trazo = if es_claro(color) { "#" } else { "+" };
            pon(buffer, x, y, trazo, Style::new().fg(color));
        }
        return;
    }
    let (bloque, estilo) = match (arriba, abajo) {
        (None, None) => return,
        (Some(uno), Some(otro)) if uno == otro => ("█", Style::new().fg(uno)),
        (Some(uno), Some(otro)) => ("▀", Style::new().fg(uno).bg(otro)),
        (Some(color), None) => ("▀", Style::new().fg(color)),
        (None, Some(color)) => ("▄", Style::new().fg(color)),
    };
    pon(buffer, x, y, bloque, estilo);
}
