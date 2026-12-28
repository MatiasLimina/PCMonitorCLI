//! La lista con todos los Sensores de un Componente, para elegir cuál va en la cifra En
//! grande.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::colores::{CHAPA, CIEGO, FILA_ACTIVA, TINTA_APOYO, TINTA_FRIA, familia};
use crate::fuente::{Id, Sensor, TipoDeSensor};
use crate::instrumentos;
use crate::lienzo::{SIN_VALOR, acortar, ancho, pon, pon_a_la_derecha};
use crate::lista::Lista;
use crate::marco::titulo;
use crate::principales::{Dato, Principales};

/// Lo que ocupan, a la derecha del nombre, la unidad y el cambio con sus separaciones.
const DESPUES_DEL_NUMERO: u16 = 9;
/// Para la Lectura. Una más larga le saca lugar al nombre.
const NUMERO: u16 = 5;

/// Un Sensor de la lista.
pub struct Renglon<'a> {
    pub sensor: &'a Sensor,
    /// De qué Componente es, si otro tiene un Sensor igual. Pasa con la memoria física y la
    /// virtual.
    pub origen: Option<&'a str>,
    nombre: String,
}

struct Grupo<'a> {
    titulo: &'static str,
    renglones: Vec<Renglon<'a>>,
}

/// Los datos por defecto y, después, el resto por Tipo de sensor.
fn grupos<'a>(principales: &Principales<'a>) -> Vec<Grupo<'a>> {
    let propios = principales.sensores();
    let origen = |sensor: &Sensor| {
        let mut todos = propios.iter();
        let (componente, _) = todos.find(|(_, otro)| otro.id == sensor.id)?;
        let mut iguales = propios
            .iter()
            .filter(|(_, otro)| otro.tipo == sensor.tipo && otro.nombre == sensor.nombre);
        iguales
            .any(|(de, _)| de != componente)
            .then_some(*componente)
    };
    let renglon = |sensor: &'a Sensor, nombre: String| {
        let origen = origen(sensor);
        let nombre = con_origen(&nombre, origen);
        Renglon {
            sensor,
            origen,
            nombre,
        }
    };
    let por_defecto = instrumentos::sensores_por_defecto(principales);
    let primeros = por_defecto.iter().map(|sensor| {
        // Fuera de su grupo, el nombre solo no dice qué mide.
        let nombre = sensor.papel.map_or(sensor.nombre.clone(), |papel| {
            let sensor = Some(*sensor);
            Dato { papel, sensor }.rotulo(principales.tarjeta.clase)
        });
        renglon(sensor, nombre)
    });
    let mut grupos = vec![Grupo {
        titulo: "Datos por defecto",
        renglones: primeros.collect(),
    }];
    let es_del_resto = |sensor: &Sensor| por_defecto.iter().all(|otro| otro.id != sensor.id);
    for tipo in TipoDeSensor::TODOS {
        let sensores = propios.iter().map(|(_, sensor)| *sensor);
        let del_tipo = sensores.filter(|s| s.tipo == tipo && es_del_resto(s));
        grupos.push(Grupo {
            titulo: tipo.nombre(),
            renglones: del_tipo.map(|s| renglon(s, s.nombre.clone())).collect(),
        });
    }
    grupos.retain(|grupo| !grupo.renglones.is_empty());
    grupos
}

fn renglones<'a>(principales: &Principales<'a>) -> impl Iterator<Item = Renglon<'a>> {
    grupos(principales).into_iter().flat_map(|g| g.renglones)
}

fn ids(principales: &Principales) -> Vec<Id> {
    renglones(principales)
        .map(|r| r.sensor.id.clone())
        .collect()
}

/// El nombre de un Sensor y, si hace falta para distinguirlo, el de su Componente.
pub fn con_origen(nombre: &str, origen: Option<&str>) -> String {
    match origen {
        Some(origen) => format!("{nombre} ({origen})"),
        None => nombre.into(),
    }
}

/// "1 Sensor", "2 Sensores".
pub fn cuantos(cantidad: usize) -> String {
    let nombre = if cantidad == 1 { "Sensor" } else { "Sensores" };
    format!("{cantidad} {nombre}")
}

/// Está abierto mientras existe.
pub struct Desplegable {
    lista: Lista<Id>,
    /// Los de la última Instantánea, en el orden en que se ven.
    filas: Vec<Id>,
}

impl Desplegable {
    /// Empieza parado en el Sensor de la cifra.
    pub fn new(principales: &Principales, en_la_cifra: Option<&Sensor>) -> Self {
        let mut lista = Lista::default();
        if let Some(sensor) = en_la_cifra {
            lista.seleccionar(sensor.id.clone());
        }
        let filas = ids(principales);
        // Si no está en la lista, en el primero.
        lista.actualizar(&[], &filas);
        Self { lista, filas }
    }

    /// Hay una Instantánea nueva: lo elegido sigue elegido aunque cambie de renglón.
    pub fn actualizar(&mut self, principales: &Principales) {
        let filas = ids(principales);
        self.lista.actualizar(&self.filas, &filas);
        self.filas = filas;
    }

    pub fn tecla(&mut self, tecla: KeyCode) {
        self.lista.tecla(tecla, &self.filas);
    }

    /// `None` si no hay Sensores.
    pub fn elegido<'a>(&self, principales: &Principales<'a>) -> Option<Renglon<'a>> {
        let elegido = self.lista.seleccion()?;
        renglones(principales).find(|r| r.sensor.id == *elegido)
    }

    /// `lugar` incluye los bordes, ya dibujados.
    pub fn dibujar(
        &mut self,
        buffer: &mut Buffer,
        lugar: Rect,
        principales: &Principales,
        en_la_cifra: Option<&Sensor>,
    ) {
        let texto = format!("▾ {}", cuantos(self.filas.len()));
        titulo(buffer, lugar, &texto, &[], true);
        let area = Rect {
            x: lugar.x + 1,
            y: lugar.y + 1,
            width: lugar.width - 2,
            height: lugar.height - 2,
        };
        self.lista.medir(area.height);
        let ciego = Style::new().fg(CIEGO);
        if self.filas.is_empty() {
            let motivo = if principales.tarjeta.presente {
                "Este Componente no tiene Sensores"
            } else {
                "Este Componente no está"
            };
            let motivo = acortar(motivo, area.width - 1);
            pon(buffer, area.x + 1, area.y, &motivo, ciego);
            return;
        }

        let grupos = grupos(principales);
        // `None` es el título del grupo.
        let filas: Vec<_> = grupos
            .iter()
            .flat_map(|grupo| {
                let renglones = grupo.renglones.iter().map(Some);
                let filas = std::iter::once(None).chain(renglones);
                filas.map(|renglon| (grupo.titulo, renglon))
            })
            .collect();
        let elegido = self.lista.seleccion();
        let esta_elegido = |renglon: &Renglon| Some(&renglon.sensor.id) == elegido;
        let actual = filas.iter().position(|(_, r)| r.is_some_and(esta_elegido));
        // El elegido queda en el medio, salvo cerca de las puntas.
        let alto = usize::from(area.height);
        let tope = filas.len().saturating_sub(alto);
        let desde = actual.unwrap_or(0).saturating_sub(alto / 2).min(tope);
        for ((grupo, renglon), y) in filas[desde..].iter().zip(area.rows()) {
            match renglon {
                Some(renglon) => {
                    let en_la_cifra = en_la_cifra.is_some_and(|s| s.id == renglon.sensor.id);
                    let elegido = esta_elegido(renglon);
                    fila(buffer, y, principales, renglon, elegido, en_la_cifra);
                }
                // Al pie, un título sin nada abajo no dice nada.
                None if y.bottom() == area.bottom() => {}
                None => {
                    let titulo = acortar(grupo, area.width - 1);
                    pon(buffer, y.x + 1, y.y, &titulo, ciego);
                }
            }
        }
        if tope > 0 {
            let borde = Rect {
                x: area.right(),
                width: 1,
                ..area
            };
            desplazamiento(buffer, borde, desde as f64 / tope as f64, filas.len());
        }
    }
}

fn fila(
    buffer: &mut Buffer,
    area: Rect,
    principales: &Principales,
    renglon: &Renglon,
    elegido: bool,
    en_la_cifra: bool,
) {
    let y = area.y;
    let sensor = renglon.sensor;
    let mut apoyo = Style::new().fg(TINTA_APOYO);
    if elegido {
        buffer.set_style(area, Style::new().bg(FILA_ACTIVA));
        apoyo = apoyo.fg(TINTA_FRIA).bold();
        pon(buffer, area.x, y, "►", apoyo);
    }
    let (numero, color) = match sensor.lectura {
        Some(lectura) => (sensor.tipo.numero(lectura), familia(sensor.tipo).vivo),
        None => (SIN_VALOR.into(), CIEGO),
    };
    let fin = area.right().saturating_sub(DESPUES_DEL_NUMERO);
    let ciego = Style::new().fg(CIEGO);
    pon_a_la_derecha(buffer, fin, y, &numero, Style::new().fg(color).bold());
    if sensor.lectura.is_some() {
        pon(buffer, fin + 1, y, sensor.tipo.unidad(), ciego);
        let cambio = principales.cambio(sensor).map_or("", |(marca, _)| marca);
        let apoyo = Style::new().fg(TINTA_APOYO);
        pon_a_la_derecha(buffer, area.right() - 1, y, cambio, apoyo);
    }

    let x = area.x + 2;
    let fin = fin.saturating_sub(NUMERO.max(ancho(&numero)) + 1);
    let nombre = acortar(&renglon.nombre, fin.saturating_sub(x));
    let x = pon(buffer, x, y, &nombre, apoyo);
    let nota = "cifra";
    if en_la_cifra && x + 2 + ancho(nota) <= fin {
        pon_a_la_derecha(buffer, fin, y, nota, ciego);
    }
}

/// Qué parte de la lista se ve, sobre el borde. `avance` va de 0 a 1.
fn desplazamiento(buffer: &mut Buffer, borde: Rect, avance: f64, filas: usize) {
    let alto = f64::from(borde.height);
    let largo = (alto * alto / filas as f64).round().max(1.0);
    let desde = borde.y + (avance * (alto - largo)).round() as u16;
    let estilo = Style::new().fg(TINTA_APOYO).bg(CHAPA);
    for y in desde..desde + largo as u16 {
        pon(buffer, borde.x, y, "█", estilo);
    }
}
