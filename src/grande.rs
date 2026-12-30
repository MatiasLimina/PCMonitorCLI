//! Vista En grande: un Componente ocupa la pantalla, con su cifra y el historial.

use std::collections::HashMap;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::colores::{
    CHAPA, CIEGO, FOSFORO_VIVO, GRAFITO, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO, familia,
};
use crate::desplegable::{Desplegable, cuantos};
use crate::fuente::{Papel, Sensor};
use crate::historial;
use crate::instrumentos;
use crate::lienzo::{
    SIN_VALOR, Talla, aclarar_borde, acortar, ancho, cifras, pon, pon_a_la_derecha, vigas,
};
use crate::marco::{self, ANCHO_MINIMO, Ayuda, Marco, titulo, titulo_simple};
use crate::minimo::{Minimo, lectura_en};
use crate::principales::{
    Contexto, Eleccion, Principales, con_articulo, con_origen, nombre_en, papeles, sin_sensor,
};
use crate::tablero::Tablero;
use crate::tarjetas::{Tarjeta, nombre_corto};
use crate::ventilador::Rotor;

/// Lo que necesita al lado de la lista abierta. Si no queda, la lista ocupa toda la vista.
const ANCHO_DE_LA_CIFRA: u16 = 32;
/// Lo que suma el renglón de la lista cerrada, que comparte un borde.
const ALTO_DEL_RENGLON: u16 = 2;
/// Entran "System Fan #1", cuatro cifras y el cambio al lado de las aspas.
const ANCHO_DE_UN_INSTRUMENTO: u16 = 38;
/// En una ventana angosta, desde este alto los instrumentos van debajo de la cifra: los dos, el
/// renglón de la lista y otro tanto para ella.
const ALTO_APILADO: u16 = 28;

/// Qué Componente se ve.
pub enum Sujeto {
    /// La posición de su tarjeta.
    Tarjeta(usize),
    /// Uno de clase "Otro": la suya no tiene número ni va al pie.
    SinTarjeta(Tarjeta),
}

impl Sujeto {
    pub fn posicion(&self) -> Option<usize> {
        match self {
            Self::Tarjeta(posicion) => Some(*posicion),
            Self::SinTarjeta(_) => None,
        }
    }

    fn principales<'a>(&'a self, contexto: Contexto<'a>) -> Principales<'a> {
        match self {
            Self::Tarjeta(posicion) => contexto.principales(*posicion),
            Self::SinTarjeta(tarjeta) => Principales {
                tarjeta,
                instantanea: contexto.instantanea,
                acumulado: contexto.acumulado,
                nivel: contexto.nivel,
            },
        }
    }
}

pub struct Grande {
    pub sujeto: Sujeto,
    /// Los Sensores que se pusieron en la cifra, por posición de la tarjeta. Se olvidan al
    /// salir.
    elecciones: HashMap<Option<usize>, Eleccion>,
    /// La lista de Sensores, si está abierta.
    lista: Option<Desplegable>,
}

/// Lo que se ve en la cifra.
#[derive(Clone, Copy)]
struct EnLaCifra<'a> {
    /// `None` si es un dato principal que falta y nunca se vio.
    sensor: Option<&'a Sensor>,
    papel: Option<Papel>,
    origen: Option<&'a str>,
    /// Si la pidió el usuario. Si no, puede estar de reemplazo del dato principal.
    pedida: bool,
    /// Si la puso el usuario y hay otra a la que volver.
    elegida: bool,
}

impl Grande {
    pub fn new(sujeto: Sujeto) -> Self {
        Self {
            sujeto,
            elecciones: HashMap::new(),
            lista: None,
        }
    }

    /// Con ese Sensor en la cifra, aunque sea el que va por defecto: si después cambia el
    /// de por defecto, la cifra sigue siendo la que se pidió.
    pub fn con_sensor(sujeto: Sujeto, sensor: &Sensor, contexto: Contexto) -> Self {
        let mut grande = Self::new(sujeto);
        let clave = grande.sujeto.posicion();
        let principales = grande.sujeto.principales(contexto);
        let eleccion = Eleccion::new(&principales, sensor);
        grande.elecciones.insert(clave, eleccion);
        grande
    }

    /// Si la lista de Sensores está abierta.
    pub fn eligiendo(&self) -> bool {
        self.lista.is_some()
    }

    /// Hay una Instantánea nueva.
    pub fn actualizar(&mut self, contexto: Contexto) {
        if let Sujeto::SinTarjeta(tarjeta) = &mut self.sujeto {
            tarjeta.actualizar(&contexto.instantanea.componentes);
        }
        if let Some(lista) = &mut self.lista {
            lista.actualizar(&self.sujeto.principales(contexto));
        }
    }

    /// Devuelve el Sensor que hay que fijar en su panel o soltar, si la tecla lo pide.
    pub fn tecla(&mut self, tecla: KeyCode, contexto: Contexto) -> Option<Eleccion> {
        let cantidad = contexto.tarjetas.cantidad();
        match tecla {
            KeyCode::Tab => self.ir_a_la_vecina(true, cantidad),
            KeyCode::BackTab => self.ir_a_la_vecina(false, cantidad),
            KeyCode::Char(numero @ '1'..='9') => {
                if let Some(tarjeta) = contexto.tarjetas.con_numero(numero) {
                    self.ir_a(tarjeta);
                }
            }
            KeyCode::Char('0') => {
                // Sin tarjeta no hay datos por defecto.
                if self.sujeto.posicion().is_some() {
                    self.elecciones.remove(&self.sujeto.posicion());
                }
                self.lista = None;
            }
            _ if self.eligiendo() => return self.tecla_de_la_lista(tecla, contexto),
            KeyCode::Right => self.ir_a_la_vecina(true, cantidad),
            KeyCode::Left => self.ir_a_la_vecina(false, cantidad),
            KeyCode::Char('s') | KeyCode::Down => {
                let principales = self.sujeto.principales(contexto);
                let cifra = en_la_cifra(self.eleccion(), &principales);
                self.lista = Some(Desplegable::new(&principales, cifra.sensor));
            }
            KeyCode::Char('p') => {
                let elegida = self.eleccion().cloned();
                return elegida.or_else(|| {
                    let principales = self.sujeto.principales(contexto);
                    let sensor = en_la_cifra(None, &principales).sensor?;
                    Some(Eleccion::new(&principales, sensor))
                });
            }
            _ => {}
        }
        None
    }

    fn eleccion(&self) -> Option<&Eleccion> {
        self.elecciones.get(&self.sujeto.posicion())
    }

    /// Pasa a la tarjeta siguiente o a la anterior, dando la vuelta.
    fn ir_a_la_vecina(&mut self, adelante: bool, cantidad: usize) {
        if cantidad == 0 {
            return;
        }
        let paso = if adelante { 1 } else { cantidad - 1 };
        // Desde un Componente sin tarjeta, a la primera o a la última.
        let actual = self.sujeto.posicion();
        let actual = actual.unwrap_or(if adelante { cantidad - 1 } else { 0 });
        self.ir_a((actual + paso) % cantidad);
    }

    /// Cambia de Componente. La elección de cada uno queda hasta salir de la vista.
    fn ir_a(&mut self, tarjeta: usize) {
        self.sujeto = Sujeto::Tarjeta(tarjeta);
        self.lista = None;
    }

    fn tecla_de_la_lista(&mut self, tecla: KeyCode, contexto: Contexto) -> Option<Eleccion> {
        let lista = self.lista.as_mut()?;
        let clave = self.sujeto.posicion();
        let principales = self.sujeto.principales(contexto);
        match tecla {
            KeyCode::Enter => {
                if let Some(elegido) = lista.elegido(&principales) {
                    elegir(&mut self.elecciones, clave, &principales, elegido);
                }
                self.lista = None;
            }
            KeyCode::Char('p') => {
                let elegido = lista.elegido(&principales)?;
                return Some(Eleccion::new(&principales, elegido));
            }
            KeyCode::Esc | KeyCode::Char('s') => self.lista = None,
            otra => lista.tecla(otra),
        }
        None
    }

    /// `al_explorador` dice si `Esc` vuelve ahí y no al tablero.
    pub fn dibujar(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        contexto: Contexto,
        tablero: &Tablero,
        al_explorador: bool,
        rotor: &mut Rotor,
    ) {
        let tarjetas = contexto.tarjetas;
        let marco = Marco::new(frame.area(), area, tarjetas).con_tarjetas();
        let buffer = frame.buffer_mut();
        let enfocada = self.sujeto.posicion();
        if let Some(pie) = marco.pie.filter(|_| !marco.completo) {
            tarjetas.dibujar_en_un_renglon(buffer, pie, enfocada, true, &contexto);
        } else if let Some(pie) = marco.pie {
            let estado = |tarjeta| {
                let textos: &[&str] = if enfocada == Some(tarjeta) {
                    &["en grande"]
                } else if tablero.tiene(tarjeta) {
                    &["espera en el tablero", "en el tablero"]
                } else {
                    &["fuera del tablero", "fuera"]
                };
                textos.iter().map(|texto| texto.to_string()).collect()
            };
            tarjetas.dibujar(buffer, pie, enfocada, estado, &contexto);
        }
        let zona = marco.zona;
        let principales = self.sujeto.principales(contexto);
        let posicion = self.sujeto.posicion();
        let cifra = en_la_cifra(self.elecciones.get(&posicion), &principales);
        if !marco::se_distingue(zona) {
            if let Some(lista) = &mut self.lista {
                lista.dibujar_sin_marco(buffer, zona, &principales);
                marco.barra(buffer, ayudas_de_la_lista(cifra.elegida));
            } else {
                sin_marco(buffer, zona, posicion, &principales, cifra);
                let ayudas = self.ayudas(contexto, false, cifra.elegida, al_explorador);
                marco.barra(buffer, ayudas);
            }
            return;
        }
        let margen = if zona.width >= 120 { 4 } else { 2 };
        if let Some(lista) = &mut self.lista {
            // En una ventana chica, el ancho que piden los nombres.
            let ancho_de_la_lista = if marco.completo {
                ancho_de_los_instrumentos(zona)
            } else {
                Desplegable::ancho(&principales).max(ancho_de_los_instrumentos(zona))
            };
            let (izquierda, derecha) = if ancho_de_la_lista + ANCHO_DE_LA_CIFRA <= zona.width {
                partir(zona, ancho_de_la_lista)
            } else {
                (Rect::default(), zona)
            };
            vigas(buffer, &[izquierda, derecha]);
            aclarar_borde(buffer, derecha, TINTA_APOYO);
            if !izquierda.is_empty() {
                titulo_de_la_cifra(buffer, izquierda, posicion, &principales, cifra, false);
                dibujar_cifra(buffer, adentro(izquierda, margen), &principales, cifra);
            }
            let en_su_panel = |sensor: &Sensor| tablero.en_su_panel(&principales, sensor);
            lista.dibujar(buffer, derecha, &principales, cifra.sensor, en_su_panel);
            marco.barra(buffer, ayudas_de_la_lista(cifra.elegida));
            return;
        }

        let angosta = zona.width < ANCHO_MINIMO;
        let hay_lugar = if angosta {
            zona.width >= ANCHO_DE_UN_INSTRUMENTO && zona.height >= ALTO_APILADO
        } else {
            zona.height >= instrumentos::ALTO_MINIMO
        };
        let instrumentos = if hay_lugar {
            instrumentos::elegir(&principales, cifra.sensor)
        } else {
            vec![]
        };
        let (mut izquierda, mut derecha) = if instrumentos.is_empty() {
            partir(zona, 1)
        } else if angosta {
            apilar(zona)
        } else {
            partir(zona, ancho_de_los_instrumentos(zona))
        };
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
        titulo_de_la_cifra(buffer, izquierda, posicion, &principales, cifra, true);
        dibujar_cifra(buffer, adentro(izquierda, margen), &principales, cifra);
        for (instrumento, lugar) in instrumentos.iter().zip(lugares) {
            let texto = instrumento.titulo(lugar.width.saturating_sub(6));
            titulo_simple(buffer, lugar, texto);
            instrumento.dibujar(buffer, lugar, &principales, rotor);
        }
        let en_los_instrumentos = instrumentos.iter().flat_map(|i| &i.sensores);
        let visibles: Vec<_> = en_los_instrumentos.copied().chain(cifra.sensor).collect();
        let mut sensores = principales.sensores();
        sensores.retain(|(_, sensor)| visibles.iter().all(|visible| visible.id != sensor.id));
        if let Some(renglon) = renglon {
            lista_cerrada(buffer, renglon, sensores.len());
        } else {
            // Sin lugar para el renglón, va en la viga.
            let columna = if instrumentos.is_empty() {
                izquierda
            } else {
                derecha
            };
            let viga = Rect {
                y: columna.bottom() - 1,
                height: 1,
                ..columna
            };
            titulo_simple(
                buffer,
                viga,
                &format!("▸ {} más: s", cuantos(sensores.len())),
            );
        }
        let con_ventilador = rotor.se_puede_alternar();
        let ayudas = self.ayudas(contexto, con_ventilador, cifra.elegida, al_explorador);
        marco.barra(buffer, ayudas);
    }

    fn ayudas(
        &self,
        contexto: Contexto,
        con_ventilador: bool,
        elegida: bool,
        al_explorador: bool,
    ) -> Vec<Ayuda> {
        let tarjetas = contexto.tarjetas.cantidad();
        let numeros = marco::numeros(tarjetas);
        let hay_otras = tarjetas > usize::from(self.sujeto.posicion().is_some());
        let volver = if al_explorador {
            "volver al explorador"
        } else {
            "volver al tablero"
        };
        marco::ayudas(&[
            // Los números también están en las tarjetas.
            (hay_otras, &numeros, "Componente", 1),
            (hay_otras, "Tab", "siguiente", 2),
            (true, "s", "otro Sensor", 0),
            (elegida, "0", "por defecto", 0),
            (true, "p", "fijar", 3),
            (con_ventilador, "v", "ventilador", 5),
            (true, "/", "explorador", 4),
            (true, "r", "Mín/Máx", 7),
            (true, "g", "caracteres", 8),
            (true, "q", "salir", 6),
            marco::AYUDA,
            (true, "Esc", volver, 0),
        ])
    }
}

/// Pone un Sensor en la cifra de ese Componente.
fn elegir(
    elecciones: &mut HashMap<Option<usize>, Eleccion>,
    clave: Option<usize>,
    principales: &Principales,
    sensor: &Sensor,
) {
    // Elegir lo que va por defecto no es cambiar la cifra.
    let por_defecto = principales.en_grande();
    if por_defecto.is_some_and(|dato| dato.es(Some(sensor))) {
        elecciones.remove(&clave);
    } else {
        elecciones.insert(clave, Eleccion::new(principales, sensor));
    }
}

/// La elegida o, si no hay, la de siempre.
fn en_la_cifra<'a>(eleccion: Option<&'a Eleccion>, principales: &Principales<'a>) -> EnLaCifra<'a> {
    let dato = principales.en_grande();
    if let Some(Eleccion { sensor, origen }) = eleccion {
        let por_defecto = dato.is_some_and(|dato| dato.es(Some(sensor)));
        return EnLaCifra {
            sensor: Some(principales.sensor(&sensor.id).unwrap_or(sensor)),
            papel: sensor.papel,
            origen: origen.as_deref(),
            pedida: true,
            elegida: !por_defecto && !papeles(principales.tarjeta.clase).is_empty(),
        };
    }
    EnLaCifra {
        sensor: dato.and_then(|dato| dato.sensor),
        papel: dato.map(|dato| dato.papel),
        origen: None,
        pedida: false,
        elegida: false,
    }
}

/// El del Componente. Si el usuario cambió la cifra, dice cómo volver.
fn titulo_de_la_cifra(
    buffer: &mut Buffer,
    lugar: Rect,
    posicion: Option<usize>,
    principales: &Principales,
    cifra: EnLaCifra,
    enfocado: bool,
) {
    let tarjeta = principales.tarjeta;
    let Some(posicion) = posicion else {
        titulo(buffer, lugar, &tarjeta.nombre, &[], enfocado);
        return;
    };
    let numero = posicion + 1;
    let caben = lugar.width.saturating_sub(7 + ancho(&numero.to_string()));
    let texto = format!("{numero} {}", nombre_corto(&tarjeta.nombre, caben));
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
    let (tecla, hace) = (" s ", "elegir");
    let x = lugar.right() - ancho(tecla) - ancho(hace) - 5;
    let placa = Style::new().fg(TINTA_MANDO).bg(CHAPA).bold();
    let x = pon(buffer, x, y, tecla, placa) + 1;
    pon(buffer, x, y, hace, Style::new().fg(TINTA_APOYO));
}

/// Lo que ocupa la columna de los instrumentos.
fn ancho_de_los_instrumentos(zona: Rect) -> u16 {
    let tercio = (f64::from(zona.width) * 0.34).round() as u16;
    tercio.max(ANCHO_DE_UN_INSTRUMENTO)
}

/// Separa de la cifra lo de abajo, para los instrumentos. Comparten el borde.
fn apilar(zona: Rect) -> (Rect, Rect) {
    let minimo = instrumentos::ALTO_MINIMO + ALTO_DEL_RENGLON;
    let alto = (zona.height / 2).max(minimo);
    let arriba = Rect {
        height: zona.height - alto + 1,
        ..zona
    };
    let abajo = Rect {
        y: arriba.bottom() - 1,
        height: alto,
        ..zona
    };
    (arriba, abajo)
}

/// Separa de la cifra una columna de ese ancho. Comparten el borde.
fn partir(zona: Rect, ancho: u16) -> (Rect, Rect) {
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

fn ayudas_de_la_lista(elegida: bool) -> Vec<Ayuda> {
    marco::ayudas(&[
        (true, "↑↓", "recorrer", 0),
        (true, "Enter", "poner en la cifra", 0),
        (true, "p", "fijar", 0),
        (elegida, "0", "datos por defecto", 1),
        marco::AYUDA,
        (true, "Esc", "cerrar", 0),
    ])
}

/// Un panel sin los bordes ni el margen de los costados.
fn adentro(lugar: Rect, margen: u16) -> Rect {
    Rect {
        x: lugar.x + 1 + margen,
        y: lugar.y + 1,
        width: lugar.width - 2 - 2 * margen,
        height: lugar.height - 2,
    }
}

/// Donde no se distingue un panel: el Componente y, debajo, su cifra. En dos renglones, el
/// Sensor y su Lectura; en uno, solo la Lectura con el Componente.
fn sin_marco(
    buffer: &mut Buffer,
    zona: Rect,
    posicion: Option<usize>,
    principales: &Principales,
    en_la_cifra: EnLaCifra,
) {
    let tarjeta = principales.tarjeta;
    let invertido = Style::new().fg(GRAFITO).bg(TINTA_APOYO).bold();
    let renglon = Rect {
        height: zona.height.min(1),
        ..zona
    };
    let resto = Rect {
        y: zona.y + renglon.height,
        height: zona.height - renglon.height,
        ..zona
    };
    let fuerte = Style::new().fg(TINTA_FRIA).bold();
    let del_componente = Minimo {
        marca: posicion.map_or("►".into(), |posicion| format!("►{} ", posicion + 1)),
        estilo_de_la_marca: invertido,
        nombre: &tarjeta.nombre,
        acortar: nombre_corto,
        corto: tarjeta.clase.nombre(),
        estilo: fuerte,
        sensor: en_la_cifra.sensor,
        motivo: motivo(principales, en_la_cifra),
    };
    if resto.height == 0 {
        del_componente.dibujar(buffer, renglon, principales.acumulado);
        return;
    }
    let marca = acortar(&del_componente.marca, zona.width);
    let x = pon(buffer, zona.x, zona.y, &marca, invertido);
    let nombre = nombre_corto(&tarjeta.nombre, zona.right() - x);
    pon(buffer, x, zona.y, &nombre, fuerte);
    if resto.height == 1 {
        let del_sensor = Minimo {
            marca: String::new(),
            nombre: match en_la_cifra.sensor {
                Some(sensor) => &sensor.nombre,
                None => en_la_cifra.papel.map_or("", sin_sensor),
            },
            acortar,
            corto: "",
            ..del_componente
        };
        del_sensor.dibujar(buffer, resto, principales.acumulado);
    } else {
        dibujar_cifra(buffer, resto, principales, en_la_cifra);
    }
}

/// Por qué la cifra no tiene Lectura.
fn motivo(principales: &Principales, en_la_cifra: EnLaCifra) -> &'static str {
    if !principales.tarjeta.presente {
        return "Este Componente no está";
    }
    let motivo = en_la_cifra.papel.map(|papel| principales.motivo(papel));
    motivo.unwrap_or("sin Lectura")
}

/// La cifra gigante, con qué mide arriba y el historial abajo. `area` tiene al menos dos
/// renglones.
fn dibujar_cifra(
    buffer: &mut Buffer,
    mut area: Rect,
    principales: &Principales,
    en_la_cifra: EnLaCifra,
) {
    // Con los bordes.
    let alto_del_panel = area.height + 2;
    // Con alto de sobra, un renglón de aire en cada borde.
    let aire = u16::from(alto_del_panel >= 22);
    area.y += aire;
    area.height -= 2 * aire;
    rotulo(buffer, area, en_la_cifra);
    let mut y = area.y + 1;
    let principal = papeles(principales.tarjeta.clase).first();
    if let (Some(falta), Some(esta)) = (principal, en_la_cifra.papel)
        && *falta != esta
        && !en_la_cifra.pedida
        && area.height > 2
    {
        let aviso = aviso_de_reemplazo(principales, *falta, esta, area.width);
        pon(buffer, area.x, y, &aviso, Style::new().fg(TINTA_FRIA));
        y += 1;
    }
    y += aire;

    let resto = hasta_el_fondo(area, y);
    let vivo = en_la_cifra.sensor.and_then(|s| Some((s, s.lectura?)));
    let alto = match vivo {
        Some((sensor, lectura)) => {
            cifra(buffer, resto, alto_del_panel, principales, sensor, lectura)
        }
        None => {
            let motivo = motivo(principales, en_la_cifra);
            let texto = acortar(&format!("{SIN_VALOR}  {motivo}"), area.width);
            pon(buffer, area.x, y, &texto, Style::new().fg(TINTA_FRIA));
            1
        }
    };
    let Some(sensor) = en_la_cifra.sensor else {
        return;
    };
    // La línea y la regla salen antes que la cifra: si ya es texto, no van.
    if vivo.is_some() && alto == 1 {
        return;
    }
    let separacion = u16::from(alto_del_panel >= 20);
    let abajo = hasta_el_fondo(area, y + alto + separacion);
    // La línea ya dice el Mín y el Máx. Si no entra, quedan en la regla.
    if !historial::dibujar(buffer, abajo, sensor, principales) && abajo.height > 0 {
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
    let nombre = con_origen(&sensor.nombre, en_la_cifra.origen);
    let con_tipo = ancho(sensor.tipo.nombre()) + 2;
    let x = if con_tipo + ancho(&nombre) <= area.width {
        pon(buffer, area.x, area.y, sensor.tipo.nombre(), tipo) + 2
    } else {
        // El Tipo ya lo dicen el color y la unidad.
        area.x
    };
    let lugar = area.right().saturating_sub(x);
    let nombre = nombre_en(&sensor.nombre, en_la_cifra.origen, lugar);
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
    let corto = format!("Falta {falta}");
    let opciones = [
        completo,
        format!("{corto} ({motivo})"),
        format!("{corto}: va {esta}"),
    ];
    let entra = opciones.into_iter().find(|texto| ancho(texto) <= columnas);
    entra.unwrap_or_else(|| acortar(&corto, columnas))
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
    let cambio = principales.acumulado.cambio(sensor);
    // Al lado van la unidad y el cambio; abajo, la regla, que sale antes que la cifra.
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
        let texto = lectura_en(sensor, lectura, marca, area.width);
        let texto = texto.unwrap_or("…".into());
        let estilo = Style::new().fg(FOSFORO_VIVO).bold();
        pon(buffer, area.x, area.y, &texto, estilo);
        return 1;
    };

    let nivel = principales.nivel;
    let x = cifras(buffer, area.x, area.y, &numero, talla, FOSFORO_VIVO, nivel) + 2;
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
