//! Vista Tablero: un panel por Componente, solo con sus datos principales.

use std::cmp::Ordering;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};

use crate::acumulado::Acumulado;
use crate::colores::{
    CHAPA, CIEGO, FOSFORO_VIVO, GRAFITO, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO, familia,
};
use crate::fuente::{ClaseDeComponente, Componente, Id, Instantanea, Limitacion, Papel, Sensor};
use crate::lienzo::{
    SIN_VALOR, Talla, aclarar_borde, acortar, ancho, cifras, pon, pon_a_la_derecha, vigas,
};

/// El tablero se reparte en estas columnas.
const COLUMNAS: u16 = 12;
/// Lo que hay al abrir, si la PC lo tiene: la clase y cuántas columnas ocupa.
const ACOMODO_INICIAL: [(ClaseDeComponente, u16); 2] =
    [(ClaseDeComponente::Gpu, 4), (ClaseDeComponente::Cpu, 6)];
/// Desde este tamaño entra la disposición completa.
const ANCHO_COMPLETO: u16 = 120;
const ALTO_COMPLETO: u16 = 34;
/// El lugar de las tarjetas de los Componentes, al pie.
const ALTO_DE_TARJETAS: u16 = 5;
/// Con menos que esto no se distingue ningún panel.
const TABLERO_MINIMO: (u16, u16) = (36, 5);

/// Los datos principales de una clase, en orden. El primero va en la cifra. Las demás
/// clases todavía no tienen panel.
fn principales(clase: ClaseDeComponente) -> &'static [Papel] {
    match clase {
        ClaseDeComponente::Gpu => &[
            Papel::Temperatura,
            Papel::Uso,
            Papel::Ventilador,
            Papel::Consumo,
            Papel::MemoriaUsada,
        ],
        ClaseDeComponente::Cpu => &[
            Papel::Temperatura,
            Papel::Uso,
            Papel::VentiladorDeCpu,
            Papel::Consumo,
            Papel::Reloj,
        ],
        _ => &[],
    }
}

/// Un Componente en el tablero. Sigue en su lugar aunque el Componente no esté.
struct Panel {
    componente: Id,
    clase: ClaseDeComponente,
    nombre: String,
    columnas: u16,
}

pub struct Tablero {
    paneles: Vec<Panel>,
    /// Posición en `paneles`.
    foco: usize,
    /// Lo que falta del acomodo inicial porque su Componente todavía no apareció.
    por_ubicar: Vec<(ClaseDeComponente, u16)>,
}

impl Default for Tablero {
    fn default() -> Self {
        Self {
            paneles: Vec::new(),
            foco: 0,
            por_ubicar: ACOMODO_INICIAL.into(),
        }
    }
}

impl Tablero {
    /// Incorpora los Componentes de una Instantánea nueva.
    pub fn actualizar(&mut self, componentes: &[Componente]) {
        let estaba_vacio = self.paneles.is_empty();
        self.por_ubicar.retain(|&(clase, columnas)| {
            let Some(componente) = componentes.iter().find(|c| c.clase == clase) else {
                return true;
            };
            self.paneles.push(Panel {
                componente: componente.id.clone(),
                clase,
                nombre: componente.nombre.trim().into(),
                columnas,
            });
            false
        });
        if estaba_vacio {
            let cpu = |panel: &Panel| panel.clase == ClaseDeComponente::Cpu;
            self.foco = self.paneles.iter().position(cpu).unwrap_or(0);
        }
    }

    pub fn tecla(&mut self, tecla: KeyCode) {
        let Some(ultimo) = self.paneles.len().checked_sub(1) else {
            return;
        };
        self.foco = match tecla {
            KeyCode::Tab if self.foco == ultimo => 0,
            KeyCode::BackTab if self.foco == 0 => ultimo,
            KeyCode::Tab | KeyCode::Right | KeyCode::Down => (self.foco + 1).min(ultimo),
            KeyCode::BackTab | KeyCode::Left | KeyCode::Up => self.foco.saturating_sub(1),
            _ => self.foco,
        };
    }

    pub fn dibujar(
        &self,
        frame: &mut Frame,
        area: Rect,
        instantanea: &Instantanea,
        acumulado: &Acumulado,
    ) {
        let ventana = frame.area();
        let completo = ventana.width >= ANCHO_COMPLETO && ventana.height >= ALTO_COMPLETO;
        let buffer = frame.buffer_mut();
        if area.height > 1 {
            self.teclas(buffer, area);
        }
        let pie = 1 + if completo { ALTO_DE_TARJETAS } else { 0 };
        let zona = Rect {
            height: area.height.saturating_sub(pie),
            ..area
        };
        if zona.width < TABLERO_MINIMO.0 || zona.height < TABLERO_MINIMO.1 {
            let aviso = "Falta lugar: agrandá la ventana";
            pon(buffer, area.x, area.y, aviso, Style::new().fg(TINTA_FRIA));
            return;
        }

        let lugares = self.ubicar(zona, completo);
        let bordes: Vec<_> = std::iter::once(zona).chain(lugares.clone()).collect();
        vigas(buffer, &bordes);
        if let Some(lugar) = lugares.get(self.foco) {
            aclarar_borde(buffer, *lugar, TINTA_APOYO);
        }
        for (i, (panel, lugar)) in self.paneles.iter().zip(&lugares).enumerate() {
            let enfocado = i == self.foco;
            panel.titulo(buffer, *lugar, i + 1, enfocado);
            let interior = Interior {
                panel,
                enfocado,
                instantanea,
                acumulado,
            };
            interior.dibujar(buffer, *lugar);
        }
        self.espacio_libre(buffer, zona, &lugares);
    }

    /// El rectángulo de cada panel. Los vecinos comparten el borde.
    fn ubicar(&self, zona: Rect, completo: bool) -> Vec<Rect> {
        let columna = |n: u16| zona.x + redondear(n * (zona.width - 1), COLUMNAS);
        let alto = if completo {
            redondear((zona.height - 1) * 3, 5) + 1
        } else {
            zona.height
        };
        let mut desde = 0;
        let ubicar = |panel: &Panel| {
            let (x, fin) = (columna(desde), columna(desde + panel.columnas));
            desde += panel.columnas;
            Rect::new(x, zona.y, fin - x + 1, alto)
        };
        self.paneles.iter().map(ubicar).collect()
    }

    /// Un cartel en lo que queda debajo de los paneles.
    fn espacio_libre(&self, buffer: &mut Buffer, zona: Rect, lugares: &[Rect]) {
        let desde = lugares.first().map_or(zona.y, |lugar| lugar.bottom() - 1);
        let alto = zona.bottom() - desde;
        if alto < 5 {
            return;
        }
        let texto = if lugares.is_empty() {
            "El tablero está vacío"
        } else {
            "Espacio libre"
        };
        let x = zona.x + (zona.width - ancho(texto)) / 2;
        pon(
            buffer,
            x,
            desde + (alto - 1) / 2,
            texto,
            Style::new().fg(TINTA_APOYO),
        );
    }

    fn teclas(&self, buffer: &mut Buffer, area: Rect) {
        let y = area.bottom() - 1;
        let mut x = area.x + 1;
        let panel = (self.paneles.len() > 1).then_some(("Tab", "panel"));
        let resto = [("/", "Sensores"), ("r", "Mín/Máx"), ("q", "salir")];
        for (tecla, accion) in panel.into_iter().chain(resto) {
            if x + ancho(tecla) + ancho(accion) + 3 > area.right() {
                return;
            }
            let placa = Style::new().fg(TINTA_MANDO).bg(CHAPA).bold();
            x = pon(buffer, x, y, &format!(" {tecla} "), placa);
            x = pon(buffer, x + 1, y, accion, Style::new().fg(TINTA_APOYO)) + 2;
        }
    }
}

/// `a / b` al entero más cercano.
fn redondear(a: u16, b: u16) -> u16 {
    (a + b / 2) / b
}

impl Panel {
    /// Va grabado en la viga. El del foco lleva `►` y los colores invertidos.
    fn titulo(&self, buffer: &mut Buffer, lugar: Rect, numero: usize, enfocado: bool) {
        let nombre = acortar(
            &format!("{numero} {}", self.nombre),
            lugar.width.saturating_sub(6),
        );
        let (marca, estilo) = if enfocado {
            ("►", Style::new().fg(GRAFITO).bg(TINTA_APOYO))
        } else {
            (" ", Style::new().fg(TINTA_FRIA).bg(CHAPA))
        };
        let texto = format!("{marca}{nombre} ");
        let fin = pon(buffer, lugar.x + 2, lugar.y, &texto, estilo.bold());
        let clase = format!(" {} ", self.clase.nombre());
        if fin + ancho(&clase) + 3 < lugar.right() {
            let estilo = Style::new().fg(TINTA_APOYO).bg(CHAPA);
            pon_a_la_derecha(buffer, lugar.right() - 2, lugar.y, &clase, estilo);
        }
    }
}

/// Un dato principal. El Sensor falta si no está en la Instantánea.
#[derive(Clone, Copy)]
struct Dato<'a> {
    papel: Papel,
    sensor: Option<&'a Sensor>,
}

impl<'a> Dato<'a> {
    /// El Sensor con su Lectura actual, si la tiene.
    fn vivo(self) -> Option<(&'a Sensor, f64)> {
        let sensor = self.sensor?;
        Some((sensor, sensor.lectura?))
    }

    fn rotulo(self) -> String {
        let nombre = self.sensor.map(|sensor| sensor.nombre.as_str());
        match (self.papel, nombre) {
            // Es de otro Componente: dice quién lo mide.
            (Papel::VentiladorDeCpu, _) => "Ventilador (Super I/O)".into(),
            (_, None) => sin_sensor(self.papel).into(),
            // El nombre y la unidad ya dicen qué es.
            (Papel::Ventilador | Papel::MemoriaUsada, Some(nombre)) => nombre.into(),
            (papel, Some(nombre)) => format!("{} {nombre}", sin_sensor(papel)),
        }
    }
}

/// Cómo se nombra un dato principal cuando no hay un Sensor que lo haga.
fn sin_sensor(papel: Papel) -> &'static str {
    match papel {
        Papel::Temperatura => "Temperatura",
        Papel::Uso => "Carga",
        Papel::Ventilador | Papel::VentiladorDeCpu => "Ventilador",
        Papel::ControlDeVentilador | Papel::ControlDeVentiladorDeCpu => "Control",
        Papel::Consumo => "Consumo",
        Papel::Reloj => "Reloj",
        Papel::MemoriaUsada => "Memoria usada",
        Papel::MemoriaDisponible => "Memoria disponible",
        Papel::LecturaDeDisco => "Lectura",
        Papel::EscrituraDeDisco => "Escritura",
    }
}

/// Un panel por dentro, con lo que hace falta para dibujarlo.
struct Interior<'a> {
    panel: &'a Panel,
    enfocado: bool,
    instantanea: &'a Instantanea,
    acumulado: &'a Acumulado,
}

impl<'a> Interior<'a> {
    /// El diseño depende del tamaño, nunca del foco: al enfocar cambia solo la luz.
    fn dibujar(&self, buffer: &mut Buffer, lugar: Rect) {
        let margen = if lugar.width >= 46 { 2 } else { 1 };
        let area = Rect {
            x: lugar.x + 1 + margen,
            y: lugar.y + 1,
            width: lugar.width.saturating_sub(2 + 2 * margen),
            height: lugar.height.saturating_sub(2),
        };
        let papeles = principales(self.panel.clase).iter();
        let mut datos: Vec<_> = papeles.map(|papel| self.dato(*papel)).collect();
        let mut vivos = datos.iter().enumerate();
        let primero = vivos.find_map(|(i, dato)| Some((i, dato.vivo()?)));
        let Some((en_la_cifra, (sensor, lectura))) = primero else {
            self.filas(buffer, area, &datos, None);
            return;
        };
        let falta = (en_la_cifra > 0).then(|| datos[0]);
        let cifra = datos.remove(en_la_cifra);

        let aire = u16::from(area.height >= 14);
        let reservado = |talla: Talla| self.ancho_reservado(sensor, lectura, talla) + 8;
        let filas = datos.len() as u16;
        // Hasta la regla inclusive.
        let alto_mediano = aire + 1 + Talla::MEDIANA.alto() + aire + 1;
        let alto_chico = aire + 1 + Talla::CHICA.alto() + 1;
        let (talla, alto) =
            if reservado(Talla::MEDIANA) <= area.width && alto_mediano + filas < area.height {
                (Talla::MEDIANA, alto_mediano)
            } else if reservado(Talla::CHICA) <= area.width && alto_chico < area.height {
                (Talla::CHICA, alto_chico)
            } else {
                datos.insert(0, cifra);
                self.filas(buffer, area, &datos, Some(sensor));
                return;
            };

        let y = area.y + aire;
        let mut rotulo = cifra.rotulo();
        if let Some(falta) = falta {
            let nombre = sin_sensor(falta.papel).to_lowercase();
            rotulo = format!("{rotulo}, falta la {nombre}");
        }
        let tinta = if self.enfocado {
            TINTA_FRIA
        } else {
            TINTA_APOYO
        };
        let rotulo = acortar(&rotulo, area.width);
        pon(buffer, area.x, y, &rotulo, Style::new().fg(tinta));
        let color = if self.enfocado {
            FOSFORO_VIVO
        } else {
            familia(sensor.tipo).apagado
        };
        let numero = sensor.tipo.numero(lectura);
        let x = cifras(buffer, area.x, y + 1, &numero, talla, color) + 1;
        let abajo = y + talla.alto();
        let apoyo = Style::new().fg(TINTA_APOYO);
        pon(buffer, x, abajo - 1, sensor.tipo.unidad(), apoyo);
        let cambio = self.cambio(sensor);
        let texto = match &cambio {
            Some((marca, cuanto)) if x + 2 + ancho(cuanto) <= area.right() => {
                format!("{marca} {cuanto}")
            }
            Some((marca, _)) => (*marca).into(),
            None => String::new(),
        };
        pon(buffer, x, abajo, &texto, apoyo.bold());

        let y = area.y + alto - 1;
        self.regla_larga(
            buffer,
            Rect {
                y,
                height: 1,
                ..area
            },
            sensor,
            lectura,
        );
        // Un renglón de aire, si sobra.
        let desde = alto + u16::from(alto + 1 + filas <= area.height);
        let resto = Rect {
            y: area.y + desde,
            height: area.height - desde,
            ..area
        };
        self.filas(buffer, resto, &datos, None);
    }

    fn dato(&self, papel: Papel) -> Dato<'a> {
        let componentes = &self.instantanea.componentes;
        let sensor = if papel == Papel::VentiladorDeCpu {
            let mut placas = componentes
                .iter()
                .filter(|c| c.clase == ClaseDeComponente::PlacaMadre);
            placas.find_map(|placa| con_papel(placa, papel))
        } else {
            let mut componentes = componentes.iter();
            componentes
                .find(|c| c.id == self.panel.componente)
                .and_then(|c| con_papel(c, papel))
        };
        Dato { papel, sensor }
    }

    /// Por qué un dato no tiene Lectura.
    fn motivo(&self, papel: Papel) -> &'static str {
        let limitaciones = &self.instantanea.limitaciones;
        let vigente = |codigo| limitaciones.iter().any(|l| l.codigo == codigo);
        if !usa_el_driver(self.panel.clase, papel) {
            "sin Lectura"
        } else if vigente(Limitacion::SIN_ADMIN) {
            // El driver también pide permisos.
            "sin permisos"
        } else if vigente(Limitacion::DRIVER_NO_INSTALADO) {
            "falta PawnIO"
        } else if vigente(Limitacion::DRIVER_NO_RESPONDE) {
            "PawnIO no responde"
        } else {
            "sin Lectura"
        }
    }

    /// El ancho no cambia porque la Lectura gane o pierda un dígito dentro de lo visto.
    fn ancho_reservado(&self, sensor: &Sensor, lectura: f64, talla: Talla) -> u16 {
        let extremos = self.acumulado.min_max(&sensor.id);
        let (min, max) = extremos.map_or((lectura, lectura), |e| (e.min, e.max));
        let anchos = [min, max, lectura].map(|v| talla.ancho_de(&sensor.tipo.numero(v)));
        anchos.into_iter().max().unwrap_or(0)
    }

    /// Hacia dónde cambió la Lectura y cuánto, con la precisión que se muestra. `None`
    /// si no hay con qué comparar.
    fn cambio(&self, sensor: &Sensor) -> Option<(&'static str, String)> {
        let visible = |lectura| sensor.tipo.numero(lectura).parse::<f64>().ok();
        let mut recientes = self.acumulado.recientes(&sensor.id);
        let actual = visible(recientes.next()??)?;
        let anterior = visible(recientes.next()??)?;
        let cuanto = sensor.tipo.numero((actual - anterior).abs());
        Some(match actual.partial_cmp(&anterior)? {
            Ordering::Greater => ("↑", cuanto),
            Ordering::Less => ("↓", cuanto),
            Ordering::Equal => ("=", "igual".into()),
        })
    }

    /// Una fila por dato. `encendido` es el Sensor que ocupa el lugar de la cifra
    /// cuando no hay espacio para dibujarla.
    fn filas(&self, buffer: &mut Buffer, area: Rect, datos: &[Dato], encendido: Option<&Sensor>) {
        let rotulos: Vec<_> = datos.iter().map(|dato| dato.rotulo()).collect();
        let columna = rotulos.iter().map(|r| ancho(r)).max().unwrap_or(0) + 1;
        for ((dato, rotulo), y) in datos.iter().zip(&rotulos).zip(area.y..area.bottom()) {
            let renglon = Rect {
                y,
                height: 1,
                ..area
            };
            let es_la_cifra = encendido.is_some_and(|s| Some(&s.id) == dato.sensor.map(|s| &s.id));
            self.fila(
                buffer,
                renglon,
                *dato,
                rotulo,
                columna,
                es_la_cifra && self.enfocado,
            );
        }
    }

    fn fila(
        &self,
        buffer: &mut Buffer,
        area: Rect,
        dato: Dato,
        rotulo: &str,
        columna: u16,
        encendida: bool,
    ) {
        let (y, fin) = (area.y, area.right());
        let apoyo = Style::new().fg(TINTA_APOYO);
        let ciego = Style::new().fg(CIEGO);
        // Rótulo, Lectura, unidad, cambio y una regla de al menos ocho columnas.
        let entera = area.width >= columna + 23;
        let Some((sensor, lectura)) = dato.vivo() else {
            let motivo = self.motivo(dato.papel);
            if entera {
                pon(buffer, area.x, y, rotulo, apoyo);
                pon_a_la_derecha(buffer, area.x + columna + 7, y, SIN_VALOR, ciego.bold());
                let lugar = area.width - columna - 8;
                pon(
                    buffer,
                    area.x + columna + 8,
                    y,
                    &acortar(motivo, lugar),
                    ciego,
                );
            } else {
                // La raya y el motivo mandan sobre el nombre.
                let texto = acortar(&format!("{SIN_VALOR} {motivo}"), area.width);
                let lugar = area.width.saturating_sub(ancho(&texto) + 1);
                pon(buffer, area.x, y, &acortar(rotulo, lugar), apoyo);
                pon_a_la_derecha(buffer, fin, y, &texto, ciego);
            }
            return;
        };

        let color = if encendida {
            FOSFORO_VIVO
        } else {
            familia(sensor.tipo).vivo
        };
        let valor = Style::new().fg(color).bold();
        let numero = sensor.tipo.numero(lectura);
        let unidad = sensor.tipo.unidad();
        let cambio = self.cambio(sensor).map_or(" ", |(marca, _)| marca);
        if entera {
            let x = area.x + columna;
            pon(buffer, area.x, y, rotulo, apoyo);
            pon_a_la_derecha(buffer, x + 7, y, &numero, valor);
            pon(buffer, x + 8, y, unidad, ciego);
            pon(buffer, x + 13, y, cambio, apoyo.bold());
            let regla = Rect {
                x: x + 15,
                width: area.width - columna - 15,
                ..area
            };
            self.regla(buffer, regla, sensor, lectura, color);
        } else {
            let ocupa = ancho(&numero) + ancho(unidad) + 3;
            let lugar = area.width.saturating_sub(ocupa + 1);
            pon(buffer, area.x, y, &acortar(rotulo, lugar), apoyo);
            let x = pon(buffer, fin.saturating_sub(ocupa), y, &numero, valor);
            pon(buffer, x + 1, y, unidad, ciego);
            pon_a_la_derecha(buffer, fin, y, cambio, apoyo.bold());
        }
    }

    /// La regla con el Mín y el Máx escritos a los costados.
    fn regla_larga(&self, buffer: &mut Buffer, area: Rect, sensor: &Sensor, lectura: f64) {
        let Some(extremos) = self.acumulado.min_max(&sensor.id) else {
            return;
        };
        let con_nombre = area.width >= 40;
        let texto = |nombre: &str, valor| {
            let numero = sensor.tipo.numero(valor);
            if con_nombre {
                format!("{nombre} {numero}")
            } else {
                numero
            }
        };
        let (min, max) = (texto("Mín", extremos.min), texto("Máx", extremos.max));
        let ciego = Style::new().fg(CIEGO);
        let x = pon(buffer, area.x, area.y, &min, ciego) + 1;
        pon_a_la_derecha(buffer, area.right(), area.y, &max, ciego);
        let fin = area.right().saturating_sub(ancho(&max) + 1);
        let color = if self.enfocado {
            FOSFORO_VIVO
        } else {
            familia(sensor.tipo).vivo
        };
        let regla = Rect {
            x,
            width: fin.saturating_sub(x),
            ..area
        };
        self.regla(buffer, regla, sensor, lectura, color);
    }

    /// Del Mín al Máx. El bloque lleno es la Lectura; la estela, las anteriores.
    fn regla(&self, buffer: &mut Buffer, area: Rect, sensor: &Sensor, lectura: f64, color: Color) {
        let Some(extremos) = self.acumulado.min_max(&sensor.id) else {
            return;
        };
        if area.width < 6 {
            return;
        }
        let tonos = familia(sensor.tipo);
        let marcas = area.width - 2;
        let riel = Style::new().fg(tonos.riel);
        pon(buffer, area.x, area.y, "├", riel);
        let puntos = "·".repeat(marcas.into());
        pon(buffer, area.x + 1, area.y, &puntos, riel.bg(tonos.pista));
        pon(buffer, area.right() - 1, area.y, "┤", riel);

        let recorrido = extremos.max - extremos.min;
        let columna = |valor: f64| {
            let parte = if recorrido > 0.0 {
                (valor - extremos.min) / recorrido
            } else {
                0.5
            };
            area.x + 1 + (parte * f64::from(marcas - 1)).round() as u16
        };
        let anteriores: Vec<_> = self.acumulado.recientes(&sensor.id).skip(1).collect();
        let estela = Style::new().fg(tonos.medio).bg(tonos.pista);
        // De la más vieja a la más nueva, para que la nueva quede encima.
        for (edad, valor) in anteriores.into_iter().enumerate().rev() {
            // Después de reiniciar Mín y Máx puede haber quedado afuera.
            let Some(valor) = valor.filter(|v| (extremos.min..=extremos.max).contains(v)) else {
                continue;
            };
            let bloque = match edad {
                0 | 1 => "▓",
                2 | 3 => "▒",
                _ => "░",
            };
            pon(buffer, columna(valor), area.y, bloque, estela);
        }
        pon(
            buffer,
            columna(lectura),
            area.y,
            "█",
            Style::new().fg(color),
        );
    }
}

/// El primer Sensor con ese papel, del Componente o de un subcomponente.
fn con_papel(componente: &Componente, papel: Papel) -> Option<&Sensor> {
    let propio = componente.sensores.iter().find(|s| s.papel == Some(papel));
    propio.or_else(|| {
        let mut subcomponentes = componente.subcomponentes.iter();
        subcomponentes.find_map(|c| con_papel(c, papel))
    })
}

/// Si la Fuente necesita PawnIO para ese dato del panel. Del CPU, todo menos la Carga,
/// que la da Windows. La GPU informa por su propio driver.
fn usa_el_driver(clase: ClaseDeComponente, papel: Papel) -> bool {
    clase == ClaseDeComponente::Cpu && papel != Papel::Uso
}
