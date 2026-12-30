//! La lista con todos los Sensores de un Componente, para elegir cuál va en la cifra En
//! grande.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::colores::{CHAPA, CIAN_FOCO, CIEGO, FILA_ACTIVA, TINTA_APOYO, TINTA_FRIA, familia};
use crate::fuente::{Id, Sensor, TipoDeSensor};
use crate::instrumentos;
use crate::lienzo::{SIN_VALOR, acortar, ancho, pon, pon_a_la_derecha};
use crate::lista::{self, Lista};
use crate::marco::titulo;
use crate::minimo::{Minimo, encabezado};
use crate::principales::{Dato, Principales, con_origen, nombre_en};

/// Lo que ocupan, a la derecha del nombre, la unidad y el cambio con sus separaciones.
const DESPUES_DEL_NUMERO: u16 = 8;
/// Qué quiere decir la marca al lado de un Sensor.
pub const EN_SU_PANEL: &str = "■ en su panel";
/// Para la Lectura. Una más larga le saca lugar al nombre.
const NUMERO: u16 = 5;

/// Un Sensor de la lista.
struct Renglon<'a> {
    sensor: &'a Sensor,
    nombre: String,
    origen: Option<&'a str>,
}

struct Grupo<'a> {
    titulo: &'static str,
    renglones: Vec<Renglon<'a>>,
}

/// Los datos por defecto y, después, el resto por Tipo de sensor.
fn grupos<'a>(principales: &Principales<'a>) -> Vec<Grupo<'a>> {
    let propios = principales.sensores();
    let renglon = |sensor: &'a Sensor, nombre: String| Renglon {
        sensor,
        nombre,
        origen: principales.origen(sensor),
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

    /// El ancho en el que ningún nombre se corta, con los bordes.
    pub fn ancho(principales: &Principales) -> u16 {
        let nombres = renglones(principales);
        let nombres = nombres.map(|renglon| ancho(&con_origen(&renglon.nombre, renglon.origen)));
        // El primer 3 es la marca de elegido y la de fijado.
        2 + 3 + nombres.max().unwrap_or(0) + 1 + NUMERO + DESPUES_DEL_NUMERO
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
    pub fn elegido<'a>(&self, principales: &Principales<'a>) -> Option<&'a Sensor> {
        let elegido = self.lista.seleccion()?;
        principales.sensor(elegido)
    }

    /// Donde no se distingue un panel: un renglón por Sensor, sin los títulos de los grupos.
    pub fn dibujar_sin_marco(
        &mut self,
        buffer: &mut Buffer,
        zona: Rect,
        principales: &Principales,
    ) {
        let elegido = self.lista.posicion(&self.filas);
        let mut area = zona;
        if area.height > 1 {
            let texto = format!("▾ {}", cuantos(self.filas.len()));
            encabezado(buffer, area, &texto, elegido, self.filas.len());
            area.y += 1;
            area.height -= 1;
        }
        self.lista.medir(area.height);
        if self.filas.is_empty() {
            let motivo = acortar(sin_sensores(principales), area.width);
            if area.height > 0 {
                pon(buffer, area.x, area.y, &motivo, Style::new().fg(CIEGO));
            }
            return;
        }
        let desde = lista::desde(elegido, self.filas.len(), area.height);
        let renglones: Vec<_> = renglones(principales).collect();
        for ((i, renglon), fila) in renglones.iter().enumerate().skip(desde).zip(area.rows()) {
            let nombre = con_origen(&renglon.nombre, renglon.origen);
            let motivo = principales.motivo_de(renglon.sensor);
            let minimo = Minimo::de_una_lista(&nombre, renglon.sensor, motivo, elegido == Some(i));
            minimo.dibujar(buffer, fila, principales.acumulado);
        }
    }

    /// `lugar` incluye los bordes, ya dibujados.
    pub fn dibujar(
        &mut self,
        buffer: &mut Buffer,
        lugar: Rect,
        principales: &Principales,
        en_la_cifra: Option<&Sensor>,
        en_su_panel: impl Fn(&Sensor) -> bool,
    ) {
        let texto = format!("▾ {}", cuantos(self.filas.len()));
        titulo(buffer, lugar, &texto, &[EN_SU_PANEL], true);
        let area = Rect {
            x: lugar.x + 1,
            y: lugar.y + 1,
            width: lugar.width - 2,
            height: lugar.height - 2,
        };
        self.lista.medir(area.height);
        let ciego = Style::new().fg(CIEGO);
        if self.filas.is_empty() {
            let motivo = acortar(sin_sensores(principales), area.width - 1);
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
        let desde = lista::desde(actual, filas.len(), area.height);
        for ((grupo, renglon), y) in filas[desde..].iter().zip(area.rows()) {
            match renglon {
                Some(renglon) => {
                    let en_la_cifra = en_la_cifra.is_some_and(|s| s.id == renglon.sensor.id);
                    let elegido = esta_elegido(renglon);
                    fila(buffer, y, principales, renglon, elegido, en_la_cifra);
                    if en_su_panel(renglon.sensor) {
                        pon(buffer, y.x + 1, y.y, "■", Style::new().fg(CIAN_FOCO));
                    }
                }
                // Al pie, un título sin nada abajo no dice nada.
                None if y.bottom() == area.bottom() => {}
                None => {
                    let titulo = acortar(grupo, area.width - 1);
                    pon(buffer, y.x + 1, y.y, &titulo, ciego);
                }
            }
        }
        desplazamiento(buffer, area, desde, filas.len());
    }
}

/// Lo que se dice si no hay ninguno.
fn sin_sensores(principales: &Principales) -> &'static str {
    if principales.tarjeta.presente {
        "Este Componente no tiene Sensores"
    } else {
        "Este Componente no está"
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
        let cambio = principales
            .acumulado
            .cambio(sensor)
            .map_or("", |(marca, _)| marca);
        let apoyo = Style::new().fg(TINTA_APOYO);
        pon_a_la_derecha(buffer, area.right() - 1, y, cambio, apoyo);
    }

    let x = area.x + 3;
    let fin = fin.saturating_sub(NUMERO.max(ancho(&numero)) + 1);
    let nombre = nombre_en(&renglon.nombre, renglon.origen, fin.saturating_sub(x));
    let x = pon(buffer, x, y, &nombre, apoyo);
    let nota = "cifra";
    if en_la_cifra && x + 2 + ancho(nota) <= fin {
        pon_a_la_derecha(buffer, fin, y, nota, ciego);
    }
}

/// Qué parte de una lista se ve, sobre el borde derecho de `area`. No dibuja nada si entra
/// entera.
pub fn desplazamiento(buffer: &mut Buffer, area: Rect, desde: usize, filas: usize) {
    let tope = filas.saturating_sub(area.height.into());
    if tope == 0 {
        return;
    }
    let avance = desde as f64 / tope as f64;
    let alto = f64::from(area.height);
    let largo = (alto * alto / filas as f64).round().max(1.0);
    let desde = area.y + (avance * (alto - largo)).round() as u16;
    let estilo = Style::new().fg(TINTA_APOYO).bg(CHAPA);
    for y in desde..desde + largo as u16 {
        pon(buffer, area.right(), y, "█", estilo);
    }
}
