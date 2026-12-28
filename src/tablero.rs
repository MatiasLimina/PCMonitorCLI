//! Vista Tablero: un panel por Componente, solo con sus datos principales.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::acumulado::Acumulado;
use crate::colores::{
    CHAPA, CIEGO, FOSFORO_VIVO, GRAFITO, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO, familia,
};
use crate::fuente::{ClaseDeComponente, Instantanea, Papel, Sensor};
use crate::lienzo::{
    SIN_VALOR, Talla, aclarar_borde, acortar, ancho, cifras, pon, pon_a_la_derecha, vigas,
};
use crate::principales::{Dato, Principales, sin_sensor};
use crate::tarjetas::{Tarjeta, Tarjetas};

/// El tablero se reparte en estas columnas.
const COLUMNAS: u16 = 12;
/// Lo que hay al abrir, si la PC lo tiene: la clase y cuántas columnas ocupa.
const ACOMODO_INICIAL: [(ClaseDeComponente, u16); 2] =
    [(ClaseDeComponente::Gpu, 4), (ClaseDeComponente::Cpu, 6)];
/// Las que ocupa un panel que se trae con su número.
const AL_TRAER: u16 = 4;
/// Desde este tamaño entra la disposición completa.
const ANCHO_COMPLETO: u16 = 120;
const ALTO_COMPLETO: u16 = 34;
/// Con menos que esto no se distingue ningún panel.
const TABLERO_MINIMO: (u16, u16) = (36, 5);
/// Con más de una fila de paneles, lo que necesita cada una: hasta cinco datos y los
/// bordes.
const ALTO_DE_FILA: u16 = 7;

/// Un Componente en el tablero. Sigue en su lugar aunque el Componente no esté.
struct Panel {
    /// La posición de su tarjeta.
    tarjeta: usize,
    columnas: u16,
}

pub struct Tablero {
    paneles: Vec<Panel>,
    /// Posición en `paneles`.
    foco: usize,
    /// Lo que falta del acomodo inicial porque su Componente todavía no apareció.
    por_ubicar: Vec<(ClaseDeComponente, u16)>,
    /// Cuántas filas de paneles entran en la ventana, según el último dibujo.
    filas_que_entran: u16,
    /// Por qué la última tecla no hizo nada.
    aviso: Option<&'static str>,
}

impl Default for Tablero {
    fn default() -> Self {
        Self {
            paneles: Vec::new(),
            foco: 0,
            por_ubicar: ACOMODO_INICIAL.into(),
            filas_que_entran: u16::MAX,
            aviso: None,
        }
    }
}

impl Tablero {
    /// Ubica lo que faltaba del acomodo inicial, si ya tiene tarjeta.
    pub fn actualizar(&mut self, tarjetas: &Tarjetas) {
        let estaba_vacio = self.paneles.is_empty();
        for (clase, columnas) in std::mem::take(&mut self.por_ubicar) {
            match tarjetas.primera_de(clase) {
                None => self.por_ubicar.push((clase, columnas)),
                Some(tarjeta) if self.entra(columnas) => {
                    self.paneles.push(Panel { tarjeta, columnas });
                }
                // El usuario ya ocupó ese lugar con otros.
                Some(_) => {}
            }
        }
        if estaba_vacio {
            let cpu = |p: &Panel| tarjetas.tarjeta(p.tarjeta).clase == ClaseDeComponente::Cpu;
            self.foco = self.paneles.iter().position(cpu).unwrap_or(0);
        }
    }

    /// Para mostrar en la cabecera hasta la próxima tecla.
    pub fn aviso(&self) -> Option<&'static str> {
        self.aviso
    }

    /// Lleva el foco al panel de esa tarjeta. Si no está, lo suma al final.
    fn traer(&mut self, tarjeta: usize) {
        if let Some(panel) = self.paneles.iter().position(|p| p.tarjeta == tarjeta) {
            self.foco = panel;
        } else if self.entra(AL_TRAER) {
            self.foco = self.paneles.len();
            self.paneles.push(Panel {
                tarjeta,
                columnas: AL_TRAER,
            });
        } else {
            self.aviso = Some("No entra otro panel: agrandá la ventana");
        }
    }

    /// Si queda lugar para un panel más, de ese ancho.
    fn entra(&self, columnas: u16) -> bool {
        let anchos = self.paneles.iter().map(|p| p.columnas);
        let lugares = repartir(anchos.chain([columnas]));
        cantidad_de_filas(&lugares) <= self.filas_que_entran
    }

    pub fn tecla(&mut self, tecla: KeyCode, tarjetas: &Tarjetas) {
        self.aviso = None;
        if let KeyCode::Char(numero @ '1'..='9') = tecla {
            let posicion = numero as usize - '1' as usize;
            if posicion < tarjetas.cantidad() {
                self.traer(posicion);
            }
            return;
        }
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
        &mut self,
        frame: &mut Frame,
        area: Rect,
        tarjetas: &Tarjetas,
        instantanea: &Instantanea,
        acumulado: &Acumulado,
    ) {
        let ventana = frame.area();
        let completo = ventana.width >= ANCHO_COMPLETO && ventana.height >= ALTO_COMPLETO;
        let buffer = frame.buffer_mut();
        if area.height > 1 {
            self.teclas(buffer, area, tarjetas.cantidad());
        }
        let alto_de_tarjetas = if completo { tarjetas.alto() } else { 0 };
        let zona = Rect {
            height: area.height.saturating_sub(1 + alto_de_tarjetas),
            ..area
        };
        // Con muchas Limitaciones puede no quedar lugar ni para las tarjetas.
        if completo && area.height > alto_de_tarjetas {
            let pie = Rect {
                y: zona.bottom(),
                height: alto_de_tarjetas,
                ..area
            };
            tarjetas.dibujar(
                buffer,
                pie,
                self.paneles.get(self.foco).map(|p| p.tarjeta),
                |tarjeta| self.paneles.iter().any(|p| p.tarjeta == tarjeta),
                instantanea,
                acumulado,
            );
        }
        // Las filas vecinas comparten el borde.
        self.filas_que_entran = (zona.height.saturating_sub(1) / (ALTO_DE_FILA - 1)).max(1);
        let reparto = repartir(self.paneles.iter().map(|p| p.columnas));
        let entran = cantidad_de_filas(&reparto) <= self.filas_que_entran;
        if zona.width < TABLERO_MINIMO.0 || zona.height < TABLERO_MINIMO.1 || !entran {
            let aviso = "Falta lugar: agrandá la ventana";
            pon(buffer, area.x, area.y, aviso, Style::new().fg(TINTA_FRIA));
            return;
        }

        let (lugares, libre) = self.ubicar(zona, completo, &reparto);
        let bordes: Vec<_> = std::iter::once(zona).chain(lugares.clone()).collect();
        vigas(buffer, &bordes);
        if let Some(lugar) = lugares.get(self.foco) {
            aclarar_borde(buffer, *lugar, TINTA_APOYO);
        }
        for (i, (panel, lugar)) in self.paneles.iter().zip(&lugares).enumerate() {
            let interior = Interior {
                enfocado: i == self.foco,
                principales: Principales {
                    tarjeta: tarjetas.tarjeta(panel.tarjeta),
                    instantanea,
                    acumulado,
                },
            };
            let numero = panel.tarjeta + 1;
            titulo(
                buffer,
                *lugar,
                numero,
                interior.principales.tarjeta,
                interior.enfocado,
            );
            interior.dibujar(buffer, *lugar);
        }
        if let Some(libre) = libre {
            self.espacio_libre(buffer, libre, tarjetas.cantidad());
        }
    }

    /// El rectángulo de cada panel y el hueco más grande que queda. Los vecinos comparten
    /// el borde.
    fn ubicar(
        &self,
        zona: Rect,
        completo: bool,
        reparto: &[(u16, u16)],
    ) -> (Vec<Rect>, Option<Rect>) {
        let filas = cantidad_de_filas(reparto);
        let columna = |n: u16| zona.x + redondear(n * (zona.width - 1), COLUMNAS);
        // Dónde empieza cada fila. Una sola no estira sus paneles hasta abajo.
        let fila = |n: u16| {
            zona.y
                + match filas {
                    0 => 0,
                    1 if completo => n * redondear((zona.height - 1) * 3, 5),
                    _ => redondear(n * (zona.height - 1), filas),
                }
        };
        let tramo = |f: u16, desde: u16, hasta: u16| {
            let (x, y) = (columna(desde), fila(f));
            Rect::new(x, y, columna(hasta) - x + 1, fila(f + 1) - y + 1)
        };
        let paneles = self.paneles.iter().zip(reparto);
        let lugares = paneles.map(|(p, &(f, desde))| tramo(f, desde, desde + p.columnas));

        let mut huecos = vec![Rect {
            y: fila(filas),
            height: zona.bottom() - fila(filas),
            ..zona
        }];
        for f in 0..filas {
            let de_la_fila = self.paneles.iter().zip(reparto).filter(|(_, l)| l.0 == f);
            let ocupadas = de_la_fila.map(|(p, _)| p.columnas).sum();
            if ocupadas < COLUMNAS {
                huecos.push(tramo(f, ocupadas, COLUMNAS));
            }
        }
        let libre = huecos.into_iter().max_by_key(|hueco| hueco.area());
        (lugares.collect(), libre)
    }

    /// Un cartel en el hueco, que dice con qué teclas se llena.
    fn espacio_libre(&self, buffer: &mut Buffer, hueco: Rect, tarjetas: usize) {
        if hueco.height < 5 {
            return;
        }
        let titulo = if self.paneles.is_empty() {
            "El tablero está vacío"
        } else {
            "Espacio libre"
        };
        // Desde la décima no tienen tecla.
        let afuera = (0..tarjetas.min(9)).filter(|t| self.paneles.iter().all(|p| p.tarjeta != *t));
        let mut teclas: Vec<_> = afuera.map(|t| (t + 1).to_string()).collect();
        let ultima = teclas.pop();
        let ayuda = ultima.map(|ultima| match teclas.join(", ") {
            otras if otras.is_empty() => format!("{ultima} trae un Componente"),
            otras => format!("{otras} o {ultima} trae un Componente"),
        });
        let renglones = [
            (titulo.to_string(), TINTA_APOYO),
            (ayuda.unwrap_or_default(), CIEGO),
        ];
        let y = hueco.y + hueco.height / 2 - 1;
        for ((texto, color), y) in renglones.iter().zip(y..) {
            if ancho(texto) + 2 <= hueco.width {
                let x = hueco.x + (hueco.width - ancho(texto)) / 2;
                pon(buffer, x, y, texto, Style::new().fg(*color));
            }
        }
    }

    fn teclas(&self, buffer: &mut Buffer, area: Rect, tarjetas: usize) {
        let y = area.bottom() - 1;
        let mut x = area.x + 1;
        let panel = (self.paneles.len() > 1).then_some(("Tab", "panel"));
        let resto = [("/", "Sensores"), ("r", "Mín/Máx"), ("q", "salir")];
        let numeros = match tarjetas {
            0 => None,
            1 => Some("1".into()),
            _ => Some(format!("1-{}", tarjetas.min(9))),
        };
        let traer = numeros.as_deref().map(|numeros| (numeros, "traer"));
        for (tecla, accion) in traer.into_iter().chain(panel).chain(resto) {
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

/// En qué fila y desde qué columna va cada panel. El que no entra pasa a la de abajo.
fn repartir(anchos: impl Iterator<Item = u16>) -> Vec<(u16, u16)> {
    let (mut fila, mut desde) = (0, 0);
    let lugares = anchos.map(|columnas| {
        if desde + columnas > COLUMNAS {
            (fila, desde) = (fila + 1, 0);
        }
        let lugar = (fila, desde);
        desde += columnas;
        lugar
    });
    lugares.collect()
}

fn cantidad_de_filas(reparto: &[(u16, u16)]) -> u16 {
    reparto.last().map_or(0, |(fila, _)| fila + 1)
}

/// Va grabado en la viga. El del foco lleva `►` y los colores invertidos.
fn titulo(buffer: &mut Buffer, lugar: Rect, numero: usize, tarjeta: &Tarjeta, enfocado: bool) {
    let nombre = acortar(
        &format!("{numero} {}", tarjeta.nombre),
        lugar.width.saturating_sub(6),
    );
    let (marca, estilo) = if enfocado {
        ("►", Style::new().fg(GRAFITO).bg(TINTA_APOYO))
    } else {
        (" ", Style::new().fg(TINTA_FRIA).bg(CHAPA))
    };
    let texto = format!("{marca}{nombre} ");
    let fin = pon(buffer, lugar.x + 2, lugar.y, &texto, estilo.bold());
    let clase = format!(" {} ", tarjeta.clase.nombre());
    if fin + ancho(&clase) + 3 < lugar.right() {
        let estilo = Style::new().fg(TINTA_APOYO).bg(CHAPA);
        pon_a_la_derecha(buffer, lugar.right() - 2, lugar.y, &clase, estilo);
    }
}

/// Un panel por dentro, con lo que hace falta para dibujarlo.
struct Interior<'a> {
    enfocado: bool,
    principales: Principales<'a>,
}

impl Interior<'_> {
    /// El diseño depende del tamaño, nunca del foco: al enfocar cambia solo la luz.
    fn dibujar(&self, buffer: &mut Buffer, lugar: Rect) {
        let margen = if lugar.width >= 46 { 2 } else { 1 };
        let area = Rect {
            x: lugar.x + 1 + margen,
            y: lugar.y + 1,
            width: lugar.width.saturating_sub(2 + 2 * margen),
            height: lugar.height.saturating_sub(2),
        };
        let mut datos = self.principales.datos();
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
            } else if reservado(Talla::CHICA) <= area.width && alto_chico + filas <= area.height {
                (Talla::CHICA, alto_chico)
            } else {
                datos.insert(0, cifra);
                self.filas(buffer, area, &datos, Some(sensor));
                return;
            };

        let y = area.y + aire;
        let clase = self.principales.tarjeta.clase;
        let mut rotulo = cifra.rotulo(clase);
        if let Some(falta) = falta {
            let falta = match falta.papel {
                Papel::VentiladorDeCpu => "el ventilador del CPU".into(),
                papel => format!("la {}", sin_sensor(papel).to_lowercase()),
            };
            rotulo = format!("{rotulo}, falta {falta}");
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
        let cambio = self.principales.cambio(sensor);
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

    /// El ancho no cambia porque la Lectura gane o pierda un dígito dentro de lo visto.
    fn ancho_reservado(&self, sensor: &Sensor, lectura: f64, talla: Talla) -> u16 {
        let extremos = self.principales.acumulado.min_max(&sensor.id);
        let (min, max) = extremos.map_or((lectura, lectura), |e| (e.min, e.max));
        let anchos = [min, max, lectura].map(|v| talla.ancho_de(&sensor.tipo.numero(v)));
        anchos.into_iter().max().unwrap_or(0)
    }

    /// Una fila por dato. `encendido` es el Sensor que ocupa el lugar de la cifra
    /// cuando no hay espacio para dibujarla.
    fn filas(&self, buffer: &mut Buffer, area: Rect, datos: &[Dato], encendido: Option<&Sensor>) {
        let clase = self.principales.tarjeta.clase;
        let rotulos: Vec<_> = datos.iter().map(|dato| dato.rotulo(clase)).collect();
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
            let motivo = self.principales.motivo(dato.papel);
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
        let cambio = self
            .principales
            .cambio(sensor)
            .map_or(" ", |(marca, _)| marca);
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
            self.principales
                .regla(buffer, regla, sensor, lectura, color);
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
        let Some(extremos) = self.principales.acumulado.min_max(&sensor.id) else {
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
        self.principales
            .regla(buffer, regla, sensor, lectura, color);
    }
}
