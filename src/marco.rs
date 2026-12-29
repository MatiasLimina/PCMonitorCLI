//! Lo que comparten las tres vistas: dónde va cada cosa, las teclas de
//! abajo y el título de un panel.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::colores::{CHAPA, GRAFITO, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO};
use crate::lienzo::{acortar, ancho, pon, pon_a_la_derecha};
use crate::tarjetas::Tarjetas;

/// Desde este tamaño entra la disposición completa, con las tarjetas al pie.
pub const ANCHO_COMPLETO: u16 = 120;
pub const ALTO_COMPLETO: u16 = 34;

/// Desde este entra la de ventana chica. Con menos, solo un mensaje.
pub const ANCHO_MINIMO: u16 = 80;
pub const ALTO_MINIMO: u16 = 24;
/// Con menos alto, las tarjetas de una ventana chica le dejan su renglón a la vista.
const ALTO_CON_TARJETAS: u16 = 15;

pub fn es_completa(ventana: Rect) -> bool {
    ventana.width >= ANCHO_COMPLETO && ventana.height >= ALTO_COMPLETO
}

/// Si en ese lugar se llega a distinguir un panel.
pub fn se_distingue(zona: Rect) -> bool {
    zona.width >= 36 && zona.height >= 5
}

/// Cómo se reparte la pantalla debajo de la cabecera y las Limitaciones.
pub struct Marco {
    /// Si la ventana tiene lugar para la disposición completa.
    pub completo: bool,
    /// Lo que queda para la vista.
    pub zona: Rect,
    /// Para las tarjetas: un renglón si la ventana es chica. Con muchas Limitaciones puede
    /// no quedar lugar.
    pub pie: Option<Rect>,
    /// Para las teclas, si queda lugar.
    renglon: Option<Rect>,
}

impl Marco {
    pub fn new(ventana: Rect, area: Rect, tarjetas: &Tarjetas) -> Self {
        let completo = es_completa(ventana);
        let alto = if completo { tarjetas.alto() } else { 0 };
        let zona = Rect {
            height: area.height.saturating_sub(1 + alto),
            ..area
        };
        let pie = Rect {
            y: zona.bottom(),
            height: alto,
            ..area
        };
        let renglon = Rect {
            y: area.bottom().saturating_sub(1),
            height: 1,
            ..area
        };
        Self {
            completo,
            zona,
            pie: (completo && area.height > alto).then_some(pie),
            renglon: (area.height > 1).then_some(renglon),
        }
    }

    /// En una ventana chica, deja un renglón al pie para las tarjetas.
    pub fn con_tarjetas(mut self) -> Self {
        if !self.completo && self.zona.height >= ALTO_CON_TARJETAS {
            self.zona.height -= 1;
            self.pie = Some(Rect {
                y: self.zona.bottom(),
                height: 1,
                ..self.zona
            });
        }
        self
    }

    /// Las teclas que ahora hacen algo.
    pub fn barra(&self, buffer: &mut Buffer, mut ayudas: Vec<Ayuda>) {
        let Some(area) = self.renglon else {
            return;
        };
        let vacio = " ".repeat(area.width.into());
        pon(buffer, area.x, area.y, &vacio, Style::reset().bg(GRAFITO));
        // Si no entran todas, salen primero las más prescindibles.
        while ayudas.iter().map(Ayuda::ancho).sum::<u16>() > area.width
            && let Some(sale) = ayudas.iter().map(|a| a.prescindible).max()
            && sale > 0
        {
            ayudas.retain(|ayuda| ayuda.prescindible != sale);
        }

        let y = area.y;
        let mut x = area.x + 1;
        for ayuda in ayudas {
            // Después de la última no hace falta la separación.
            if x + ayuda.ancho() - 2 > area.right() {
                return;
            }
            let placa = Style::new().fg(TINTA_MANDO).bg(CHAPA).bold();
            x = pon(buffer, x, y, &format!(" {} ", ayuda.tecla), placa);
            let apoyo = Style::new().fg(TINTA_APOYO);
            x = pon(buffer, x + 1, y, ayuda.hace, apoyo) + 2;
        }
    }
}

/// Una tecla de la barra de abajo.
pub struct Ayuda {
    tecla: String,
    hace: &'static str,
    /// Con 0 no se saca nunca. El número más alto sale primero.
    prescindible: u8,
}

impl Ayuda {
    /// Con los bordes de la placa y la separación que le sigue.
    fn ancho(&self) -> u16 {
        ancho(&self.tecla) + ancho(self.hace) + 5
    }
}

/// Si va, la tecla, qué hace y qué tan prescindible es.
pub type Opcion<'a> = (bool, &'a str, &'static str, u8);

/// Va en la barra de todas las vistas y no sale nunca: ahí se descubren las que no entran.
/// Falta solo donde `?` no la abre: al escribir el filtro y en el menú para sumar.
pub const AYUDA: Opcion<'static> = (true, "?", "ayuda", 0);

/// Las que van.
pub fn ayudas(todas: &[Opcion]) -> Vec<Ayuda> {
    let visibles = todas.iter().filter(|(va, ..)| *va);
    let ayudas = visibles.map(|&(_, tecla, hace, prescindible)| Ayuda {
        tecla: tecla.into(),
        hace,
        prescindible,
    });
    ayudas.collect()
}

/// Las teclas de número que tienen tarjeta.
pub fn numeros(tarjetas: usize) -> String {
    match tarjetas {
        0 | 1 => tarjetas.to_string(),
        _ => format!("1-{}", tarjetas.min(9)),
    }
}

/// El de un instrumento, grabado en la viga.
pub fn titulo_simple(buffer: &mut Buffer, lugar: Rect, texto: &str) {
    let texto = format!(" {} ", acortar(texto, lugar.width.saturating_sub(6)));
    let estilo = Style::new().fg(TINTA_FRIA).bg(CHAPA).bold();
    pon(buffer, lugar.x + 2, lugar.y, &texto, estilo);
}

/// Va grabado en la viga. El del foco lleva `►` y los colores invertidos. A la derecha va
/// la primera de las `notas` que entre.
pub fn titulo(buffer: &mut Buffer, lugar: Rect, texto: &str, notas: &[&str], enfocado: bool) {
    let nombre = acortar(texto, lugar.width.saturating_sub(6));
    let (marca, estilo) = if enfocado {
        ("►", Style::new().fg(GRAFITO).bg(TINTA_APOYO))
    } else {
        (" ", Style::new().fg(TINTA_FRIA).bg(CHAPA))
    };
    let texto = format!("{marca}{nombre} ");
    let fin = pon(buffer, lugar.x + 2, lugar.y, &texto, estilo.bold());
    let mut notas = notas.iter().map(|nota| format!(" {nota} "));
    if let Some(nota) = notas.find(|nota| fin + ancho(nota) + 3 < lugar.right()) {
        let estilo = Style::new().fg(TINTA_APOYO).bg(CHAPA);
        pon_a_la_derecha(buffer, lugar.right() - 2, lugar.y, &nota, estilo);
    }
}
