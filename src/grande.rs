//! Vista En grande: un Componente ocupa la pantalla, con su cifra y el historial.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::colores::{CIEGO, FOSFORO_VIVO, TINTA_APOYO, TINTA_FRIA, familia};
use crate::fuente::{Papel, Sensor};
use crate::historial;
use crate::instrumentos;
use crate::lienzo::{
    SIN_VALOR, Talla, aclarar_borde, acortar, ancho, cifras, pon, pon_a_la_derecha, vigas,
};
use crate::marco::{self, Ayuda, Marco, titulo, titulo_simple};
use crate::principales::{Contexto, Dato, Principales, con_articulo, papeles, sin_sensor};
use crate::tarjetas::Tarjetas;
use crate::ventilador::Rotor;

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
        contexto: Contexto,
        en_el_tablero: impl Fn(usize) -> bool,
        rotor: &mut Rotor,
    ) {
        let tarjetas = contexto.tarjetas;
        let marco = Marco::new(frame.area(), area, tarjetas);
        let buffer = frame.buffer_mut();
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
            tarjetas.dibujar(
                buffer,
                pie,
                enfocada,
                estado,
                contexto.instantanea,
                contexto.acumulado,
            );
        }
        let zona = marco.zona;
        if !marco::se_distingue(zona) {
            let aviso = "Falta lugar: agrandá la ventana";
            pon(buffer, zona.x, zona.y, aviso, Style::new().fg(TINTA_FRIA));
            marco.barra(buffer, ayudas(tarjetas.cantidad(), false));
            return;
        }
        let principales = contexto.principales(self.tarjeta);
        let en_la_cifra = principales.en_grande();
        let hay_lugar = marco.completo && zona.height >= instrumentos::ALTO_MINIMO;
        let instrumentos = match en_la_cifra {
            Some(dato) if hay_lugar => instrumentos::elegir(&principales, dato),
            _ => vec![],
        };
        let (izquierda, derecha) = partir(zona, !instrumentos.is_empty());
        let lugares = instrumentos::lugares(derecha, instrumentos.len());
        let bordes: Vec<_> = lugares.iter().copied().chain([izquierda]).collect();
        vigas(buffer, &bordes);
        aclarar_borde(buffer, izquierda, TINTA_APOYO);
        titulo(
            buffer,
            izquierda,
            self.tarjeta + 1,
            principales.tarjeta,
            true,
        );
        if let Some(dato) = en_la_cifra {
            let margen = if zona.width >= 120 { 4 } else { 2 };
            dibujar_cifra(buffer, izquierda, margen, &principales, dato);
        }
        for (instrumento, lugar) in instrumentos.iter().zip(lugares) {
            let texto = instrumento.titulo(lugar.width.saturating_sub(6));
            titulo_simple(buffer, lugar, texto);
            instrumento.dibujar(buffer, lugar, &principales, rotor);
        }
        let con_ventilador = rotor.se_puede_alternar();
        marco.barra(buffer, ayudas(tarjetas.cantidad(), con_ventilador));
    }
}

/// Separa la columna de los instrumentos de la de la cifra. Comparten el borde.
fn partir(zona: Rect, con_instrumentos: bool) -> (Rect, Rect) {
    let tercio = (f64::from(zona.width) * 0.34).round() as u16;
    let ancho = if con_instrumentos { tercio.max(37) } else { 1 };
    let izquierda = Rect {
        width: zona.width - ancho + 1,
        ..zona
    };
    let derecha = Rect {
        x: izquierda.right() - 1,
        width: ancho,
        ..zona
    };
    (izquierda, derecha)
}

fn ayudas(tarjetas: usize, con_ventilador: bool) -> Vec<Ayuda> {
    let numeros = marco::numeros(tarjetas);
    let varias = tarjetas > 1;
    marco::ayudas(&[
        (varias, &numeros, "Componente", 0),
        (varias, "Tab", "siguiente", 0),
        (con_ventilador, "v", "ventilador", 2),
        (true, "/", "Sensores", 1),
        (true, "r", "Mín/Máx", 2),
        (true, "q", "salir", 3),
        (true, "Esc", "volver al tablero", 0),
    ])
}

/// La cifra gigante, con qué mide arriba y el historial abajo.
fn dibujar_cifra(
    buffer: &mut Buffer,
    lugar: Rect,
    margen: u16,
    principales: &Principales,
    dato: Dato,
) {
    // Con alto de sobra, un renglón de aire en cada borde.
    let aire = u16::from(lugar.height >= 22);
    let area = Rect {
        x: lugar.x + 1 + margen,
        y: lugar.y + 1 + aire,
        width: lugar.width - 2 - 2 * margen,
        height: lugar.height - 2 - 2 * aire,
    };
    rotulo(buffer, area, dato);
    let mut y = area.y + 1;
    let principal = papeles(principales.tarjeta.clase).first();
    if let Some(falta) = principal.filter(|papel| **papel != dato.papel) {
        let aviso = aviso_de_reemplazo(principales, *falta, dato.papel, area.width);
        pon(buffer, area.x, y, &aviso, Style::new().fg(TINTA_FRIA));
        y += 1;
    }
    y += aire;

    let resto = hasta_el_fondo(area, y);
    let alto = match dato.vivo() {
        Some((sensor, lectura)) => cifra(buffer, resto, lugar.height, principales, sensor, lectura),
        None => {
            let motivo = if principales.tarjeta.presente {
                principales.motivo(dato.papel)
            } else {
                "Este Componente no está"
            };
            let texto = acortar(&format!("{SIN_VALOR}  {motivo}"), area.width);
            pon(buffer, area.x, y, &texto, Style::new().fg(TINTA_FRIA));
            1
        }
    };
    let Some(sensor) = dato.sensor else {
        return;
    };
    let separacion = u16::from(lugar.height >= 20);
    let abajo = hasta_el_fondo(area, y + alto + separacion);
    // La línea ya dice el Mín y el Máx. Si no entra, quedan en la regla.
    if !historial::dibujar(buffer, abajo, sensor, principales.acumulado) && abajo.height > 0 {
        let regla = Rect { height: 1, ..abajo };
        principales.regla_larga(buffer, regla, sensor, sensor.lectura, FOSFORO_VIVO);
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
    // Al lado van la unidad y el cambio; abajo, al menos la regla.
    let entra = |talla: &Talla| {
        principales.ancho_reservado(sensor, lectura, *talla) + 10 <= area.width
            && talla.alto() < area.height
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
