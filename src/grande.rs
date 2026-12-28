//! Vista En grande: un Componente ocupa la pantalla, con su cifra y el historial.

use std::collections::HashMap;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::colores::{CHAPA, CIEGO, FOSFORO_VIVO, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO, familia};
use crate::desplegable::{Desplegable, Renglon, con_origen, cuantos};
use crate::fuente::{Papel, Sensor};
use crate::historial;
use crate::instrumentos;
use crate::lienzo::{
    SIN_VALOR, Talla, aclarar_borde, acortar, ancho, cifras, pon, pon_a_la_derecha, vigas,
};
use crate::marco::{self, Ayuda, Marco, titulo, titulo_simple};
use crate::principales::{Contexto, Principales, con_articulo, papeles, sin_sensor};
use crate::ventilador::Rotor;

/// Con menos, la lista abierta ocupa toda la vista.
const ANCHO_PARA_LOS_DOS: u16 = 72;
/// Lo que suma el renglón de la lista cerrada, que comparte un borde.
const ALTO_DEL_RENGLON: u16 = 2;

#[derive(Default)]
pub struct Grande {
    /// La posición de la tarjeta de ese Componente.
    pub tarjeta: usize,
    /// Los Sensores que se pusieron en la cifra, por tarjeta. Se olvidan al salir.
    elecciones: HashMap<usize, Eleccion>,
    /// La lista de Sensores, si está abierta.
    lista: Option<Desplegable>,
}

struct Eleccion {
    /// Sin la Lectura: es lo que se muestra si el Sensor desaparece.
    sensor: Sensor,
    /// Lo mismo que en la lista.
    origen: Option<String>,
}

/// Lo que se ve en la cifra.
#[derive(Clone, Copy)]
struct EnLaCifra<'a> {
    /// `None` si es un dato principal que falta y nunca se vio.
    sensor: Option<&'a Sensor>,
    papel: Option<Papel>,
    origen: Option<&'a str>,
    /// Si la puso el usuario.
    elegida: bool,
}

impl Grande {
    pub fn new(tarjeta: usize) -> Self {
        Self {
            tarjeta,
            ..Self::default()
        }
    }

    /// Si la lista de Sensores está abierta.
    pub fn eligiendo(&self) -> bool {
        self.lista.is_some()
    }

    /// Hay una Instantánea nueva.
    pub fn actualizar(&mut self, contexto: Contexto) {
        if let Some(lista) = &mut self.lista {
            lista.actualizar(&contexto.principales(self.tarjeta));
        }
    }

    pub fn tecla(&mut self, tecla: KeyCode, contexto: Contexto) {
        let cantidad = contexto.tarjetas.cantidad();
        match tecla {
            KeyCode::Tab => self.ir_a((self.tarjeta + 1) % cantidad),
            KeyCode::BackTab => self.ir_a((self.tarjeta + cantidad - 1) % cantidad),
            KeyCode::Char(numero @ '1'..='9') => {
                if let Some(tarjeta) = contexto.tarjetas.con_numero(numero) {
                    self.ir_a(tarjeta);
                }
            }
            KeyCode::Char('0') => {
                self.elecciones.remove(&self.tarjeta);
                self.lista = None;
            }
            _ if self.eligiendo() => self.tecla_de_la_lista(tecla, contexto),
            KeyCode::Right => self.ir_a((self.tarjeta + 1) % cantidad),
            KeyCode::Left => self.ir_a((self.tarjeta + cantidad - 1) % cantidad),
            KeyCode::Char('s') | KeyCode::Down => {
                let principales = contexto.principales(self.tarjeta);
                let cifra = en_la_cifra(self.elecciones.get(&self.tarjeta), &principales);
                self.lista = Some(Desplegable::new(&principales, cifra.sensor));
            }
            _ => {}
        }
    }

    /// Cambia de Componente. La elección de cada uno queda hasta salir de la vista.
    fn ir_a(&mut self, tarjeta: usize) {
        self.tarjeta = tarjeta;
        self.lista = None;
    }

    fn tecla_de_la_lista(&mut self, tecla: KeyCode, contexto: Contexto) {
        let Some(lista) = &mut self.lista else {
            return;
        };
        match tecla {
            KeyCode::Enter => {
                let principales = contexto.principales(self.tarjeta);
                if let Some(elegido) = lista.elegido(&principales) {
                    self.elegir(&principales, &elegido);
                }
                self.lista = None;
            }
            KeyCode::Esc | KeyCode::Char('s') => self.lista = None,
            otra => lista.tecla(otra),
        }
    }

    fn elegir(&mut self, principales: &Principales, elegido: &Renglon) {
        let sensor = elegido.sensor;
        // Elegir el principal es volver a lo de siempre, salvo que otro esté en su lugar.
        let principal = principales.datos().first().copied();
        let es_el_de_siempre = principal.is_some_and(|dato| dato.es(Some(sensor)))
            && principales
                .en_grande()
                .is_some_and(|dato| dato.es(Some(sensor)));
        if es_el_de_siempre {
            self.elecciones.remove(&self.tarjeta);
            return;
        }
        let eleccion = Eleccion {
            sensor: Sensor {
                lectura: None,
                ..sensor.clone()
            },
            origen: elegido.origen.map(String::from),
        };
        self.elecciones.insert(self.tarjeta, eleccion);
    }

    /// `en_el_tablero` dice, por posición, qué tarjetas tienen un panel.
    pub fn dibujar(
        &mut self,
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
            marco.barra(buffer, ayudas(tarjetas.cantidad(), false, false));
            return;
        }
        let principales = contexto.principales(self.tarjeta);
        let cifra = en_la_cifra(self.elecciones.get(&self.tarjeta), &principales);
        let margen = if zona.width >= 120 { 4 } else { 2 };
        if let Some(lista) = &mut self.lista {
            let (izquierda, derecha) = if zona.width >= ANCHO_PARA_LOS_DOS {
                partir(zona, true)
            } else {
                (Rect::default(), zona)
            };
            vigas(buffer, &[izquierda, derecha]);
            aclarar_borde(buffer, derecha, TINTA_APOYO);
            if !izquierda.is_empty() {
                titulo_de_la_cifra(buffer, izquierda, self.tarjeta, &principales, cifra, false);
                dibujar_cifra(buffer, izquierda, margen, &principales, cifra);
            }
            lista.dibujar(buffer, derecha, &principales, cifra.sensor);
            marco.barra(buffer, ayudas_de_la_lista(cifra.elegida));
            return;
        }

        let hay_lugar = marco.completo && zona.height >= instrumentos::ALTO_MINIMO;
        let instrumentos = if hay_lugar {
            instrumentos::elegir(&principales, cifra.sensor)
        } else {
            vec![]
        };
        let (mut izquierda, mut derecha) = partir(zona, !instrumentos.is_empty());
        // Al pie de los instrumentos o, si no hay, de la cifra.
        let renglon = (zona.height >= instrumentos::ALTO_MINIMO + ALTO_DEL_RENGLON).then(|| {
            let arriba = if instrumentos.is_empty() {
                &mut izquierda
            } else {
                &mut derecha
            };
            arriba.height -= ALTO_DEL_RENGLON;
            Rect {
                y: arriba.bottom() - 1,
                height: ALTO_DEL_RENGLON + 1,
                ..*arriba
            }
        });
        let lugares = instrumentos::lugares(derecha, instrumentos.len());
        let bordes = lugares.iter().copied().chain(renglon);
        vigas(buffer, &bordes.chain([izquierda]).collect::<Vec<_>>());
        aclarar_borde(buffer, izquierda, TINTA_APOYO);
        titulo_de_la_cifra(buffer, izquierda, self.tarjeta, &principales, cifra, true);
        dibujar_cifra(buffer, izquierda, margen, &principales, cifra);
        for (instrumento, lugar) in instrumentos.iter().zip(lugares) {
            let texto = instrumento.titulo(lugar.width.saturating_sub(6));
            titulo_simple(buffer, lugar, texto);
            instrumento.dibujar(buffer, lugar, &principales, rotor);
        }
        if let Some(renglon) = renglon {
            let en_los_instrumentos = instrumentos.iter().flat_map(|i| &i.sensores);
            let visibles: Vec<_> = en_los_instrumentos.copied().chain(cifra.sensor).collect();
            let mut sensores = principales.sensores();
            sensores.retain(|(_, sensor)| visibles.iter().all(|visible| visible.id != sensor.id));
            lista_cerrada(buffer, renglon, sensores.len());
        }
        let con_ventilador = rotor.se_puede_alternar();
        let ayudas = ayudas(tarjetas.cantidad(), con_ventilador, cifra.elegida);
        marco.barra(buffer, ayudas);
    }
}

/// La elegida o, si no hay, la de siempre.
fn en_la_cifra<'a>(eleccion: Option<&'a Eleccion>, principales: &Principales<'a>) -> EnLaCifra<'a> {
    if let Some(Eleccion { sensor, origen }) = eleccion {
        return EnLaCifra {
            sensor: Some(principales.sensor(&sensor.id).unwrap_or(sensor)),
            papel: sensor.papel,
            origen: origen.as_deref(),
            elegida: true,
        };
    }
    let dato = principales.en_grande();
    EnLaCifra {
        sensor: dato.and_then(|dato| dato.sensor),
        papel: dato.map(|dato| dato.papel),
        origen: None,
        elegida: false,
    }
}

/// El del Componente. Si el usuario cambió la cifra, dice cómo volver.
fn titulo_de_la_cifra(
    buffer: &mut Buffer,
    lugar: Rect,
    posicion: usize,
    principales: &Principales,
    cifra: EnLaCifra,
    enfocado: bool,
) {
    let tarjeta = principales.tarjeta;
    let texto = format!("{} {}", posicion + 1, tarjeta.nombre);
    let notas = if cifra.elegida {
        &["0 vuelve a los datos por defecto", "0 por defecto"][..]
    } else {
        &[tarjeta.clase.nombre()]
    };
    titulo(buffer, lugar, &texto, notas, enfocado);
}

/// Cuántos Sensores no están a la vista y con qué tecla se eligen.
fn lista_cerrada(buffer: &mut Buffer, lugar: Rect, mas: usize) {
    let y = lugar.y + 1;
    let texto = format!("▸ {} más", cuantos(mas));
    pon(
        buffer,
        lugar.x + 2,
        y,
        &texto,
        Style::new().fg(TINTA_FRIA).bold(),
    );
    let x = lugar.right() - 14;
    let placa = Style::new().fg(TINTA_MANDO).bg(CHAPA).bold();
    let x = pon(buffer, x, y, " s ", placa) + 1;
    pon(buffer, x, y, "elegir", Style::new().fg(TINTA_APOYO));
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

fn ayudas(tarjetas: usize, con_ventilador: bool, elegida: bool) -> Vec<Ayuda> {
    let numeros = marco::numeros(tarjetas);
    let varias = tarjetas > 1;
    marco::ayudas(&[
        (varias, &numeros, "Componente", 0),
        (varias, "Tab", "siguiente", 1),
        (true, "s", "otro Sensor", 0),
        (elegida, "0", "por defecto", 0),
        (con_ventilador, "v", "ventilador", 3),
        (true, "/", "explorador", 2),
        (true, "r", "Mín/Máx", 5),
        (true, "q", "salir", 4),
        (true, "Esc", "volver al tablero", 0),
    ])
}

fn ayudas_de_la_lista(elegida: bool) -> Vec<Ayuda> {
    marco::ayudas(&[
        (true, "↑↓", "recorrer", 0),
        (true, "Enter", "poner en la cifra", 0),
        (elegida, "0", "datos por defecto", 1),
        (true, "Esc", "cerrar sin cambiar", 0),
    ])
}

/// La cifra gigante, con qué mide arriba y el historial abajo.
fn dibujar_cifra(
    buffer: &mut Buffer,
    lugar: Rect,
    margen: u16,
    principales: &Principales,
    en_la_cifra: EnLaCifra,
) {
    // Con alto de sobra, un renglón de aire en cada borde.
    let aire = u16::from(lugar.height >= 22);
    let area = Rect {
        x: lugar.x + 1 + margen,
        y: lugar.y + 1 + aire,
        width: lugar.width - 2 - 2 * margen,
        height: lugar.height - 2 - 2 * aire,
    };
    rotulo(buffer, area, en_la_cifra);
    let mut y = area.y + 1;
    let principal = papeles(principales.tarjeta.clase).first();
    if let (Some(falta), Some(esta)) = (principal, en_la_cifra.papel)
        && *falta != esta
        && !en_la_cifra.elegida
    {
        let aviso = aviso_de_reemplazo(principales, *falta, esta, area.width);
        pon(buffer, area.x, y, &aviso, Style::new().fg(TINTA_FRIA));
        y += 1;
    }
    y += aire;

    let resto = hasta_el_fondo(area, y);
    let vivo = en_la_cifra.sensor.and_then(|s| Some((s, s.lectura?)));
    let alto = match vivo {
        Some((sensor, lectura)) => cifra(buffer, resto, lugar.height, principales, sensor, lectura),
        None => {
            let motivo = if principales.tarjeta.presente {
                let motivo = en_la_cifra.papel.map(|papel| principales.motivo(papel));
                motivo.unwrap_or("sin Lectura")
            } else {
                "Este Componente no está"
            };
            let texto = acortar(&format!("{SIN_VALOR}  {motivo}"), area.width);
            pon(buffer, area.x, y, &texto, Style::new().fg(TINTA_FRIA));
            1
        }
    };
    let Some(sensor) = en_la_cifra.sensor else {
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
fn rotulo(buffer: &mut Buffer, area: Rect, en_la_cifra: EnLaCifra) {
    let Some(sensor) = en_la_cifra.sensor else {
        let nombre = en_la_cifra.papel.map_or("", sin_sensor);
        let nombre = acortar(nombre, area.width);
        pon(buffer, area.x, area.y, &nombre, Style::new().fg(TINTA_FRIA));
        return;
    };
    let tipo = Style::new().fg(familia(sensor.tipo).vivo);
    let x = pon(buffer, area.x, area.y, sensor.tipo.nombre(), tipo) + 2;
    let nombre = con_origen(&sensor.nombre, en_la_cifra.origen);
    let nombre = acortar(&nombre, area.right().saturating_sub(x));
    let x = pon(
        buffer,
        x,
        area.y,
        &nombre,
        Style::new().fg(TINTA_FRIA).bold(),
    );
    let nota = "lo mide el Super I/O";
    if en_la_cifra.papel == Some(Papel::VentiladorDeCpu) && x + 2 + ancho(nota) <= area.right() {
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
