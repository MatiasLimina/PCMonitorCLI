//! La ayuda de la tecla `?`: todas las teclas y qué dicen los colores.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget, Wrap};

use crate::colores::{
    CHAPA, CIEGO, FOSFORO_VIVO, GRAFITO, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO, familia,
};
use crate::fuente::TipoDeSensor;
use crate::lienzo::{acortar, ancho, marco_doble, pon, pon_a_la_derecha};
use crate::marco::{ANCHO_MINIMO, Marco, ayudas, entra_todo};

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

const TITULO: &str = " Teclas ";
const EXPLICACION: &str = "El color dice qué mide un Sensor. Nunca indica peligro.";
const DE_CALOR: &str = "Temperatura, Carga y Consumo";
const FRIOS: &str = "los demás Tipos de sensor";
const AMARILLO: &str = "la cifra elegida y las Limitaciones";

/// Desde qué renglón se ve, si no entra entera.
#[derive(Default)]
pub struct Abierta {
    desde: u16,
    /// Cuántos entraron en el último dibujo.
    pagina: u16,
}

impl Abierta {
    /// Las teclas que la recorren. Ignora las demás.
    pub fn tecla(&mut self, tecla: KeyCode) {
        self.desde = match tecla {
            KeyCode::Up => self.desde.saturating_sub(1),
            KeyCode::Down => self.desde.saturating_add(1),
            KeyCode::PageUp => self.desde.saturating_sub(self.pagina),
            KeyCode::PageDown => self.desde.saturating_add(self.pagina),
            KeyCode::Home => 0,
            // Al dibujar se corrige.
            KeyCode::End => u16::MAX,
            _ => return,
        };
    }

    /// `arriba` es la fila que sigue a la cabecera.
    pub fn dibujar(&mut self, buffer: &mut Buffer, arriba: u16, cuerpo: Rect, marco: &Marco) {
        let ventana = buffer.area;
        if entra_todo(ventana) {
            self.desde = 0;
            entera(buffer, cuerpo, marco);
            return;
        }
        let mut lugar = Rect {
            y: arriba,
            height: marco.zona.bottom().saturating_sub(arriba),
            ..ventana
        };
        marco.barra(
            buffer,
            ayudas(&[
                (true, "↑↓", "recorrer", 0),
                (true, "Esc", "cerrar", 0),
                (true, "g", "caracteres", 1),
                (true, "q", "salir", 0),
            ]),
        );
        let vacio = " ".repeat(lugar.width.into());
        for y in lugar.y..lugar.bottom() {
            pon(buffer, lugar.x, y, &vacio, Style::reset().bg(GRAFITO));
        }
        let titulo = Rect { height: 1, ..lugar };
        let con_titulo = lugar.height > 1;
        if con_titulo {
            lugar.y += 1;
            lugar.height -= 1;
        }
        let texto = Paragraph::new(renglones()).wrap(Wrap { trim: true });
        let total = texto.line_count(lugar.width) as u16;
        let tope = total.saturating_sub(lugar.height);
        self.desde = self.desde.min(tope);
        self.pagina = lugar.height;
        texto.scroll((self.desde, 0)).render(lugar, buffer);
        if con_titulo {
            let chapa = Style::new().fg(TINTA_FRIA).bg(CHAPA).bold();
            buffer.set_style(titulo, chapa);
            let lados = [("↑", self.desde), ("↓", tope - self.desde)];
            let faltan = lados.iter().filter(|(_, cuantos)| *cuantos > 0);
            let faltan: Vec<_> = faltan.map(|(m, n)| format!("{m} {n}")).collect();
            let faltan = faltan.join("  ");
            let mando = chapa.fg(TINTA_MANDO);
            // Si no entran los dos, el que sale es el título.
            if ancho(TITULO) + ancho(&faltan) < titulo.width || faltan.is_empty() {
                pon(
                    buffer,
                    titulo.x,
                    titulo.y,
                    &acortar(TITULO, titulo.width),
                    chapa,
                );
            }
            if ancho(&faltan) < titulo.width {
                pon_a_la_derecha(buffer, titulo.right() - 1, titulo.y, &faltan, mando);
            }
        }
    }
}

/// Lo mismo que se ve entera, en una sola columna.
fn renglones() -> Vec<Line<'static>> {
    let mando = Style::new().fg(TINTA_MANDO).bold();
    let apoyo = Style::new().fg(TINTA_APOYO);
    let mut renglones = Vec::new();
    for (titulo, teclas) in IZQUIERDA.iter().chain(DERECHA) {
        renglones.push(Line::styled(*titulo, Style::new().fg(CIEGO)));
        renglones.extend(teclas.iter().map(|(tecla, hace)| {
            let columna = usize::from(TECLA);
            Line::from(vec![
                Span::styled(format!("{tecla:<columna$}"), mando),
                Span::styled(*hace, apoyo),
            ])
        }));
        renglones.push(Line::default());
    }
    renglones.push(Line::styled(EXPLICACION, Style::new().fg(TINTA_FRIA)));
    let colores = [
        (familia(TipoDeSensor::Temperatura).vivo, "█ ámbar", DE_CALOR),
        (familia(TipoDeSensor::Ventilador).vivo, "█ cian", FRIOS),
        (FOSFORO_VIVO, "█ amarillo", AMARILLO),
    ];
    renglones.extend(colores.map(|(color, nombre, que_es)| {
        let nombre = Span::styled(nombre, Style::new().fg(color).bold());
        Line::from(vec![nombre, Span::styled(format!("  {que_es}"), apoyo)])
    }));
    renglones
}

/// En el centro de `cuerpo`. Si no entra, tapa también las Limitaciones, que vuelven al
/// cerrarla.
fn entera(buffer: &mut Buffer, cuerpo: Rect, marco: &Marco) {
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
    pon(buffer, caja.x + 2, caja.y, TITULO, titulo);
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
    pon(buffer, x, y, EXPLICACION, Style::new().fg(TINTA_FRIA));
    let calor = familia(TipoDeSensor::Temperatura).vivo;
    let frio = familia(TipoDeSensor::Ventilador).vivo;
    let muestra = |buffer: &mut Buffer, (x, y), color, nombre, que_es| {
        let x = pon(buffer, x, y, nombre, Style::new().fg(color).bold());
        pon(buffer, x + 2, y, que_es, Style::new().fg(TINTA_APOYO))
    };
    let fin = muestra(buffer, (x, y + 1), calor, "█ ámbar", DE_CALOR);
    muestra(buffer, (fin + 3, y + 1), frio, "█ cian", FRIOS);
    muestra(buffer, (x, y + 2), FOSFORO_VIVO, "█ amarillo", AMARILLO);
}
