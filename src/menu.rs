//! El menú para sumar un Componente al tablero, con todos los que tienen tarjeta.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::colores::{CHAPA, CIEGO, GRAFITO, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO};
use crate::lienzo::{ancho, pon, pon_a_la_derecha};
use crate::tarjetas::{Tarjetas, nombre_corto};

const ANCHO: u16 = 56;

/// Está abierto mientras existe.
pub struct Menu {
    /// La posición de la tarjeta elegida.
    pub elegida: usize,
}

impl Menu {
    /// Pasa a la de arriba o a la de abajo, dando la vuelta.
    pub fn mover(&mut self, abajo: bool, cantidad: usize) {
        let paso = if abajo { 1 } else { cantidad - 1 };
        self.elegida = (self.elegida + paso) % cantidad;
    }

    /// En el centro de `zona`, tapando los paneles.
    pub fn dibujar(
        &self,
        buffer: &mut Buffer,
        zona: Rect,
        tarjetas: &Tarjetas,
        en_el_tablero: impl Fn(usize) -> bool,
    ) {
        let cantidad = tarjetas.cantidad();
        let caben = cantidad.min(usize::from(zona.height.saturating_sub(2)));
        let (columnas, alto) = (ANCHO.min(zona.width), caben as u16 + 2);
        if caben == 0 || columnas < ANCHO {
            return;
        }
        let caja = Rect {
            x: zona.x + (zona.width - columnas) / 2,
            y: zona.y + (zona.height - alto) / 2,
            width: columnas,
            height: alto,
        };
        marco(buffer, caja);
        let chapa = Style::new().bg(CHAPA);
        let titulo = chapa.fg(TINTA_FRIA).bold();
        pon(buffer, caja.x + 2, caja.y, " Sumar un Componente ", titulo);
        let fin = caja.right() - 2;
        let mando = chapa.fg(TINTA_MANDO);
        pon_a_la_derecha(buffer, fin, caja.y, " Esc cierra ", mando);
        if caben < cantidad {
            let texto = format!(" {} de {cantidad} ", self.elegida + 1);
            pon_a_la_derecha(buffer, fin, caja.bottom() - 1, &texto, mando);
        }

        // La elegida siempre está a la vista.
        let desde = (self.elegida + 1).saturating_sub(caben);
        for (posicion, y) in (desde..desde + caben).zip(caja.y + 1..) {
            let elegida = posicion == self.elegida;
            let esta = en_el_tablero(posicion);
            let (marca, estilo) = match (elegida, esta) {
                (true, _) => ("►", Style::new().fg(GRAFITO).bg(TINTA_APOYO).bold()),
                (false, true) => (" ", Style::new().fg(CIEGO).bg(GRAFITO)),
                (false, false) => (" ", Style::new().fg(TINTA_FRIA).bg(GRAFITO)),
            };
            let tarjeta = tarjetas.tarjeta(posicion);
            let estado = match (esta, tarjeta.presente) {
                (true, _) => "en el tablero",
                (false, false) => "no está",
                (false, true) => tarjeta.clase.nombre(),
            };
            let x = caja.x + 1;
            let vacio = " ".repeat(usize::from(columnas) - 2);
            pon(buffer, x, y, &vacio, estilo);
            let digitos = ancho(&cantidad.to_string()).into();
            let numero = format!("{marca} {:>digitos$} ", posicion + 1);
            let x = pon(buffer, x, y, &numero, estilo);
            let fin = fin - ancho(estado);
            let nombre = nombre_corto(&tarjeta.nombre, fin - x - 1);
            pon(buffer, x, y, &nombre, estilo);
            pon(buffer, fin, y, estado, estilo);
        }
    }
}

/// De línea doble, para que no se confunda con las vigas de los paneles.
fn marco(buffer: &mut Buffer, caja: Rect) {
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
