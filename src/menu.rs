//! El menú para sumar un Componente al tablero, con todos los que tienen tarjeta.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::colores::{CHAPA, CIEGO, GRAFITO, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO};
use crate::lienzo::{ancho, marco_doble, pon, pon_a_la_derecha};
use crate::tarjetas::{Tarjetas, nombre_corto};

const ANCHO: u16 = 56;
/// Con menos no entra el título.
const ANCHO_CON_RECUADRO: u16 = 25;
/// Lo que tiene que quedar para el nombre si va el estado al lado.
const NOMBRE: u16 = 14;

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

    /// En el centro de `zona`, tapando los paneles. Si no entra el recuadro, la ocupa entera.
    pub fn dibujar(
        &self,
        buffer: &mut Buffer,
        zona: Rect,
        tarjetas: &Tarjetas,
        en_el_tablero: impl Fn(usize) -> bool,
    ) {
        let cantidad = tarjetas.cantidad();
        let con_recuadro = zona.width >= ANCHO_CON_RECUADRO && zona.height > 2;
        let adentro = if con_recuadro {
            let columnas = ANCHO.min(zona.width);
            let renglones = cantidad.min(usize::from(zona.height - 2)) as u16;
            let caja = Rect {
                x: zona.x + (zona.width - columnas) / 2,
                y: zona.y + (zona.height - renglones - 2) / 2,
                width: columnas,
                height: renglones + 2,
            };
            self.recuadro(buffer, caja, cantidad);
            Rect::new(caja.x + 1, caja.y + 1, columnas - 2, renglones)
        } else {
            for fila in zona.rows() {
                let vacio = " ".repeat(fila.width.into());
                pon(buffer, fila.x, fila.y, &vacio, Style::reset().bg(GRAFITO));
            }
            zona
        };
        let caben = cantidad.min(adentro.height.into());

        // La elegida siempre está a la vista.
        let desde = (self.elegida + 1).saturating_sub(caben);
        for (posicion, y) in (desde..desde + caben).zip(adentro.y..) {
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
            let vacio = " ".repeat(adentro.width.into());
            pon(buffer, adentro.x, y, &vacio, estilo);
            let digitos = ancho(&cantidad.to_string()).into();
            let numero = format!("{marca} {:>digitos$} ", posicion + 1);
            let x = pon(buffer, adentro.x, y, &numero, estilo);
            let mut fin = adentro.right();
            if x + NOMBRE + ancho(estado) + 2 <= fin {
                fin -= ancho(estado) + 1;
                pon(buffer, fin, y, estado, estilo);
                fin -= 1;
            }
            let nombre = nombre_corto(&tarjeta.nombre, fin.saturating_sub(x));
            pon(buffer, x, y, &nombre, estilo);
        }
    }

    fn recuadro(&self, buffer: &mut Buffer, caja: Rect, cantidad: usize) {
        marco_doble(buffer, caja);
        let chapa = Style::new().bg(CHAPA);
        let titulo = chapa.fg(TINTA_FRIA).bold();
        let fin_del_titulo = pon(buffer, caja.x + 2, caja.y, " Sumar un Componente ", titulo);
        let fin = caja.right() - 2;
        let mando = chapa.fg(TINTA_MANDO);
        let cerrar = " Esc cierra ";
        if fin_del_titulo + ancho(cerrar) < fin {
            pon_a_la_derecha(buffer, fin, caja.y, cerrar, mando);
        }
        if usize::from(caja.height - 2) < cantidad {
            let texto = format!(" {} de {cantidad} ", self.elegida + 1);
            pon_a_la_derecha(buffer, fin, caja.bottom() - 1, &texto, mando);
        }
    }
}
