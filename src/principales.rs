//! Los datos principales de cada Componente, que se ven igual en los paneles y en las
//! tarjetas.

use std::cmp::Ordering;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};

use crate::acumulado::Acumulado;
use crate::colores::{CIEGO, familia};
use crate::fuente::{ClaseDeComponente, Componente, Instantanea, Limitacion, Papel, Sensor};
use crate::lienzo::{Talla, ancho, pon, pon_a_la_derecha};
use crate::tarjetas::Tarjeta;

/// Cuántas Lecturas anteriores se ven en una regla.
const ESTELA: usize = 7;

/// Los datos principales de una clase, en orden. El primero va en la cifra.
pub fn papeles(clase: ClaseDeComponente) -> &'static [Papel] {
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
        ClaseDeComponente::PlacaMadre => &[
            Papel::VentiladorDeCpu,
            Papel::ControlDeVentiladorDeCpu,
            Papel::Ventilador,
            Papel::Temperatura,
        ],
        ClaseDeComponente::Ram => &[Papel::Uso, Papel::MemoriaUsada, Papel::MemoriaDisponible],
        ClaseDeComponente::Disco => &[
            Papel::Temperatura,
            Papel::LecturaDeDisco,
            Papel::EscrituraDeDisco,
        ],
        ClaseDeComponente::Otro => &[],
    }
}

/// Un dato principal. El Sensor falta si no está en la Instantánea.
#[derive(Clone, Copy)]
pub struct Dato<'a> {
    pub papel: Papel,
    pub sensor: Option<&'a Sensor>,
}

impl<'a> Dato<'a> {
    /// El Sensor con su Lectura actual, si la tiene.
    pub fn vivo(self) -> Option<(&'a Sensor, f64)> {
        let sensor = self.sensor?;
        Some((sensor, sensor.lectura?))
    }

    /// `clase` es la del Componente que lo muestra.
    pub fn rotulo(self, clase: ClaseDeComponente) -> String {
        let nombre = self.sensor.map(|sensor| sensor.nombre.as_str());
        match (self.papel, nombre) {
            // Es de otro Componente: dice quién lo mide.
            (Papel::VentiladorDeCpu, _) if clase == ClaseDeComponente::Cpu => {
                "Ventilador (Super I/O)".into()
            }
            (_, None) => sin_sensor(self.papel).into(),
            // El nombre y la unidad ya dicen qué es.
            (
                Papel::Ventilador
                | Papel::VentiladorDeCpu
                | Papel::MemoriaUsada
                | Papel::MemoriaDisponible
                | Papel::LecturaDeDisco
                | Papel::EscrituraDeDisco,
                Some(nombre),
            ) => nombre.into(),
            // Los nombres del Super I/O ya dicen que son del CPU.
            (Papel::ControlDeVentiladorDeCpu, Some(nombre)) => format!("Control {nombre}"),
            (papel, Some(nombre)) => format!("{} {nombre}", sin_sensor(papel)),
        }
    }
}

/// Un Componente con tarjeta, con lo que hace falta para saber qué mostrar de él.
#[derive(Clone, Copy)]
pub struct Principales<'a> {
    pub tarjeta: &'a Tarjeta,
    pub instantanea: &'a Instantanea,
    pub acumulado: &'a Acumulado,
}

impl<'a> Principales<'a> {
    pub fn datos(&self) -> Vec<Dato<'a>> {
        let papeles = papeles(self.tarjeta.clase).iter();
        papeles.map(|papel| self.dato(*papel)).collect()
    }

    /// El dato principal o, si no tiene Lectura, la Carga. Si faltan las dos, el
    /// principal.
    pub fn principal_o_carga(&self) -> Option<Dato<'a>> {
        let datos = self.datos();
        let principal = datos.first()?;
        let cargas = datos.iter().filter(|dato| dato.papel == Papel::Uso);
        let mut candidatos = std::iter::once(principal).chain(cargas);
        let vivo = candidatos.find(|dato| dato.vivo().is_some());
        vivo.or(Some(principal)).copied()
    }

    /// El dato que va en la cifra En grande. Otro ocupa el lugar del principal solo si
    /// es la Carga o si esta PC nunca lo tuvo: que falte un rato no cambia la cifra.
    pub fn en_grande(&self) -> Option<Dato<'a>> {
        let dato = self.principal_o_carga()?;
        if dato.vivo().is_some() {
            return Some(dato);
        }
        let Some(visto) = &self.tarjeta.principal else {
            let siguiente = self.datos().into_iter().find(|otro| otro.vivo().is_some());
            return siguiente.or(Some(dato));
        };
        let sensor = dato.sensor.or(Some(visto));
        Some(Dato { sensor, ..dato })
    }

    fn dato(&self, papel: Papel) -> Dato<'a> {
        let todos = &self.instantanea.componentes;
        let sensor = if !self.tarjeta.presente {
            None
        } else if papel == Papel::VentiladorDeCpu {
            // Lo mide la placa, también si lo muestra el CPU.
            let mut placas = todos
                .iter()
                .filter(|c| c.clase == ClaseDeComponente::PlacaMadre);
            placas.find_map(|placa| con_papel(placa, papel))
        } else {
            let mut propios = self.tarjeta.componentes(todos);
            propios.find_map(|c| con_papel(c, papel))
        };
        Dato { papel, sensor }
    }

    /// Por qué un dato no tiene Lectura.
    pub fn motivo(&self, papel: Papel) -> &'static str {
        if !self.tarjeta.presente {
            return "no está";
        }
        let limitaciones = &self.instantanea.limitaciones;
        let vigente = |codigo: &str| limitaciones.iter().any(|l| l.codigo == codigo);
        // Sin permisos, el driver tampoco anda.
        let causas: &[_] = match necesita(self.tarjeta.clase, papel) {
            Requisito::Ninguno => &[],
            Requisito::Permisos => &[(Limitacion::SIN_ADMIN, "sin permisos")],
            Requisito::Driver => &[
                (Limitacion::SIN_ADMIN, "sin permisos"),
                (Limitacion::DRIVER_NO_INSTALADO, "falta PawnIO"),
                (Limitacion::DRIVER_NO_RESPONDE, "PawnIO no responde"),
            ],
        };
        let causa = causas.iter().find(|(codigo, _)| vigente(codigo));
        causa.map_or("sin Lectura", |(_, texto)| texto)
    }

    /// Hacia dónde cambió la Lectura y cuánto, con la precisión que se muestra. `None`
    /// si no hay con qué comparar.
    pub fn cambio(&self, sensor: &Sensor) -> Option<(&'static str, String)> {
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

    /// Del Mín al Máx. El bloque lleno es la Lectura; la estela, las anteriores.
    pub fn regla(
        &self,
        buffer: &mut Buffer,
        area: Rect,
        sensor: &Sensor,
        lectura: Option<f64>,
        color: Color,
    ) {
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
        let recientes = self.acumulado.recientes(&sensor.id);
        let anteriores: Vec<_> = recientes.skip(1).take(ESTELA).collect();
        let estela = Style::new().fg(tonos.medio).bg(tonos.pista);
        // De la más vieja a la más nueva, para que la nueva quede encima.
        for (edad, valor) in anteriores.into_iter().enumerate().rev() {
            let Some(valor) = valor else {
                continue;
            };
            let bloque = match edad {
                0 | 1 => "▓",
                2 | 3 => "▒",
                _ => "░",
            };
            pon(buffer, columna(valor), area.y, bloque, estela);
        }
        if let Some(lectura) = lectura {
            let bloque = Style::new().fg(color);
            pon(buffer, columna(lectura), area.y, "█", bloque);
        }
    }

    /// El ancho no cambia porque la Lectura gane o pierda un dígito dentro de lo visto.
    pub fn ancho_reservado(&self, sensor: &Sensor, lectura: f64, talla: Talla) -> u16 {
        let extremos = self.acumulado.min_max(&sensor.id);
        let (min, max) = extremos.map_or((lectura, lectura), |e| (e.min, e.max));
        let anchos = [min, max, lectura].map(|v| talla.ancho_de(&sensor.tipo.numero(v)));
        anchos.into_iter().max().unwrap_or(0)
    }

    /// La regla con el Mín y el Máx escritos a los costados.
    pub fn regla_larga(
        &self,
        buffer: &mut Buffer,
        area: Rect,
        sensor: &Sensor,
        lectura: Option<f64>,
        color: Color,
    ) {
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
        let regla = Rect {
            x,
            width: fin.saturating_sub(x),
            ..area
        };
        self.regla(buffer, regla, sensor, lectura, color);
    }
}

/// El primer dato con Lectura y su lugar entre los datos.
pub fn primero_vivo<'a>(datos: &[Dato<'a>]) -> Option<(usize, &'a Sensor, f64)> {
    datos.iter().enumerate().find_map(|(i, dato)| {
        let (sensor, lectura) = dato.vivo()?;
        Some((i, sensor, lectura))
    })
}

/// Para nombrarlo en medio de una frase.
pub fn con_articulo(papel: Papel) -> String {
    let articulo = match papel {
        Papel::Ventilador
        | Papel::VentiladorDeCpu
        | Papel::ControlDeVentilador
        | Papel::ControlDeVentiladorDeCpu
        | Papel::Consumo
        | Papel::Reloj => "el",
        _ => "la",
    };
    let nombre = sin_sensor(papel);
    // Solo la primera letra, por "CPU".
    let (primera, resto) = nombre.split_at(1);
    format!("{articulo} {}{resto}", primera.to_lowercase())
}

/// Cómo se nombra un dato principal cuando no hay un Sensor que lo haga.
pub fn sin_sensor(papel: Papel) -> &'static str {
    match papel {
        Papel::Temperatura => "Temperatura",
        Papel::Uso => "Carga",
        Papel::Ventilador => "Ventilador",
        Papel::VentiladorDeCpu => "Ventilador del CPU",
        Papel::ControlDeVentilador => "Control",
        Papel::ControlDeVentiladorDeCpu => "Control del CPU",
        Papel::Consumo => "Consumo",
        Papel::Reloj => "Reloj",
        Papel::MemoriaUsada => "Memoria usada",
        Papel::MemoriaDisponible => "Memoria disponible",
        Papel::LecturaDeDisco => "Lectura",
        Papel::EscrituraDeDisco => "Escritura",
    }
}

/// El primer Sensor con ese papel, del Componente o de un subcomponente.
pub fn con_papel(componente: &Componente, papel: Papel) -> Option<&Sensor> {
    let propio = componente.sensores.iter().find(|s| s.papel == Some(papel));
    propio.or_else(|| {
        let mut subcomponentes = componente.subcomponentes.iter();
        subcomponentes.find_map(|c| con_papel(c, papel))
    })
}

/// Lo que la Fuente necesita para leer un dato.
enum Requisito {
    Ninguno,
    Permisos,
    /// PawnIO, que además pide permisos.
    Driver,
}

fn necesita(clase: ClaseDeComponente, papel: Papel) -> Requisito {
    match (clase, papel) {
        // La da Windows.
        (ClaseDeComponente::Cpu, Papel::Uso) => Requisito::Ninguno,
        (ClaseDeComponente::Cpu | ClaseDeComponente::PlacaMadre, _) => Requisito::Driver,
        (ClaseDeComponente::Disco, Papel::Temperatura) => Requisito::Permisos,
        // La GPU informa por su propio driver; lo demás, Windows.
        _ => Requisito::Ninguno,
    }
}
