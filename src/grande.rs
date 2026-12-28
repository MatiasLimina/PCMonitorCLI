//! Vista En grande: un Componente ocupa la pantalla, con su cifra y el historial.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::acumulado::Acumulado;
use crate::colores::{CIEGO, FOSFORO_VIVO, TINTA_APOYO, TINTA_FRIA, familia};
use crate::fuente::{Instantanea, Papel, Sensor};
use crate::historial;
use crate::lienzo::{
    SIN_VALOR, Talla, aclarar_borde, acortar, ancho, cifras, pon, pon_a_la_derecha, vigas,
};
use crate::marco::{self, Ayuda, Marco, titulo};
use crate::principales::{Dato, Principales, con_articulo, en_la_cifra, sin_sensor};
use crate::tarjetas::Tarjetas;

#[derive(Default)]
pub struct Grande {
    /// La posición de la tarjeta de ese Componente.
    pub tarjeta: usize,
}

impl Grande {
    /// Pasa a otro Componente, dando la vuelta.
    pub fn tecla(&mut self, tecla: KeyCode, tarjetas: &Tarjetas) {
        let cantidad = tarjetas.cantidad();
        match tecla {
            KeyCode::Tab | KeyCode::Right => self.tarjeta = (self.tarjeta + 1) % cantidad,
            KeyCode::BackTab | KeyCode::Left => {
                self.tarjeta = (self.tarjeta + cantidad - 1) % cantidad;
            }
            KeyCode::Char(numero @ '1'..='9') => {
                self.tarjeta = tarjetas.con_numero(numero).unwrap_or(self.tarjeta);
            }
            _ => {}
        }
    }

    /// `en_el_tablero` dice, por posición, qué tarjetas tienen un panel.
    pub fn dibujar(
        &self,
        frame: &mut Frame,
        area: Rect,
        tarjetas: &Tarjetas,
        instantanea: &Instantanea,
        acumulado: &Acumulado,
        en_el_tablero: impl Fn(usize) -> bool,
    ) {
        let marco = Marco::new(frame.area(), area, tarjetas);
        let buffer = frame.buffer_mut();
        marco.barra(buffer, ayudas(tarjetas.cantidad()));
        if let Some(pie) = marco.pie {
            let estado = |tarjeta| -> &[_] {
                if tarjeta == self.tarjeta {
                    &["en grande"]
                } else if en_el_tablero(tarjeta) {
                    &["espera en el tablero", "en el tablero"]
                } else {
                    &["fuera del tablero", "fuera"]
                }
            };
            let enfocada = Some(self.tarjeta);
            tarjetas.dibujar(buffer, pie, enfocada, estado, instantanea, acumulado);
        }
        let zona = marco.zona;
        if !marco::se_distingue(zona) {
            let aviso = "Falta lugar: agrandá la ventana";
            pon(buffer, zona.x, zona.y, aviso, Style::new().fg(TINTA_FRIA));
            return;
        }
        let tarjeta = tarjetas.tarjeta(self.tarjeta);
        vigas(buffer, &[zona]);
        aclarar_borde(buffer, zona, TINTA_APOYO);
        titulo(buffer, zona, self.tarjeta + 1, tarjeta, true);
        let principales = Principales {
            tarjeta,
            instantanea,
            acumulado,
        };
        dibujar_cifra(buffer, zona, &principales);
    }
}

fn ayudas(tarjetas: usize) -> Vec<Ayuda> {
    let numeros = marco::numeros(tarjetas);
    let varias = tarjetas > 1;
    marco::ayudas(&[
        (varias, &numeros, "Componente", 0),
        (varias, "Tab", "siguiente", 0),
        (true, "/", "Sensores", 1),
        (true, "r", "Mín/Máx", 2),
        (true, "q", "salir", 3),
        (true, "Esc", "volver al tablero", 0),
    ])
}

/// La cifra gigante, con qué mide arriba y el historial abajo.
fn dibujar_cifra(buffer: &mut Buffer, lugar: Rect, principales: &Principales) {
    let margen = if lugar.width >= 120 { 4 } else { 2 };
    // Con alto de sobra, un renglón de aire en cada borde.
    let aire = u16::from(lugar.height >= 22);
    let area = Rect {
        x: lugar.x + 1 + margen,
        y: lugar.y + 1 + aire,
        width: lugar.width - 2 - 2 * margen,
        height: lugar.height - 2 - 2 * aire,
    };
    let datos = principales.datos();
    let Some(principal) = datos.first() else {
        return;
    };
    let viva = en_la_cifra(&datos);
    let dato = viva.map_or(principal, |(lugar, ..)| &datos[lugar]);
    rotulo(buffer, area, *dato);
    let mut y = area.y + 1;
    if dato.papel != principal.papel {
        let aviso = aviso_de_reemplazo(principales, principal.papel, dato.papel, area.width);
        pon(buffer, area.x, y, &aviso, Style::new().fg(TINTA_FRIA));
        y += 1;
    }
    y += aire;

    let Some((_, sensor, lectura)) = viva else {
        let motivo = if principales.tarjeta.presente {
            principales.motivo(principal.papel)
        } else {
            "Este Componente no está"
        };
        let texto = acortar(&format!("{SIN_VALOR}  {motivo}"), area.width);
        pon(buffer, area.x, y, &texto, Style::new().fg(TINTA_FRIA));
        if let Some(sensor) = principal.sensor {
            let abajo = hasta_el_fondo(area, y + 2);
            historial::dibujar(buffer, abajo, sensor, principales.acumulado);
        }
        return;
    };

    let resto = hasta_el_fondo(area, y);
    let alto = cifra(buffer, resto, lugar.height, principales, sensor, lectura);
    let separacion = u16::from(lugar.height >= 20);
    let abajo = hasta_el_fondo(area, y + alto + separacion);
    // La línea ya dice el Mín y el Máx. Si no entra, quedan en la regla.
    if !historial::dibujar(buffer, abajo, sensor, principales.acumulado) && abajo.height > 0 {
        let regla = Rect { height: 1, ..abajo };
        principales.regla_larga(buffer, regla, sensor, lectura, FOSFORO_VIVO);
    }
}

/// Lo que queda de `area` desde esa fila.
fn hasta_el_fondo(area: Rect, y: u16) -> Rect {
    Rect {
        y,
        height: area.bottom().saturating_sub(y),
        ..area
    }
}

/// Qué mide la cifra: el Tipo de sensor y el nombre.
fn rotulo(buffer: &mut Buffer, area: Rect, dato: Dato) {
    let Some(sensor) = dato.sensor else {
        let nombre = acortar(sin_sensor(dato.papel), area.width);
        pon(buffer, area.x, area.y, &nombre, Style::new().fg(TINTA_FRIA));
        return;
    };
    let tipo = Style::new().fg(familia(sensor.tipo).vivo);
    let x = pon(buffer, area.x, area.y, sensor.tipo.nombre(), tipo) + 2;
    let nombre = acortar(&sensor.nombre, area.right().saturating_sub(x));
    let x = pon(
        buffer,
        x,
        area.y,
        &nombre,
        Style::new().fg(TINTA_FRIA).bold(),
    );
    let nota = "lo mide el Super I/O";
    if dato.papel == Papel::VentiladorDeCpu && x + 2 + ancho(nota) <= area.right() {
        let ciego = Style::new().fg(CIEGO);
        pon_a_la_derecha(buffer, area.right(), area.y, nota, ciego);
    }
}

/// Qué dato falta y cuál está en su lugar. Lo más completo que entre.
fn aviso_de_reemplazo(
    principales: &Principales,
    falta: Papel,
    esta: Papel,
    columnas: u16,
) -> String {
    let motivo = principales.motivo(falta);
    let (falta, esta) = (con_articulo(falta), con_articulo(esta));
    let completo = format!("Falta {falta} ({motivo}): mientras tanto, la cifra muestra {esta}");
    let corto = format!("Falta {falta} ({motivo})");
    if ancho(&completo) <= columnas {
        completo
    } else {
        acortar(&corto, columnas)
    }
}

/// La Lectura en la talla más grande que entre. Devuelve las filas que ocupa.
fn cifra(
    buffer: &mut Buffer,
    area: Rect,
    alto_del_panel: u16,
    principales: &Principales,
    sensor: &Sensor,
    lectura: f64,
) -> u16 {
    let numero = sensor.tipo.numero(lectura);
    let unidad = sensor.tipo.unidad();
    let cambio = principales.cambio(sensor);
    // Al lado van la unidad y el cambio.
    let entra = |talla: &Talla| {
        principales.ancho_reservado(sensor, lectura, *talla) + 10 <= area.width
            && talla.alto() <= area.height
    };
    // Las grandes, solo si dejan más de la mitad del alto para el historial.
    let grandes = [Talla::GIGANTE, Talla::GRANDE, Talla::MEDIANA].into_iter();
    let mut comodas = grandes.filter(|talla| talla.alto() * 9 <= alto_del_panel * 4);
    let talla = comodas.find(entra).or(Some(Talla::CHICA).filter(entra));
    let Some(talla) = talla else {
        let marca = cambio.map_or("", |(marca, _)| marca);
        let texto = acortar(&format!("{numero} {unidad} {marca}"), area.width);
        let estilo = Style::new().fg(FOSFORO_VIVO).bold();
        pon(buffer, area.x, area.y, &texto, estilo);
        return 1;
    };

    let x = cifras(buffer, area.x, area.y, &numero, talla, FOSFORO_VIVO) + 2;
    let abajo = area.y + talla.alto() - 1;
    let fuerte = Style::new().fg(TINTA_FRIA).bold();
    pon(buffer, x, area.y, unidad, fuerte);
    let Some((marca, cuanto)) = cambio else {
        return talla.alto();
    };
    let texto = format!("{marca} {cuanto}");
    let texto = if x + ancho(&texto) <= area.right() {
        &texto
    } else {
        marca
    };
    pon(buffer, x, abajo, texto, fuerte);
    let palabra = match marca {
        "↑" => "subió",
        "↓" => "bajó",
        _ => "",
    };
    if talla.alto() >= Talla::GRANDE.alto() {
        let apoyo = Style::new().fg(TINTA_APOYO);
        pon(buffer, x, abajo - 1, palabra, apoyo);
    }
    talla.alto()
}
