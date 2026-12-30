//! Los datos principales de cada Componente, que se ven igual en los paneles y en las
//! tarjetas.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};

use crate::acumulado::Acumulado;
use crate::caracteres::Nivel;
use crate::colores::{CIEGO, TINTA_APOYO, familia};
use crate::fuente::{
    ClaseDeComponente, Componente, Id, Instantanea, Limitacion, Papel, Sensor, TipoDeSensor,
};
use crate::lienzo::{SIN_VALOR, Talla, acortar, ancho, pon, pon_a_la_derecha};
use crate::tarjetas::{Tarjeta, Tarjetas, nombre_corto};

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

    /// El del Sensor, tal como lo da la Fuente.
    pub fn nombre(&self) -> &str {
        self.sensor.map_or(sin_sensor(self.papel), |s| &s.nombre)
    }

    /// Si es ese Sensor.
    pub fn es(self, otro: Option<&Sensor>) -> bool {
        let id = |sensor: &'a Sensor| &sensor.id;
        self.sensor.is_some() && self.sensor.map(id) == otro.map(|otro| &otro.id)
    }

    /// Su fila en un panel.
    pub fn renglon(self, principales: &Principales, rotulo: String) -> Renglon<'a> {
        Renglon {
            rotulo,
            sensor: self.sensor,
            motivo: principales.motivo(self.papel),
        }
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

/// Una fila de un panel. El Sensor falta si no está en la Instantánea.
pub struct Renglon<'a> {
    pub rotulo: String,
    pub sensor: Option<&'a Sensor>,
    /// Por qué no tiene Lectura, si le falta.
    pub motivo: &'static str,
}

/// Un Sensor que eligió el usuario. Se sigue nombrando igual aunque desaparezca.
#[derive(Clone)]
pub struct Eleccion {
    /// Sin la Lectura.
    pub sensor: Sensor,
    /// De qué Componente es, si hace falta para distinguirlo.
    pub origen: Option<String>,
}

impl Eleccion {
    pub fn new(principales: &Principales, sensor: &Sensor) -> Self {
        Self {
            sensor: Sensor {
                lectura: None,
                ..sensor.clone()
            },
            origen: principales.origen(sensor).map(String::from),
        }
    }

    pub fn nombre(&self) -> String {
        con_origen(&self.sensor.nombre, self.origen.as_deref())
    }

    pub fn nombre_en(&self, columnas: u16) -> String {
        nombre_en(&self.sensor.nombre, self.origen.as_deref(), columnas)
    }
}

/// El Sensor que el usuario puso en la cifra de un Componente.
#[derive(Clone)]
pub struct Elegida {
    pub id: Id,
    /// `None` si se eligió antes de abrir la app y todavía no apareció.
    pub vista: Option<Eleccion>,
}

impl From<Eleccion> for Elegida {
    fn from(eleccion: Eleccion) -> Self {
        Self {
            id: eleccion.sensor.id.clone(),
            vista: Some(eleccion),
        }
    }
}

/// Las de todos los Componentes, por la posición de su tarjeta. Hay una por tarjeta como mucho.
#[derive(Clone, Default)]
pub struct Elegidas(Vec<(usize, Elegida)>);

impl Elegidas {
    pub fn de(&self, tarjeta: usize) -> Option<&Elegida> {
        let mut todas = self.iter();
        todas.find_map(|(de, elegida)| (de == tarjeta).then_some(elegida))
    }

    pub fn iter(&self) -> impl Iterator<Item = (usize, &Elegida)> {
        self.0.iter().map(|(tarjeta, elegida)| (*tarjeta, elegida))
    }

    /// Cambia la de esa tarjeta. Con `None`, vuelve a la de por defecto.
    pub fn poner(&mut self, tarjeta: usize, elegida: Option<Elegida>) {
        self.0.retain(|(de, _)| *de != tarjeta);
        self.0.extend(elegida.map(|elegida| (tarjeta, elegida)));
    }

    /// Les pone nombre a las que recién aparecen.
    pub fn completar(&mut self, contexto: &Contexto) {
        for (tarjeta, elegida) in &mut self.0 {
            if elegida.vista.is_none() {
                let principales = contexto.principales(*tarjeta);
                let sensor = principales.propio(&elegida.id);
                elegida.vista = sensor.map(|sensor| Eleccion::new(&principales, sensor));
            }
        }
    }
}

/// Lo que se ve de la elegida. Ningún otro Sensor ocupa su lugar.
#[derive(Clone, Copy)]
pub struct CifraElegida<'a> {
    /// Sin la Lectura si ahora no está. `None` si nunca se vio.
    pub sensor: Option<&'a Sensor>,
    pub origen: Option<&'a str>,
    /// Por qué no tiene Lectura, si le falta.
    pub motivo: &'static str,
}

impl<'a> CifraElegida<'a> {
    /// El Sensor con su Lectura actual, si la tiene.
    pub fn vivo(&self) -> Option<(&'a Sensor, f64)> {
        let sensor = self.sensor?;
        Some((sensor, sensor.lectura?))
    }

    pub fn nombre(&self) -> String {
        self.sensor.map_or(SIN_NOMBRE.into(), |sensor| {
            con_origen(&sensor.nombre, self.origen)
        })
    }

    /// Lo que entre del nombre: lo que distingue a un Sensor de otro está al final.
    pub fn nombre_corto(&self, columnas: u16) -> String {
        match (self.sensor, self.origen) {
            (Some(sensor), Some(_)) => nombre_en(&sensor.nombre, self.origen, columnas),
            _ => nombre_corto(&self.nombre(), columnas),
        }
    }
}

/// Cómo se nombra al elegido que todavía no se vio.
pub const SIN_NOMBRE: &str = "Sensor elegido";

/// Va pegada a la clase si la Lectura es de la cifra elegida y no entra su nombre.
pub const MARCA_DE_ELEGIDA: &str = "*";

/// Cómo se nombra a un Componente en un renglón donde va la Lectura de ese Sensor y no la de
/// siempre: entero y corto.
pub fn con_su_clase(clase: ClaseDeComponente, sensor: &str) -> [String; 2] {
    let clase = clase.nombre();
    // "GPU Hot Spot" ya la dice.
    let entero = if sensor.split(' ').next() == Some(clase) {
        sensor.into()
    } else {
        format!("{clase} {sensor}")
    };
    [entero, format!("{clase}{MARCA_DE_ELEGIDA}")]
}

/// El nombre de un Sensor y, si hace falta para distinguirlo, el de su Componente.
pub fn con_origen(nombre: &str, origen: Option<&str>) -> String {
    match origen {
        Some(origen) => format!("{nombre} ({origen})"),
        None => nombre.into(),
    }
}

/// Lo mismo, en esas columnas. A dos módulos iguales los distingue el número del final, "(#2)",
/// así que es lo último en salir.
pub fn nombre_en(nombre: &str, origen: Option<&str>, columnas: u16) -> String {
    let entero = con_origen(nombre, origen);
    if ancho(&entero) <= columnas {
        return entero;
    }
    let con_numero = origen.and_then(|origen| {
        let ultima = origen.rsplit(' ').next()?;
        ultima.starts_with("(#").then_some((origen, ultima))
    });
    let Some((origen, numero)) = con_numero else {
        return acortar(&entero, columnas);
    };
    let libres = columnas.saturating_sub(ancho(nombre) + 3);
    let origen = nombre_corto(origen, libres.max(ancho(numero)));
    // "(#2)" ya viene entre paréntesis.
    let suelto = origen.strip_prefix('(').and_then(|o| o.strip_suffix(')'));
    let origen = suelto.unwrap_or(&origen);
    let nombre = acortar(nombre, columnas.saturating_sub(ancho(origen) + 3));
    acortar(&con_origen(&nombre, Some(origen)), columnas)
}

/// Lo que una vista necesita para mostrar cualquier Componente con tarjeta.
#[derive(Clone, Copy)]
pub struct Contexto<'a> {
    pub tarjetas: &'a Tarjetas,
    pub instantanea: &'a Instantanea,
    pub acumulado: &'a Acumulado,
    pub elegidas: &'a Elegidas,
    pub nivel: Nivel,
}

impl<'a> Contexto<'a> {
    /// `tarjeta` es su posición.
    pub fn principales(&self, tarjeta: usize) -> Principales<'a> {
        Principales {
            tarjeta: self.tarjetas.tarjeta(tarjeta),
            instantanea: self.instantanea,
            acumulado: self.acumulado,
            elegida: self.elegidas.de(tarjeta),
            nivel: self.nivel,
        }
    }
}

/// Un Componente con tarjeta, con lo que hace falta para saber qué mostrar de él.
#[derive(Clone, Copy)]
pub struct Principales<'a> {
    pub tarjeta: &'a Tarjeta,
    pub instantanea: &'a Instantanea,
    pub acumulado: &'a Acumulado,
    /// El Sensor que el usuario dejó en la cifra. Si no hay, va el dato principal.
    pub elegida: Option<&'a Elegida>,
    pub nivel: Nivel,
}

impl<'a> Principales<'a> {
    /// Lo que el usuario dejó en la cifra, si eligió algo.
    pub fn cifra_elegida(&self) -> Option<CifraElegida<'a>> {
        let Elegida { id, vista } = self.elegida?;
        let visto = vista.as_ref().map(|vista| &vista.sensor);
        let sensor = self.propio(id).or(visto);
        Some(CifraElegida {
            sensor,
            origen: vista.as_ref().and_then(|vista| vista.origen.as_deref()),
            motivo: self.motivo_del_elegido(sensor),
        })
    }

    /// Los datos que acompañan a la cifra elegida: todos menos ella, para no repetirla.
    pub fn datos_sin_la_elegida(&self) -> Vec<Dato<'a>> {
        let mut datos = self.datos();
        datos.retain(|dato| {
            let visto = self.dato_o_visto(dato.papel).sensor;
            !visto.is_some_and(|sensor| self.es_la_elegida(sensor))
        });
        datos
    }

    pub fn es_la_elegida(&self, sensor: &Sensor) -> bool {
        self.elegida.is_some_and(|elegida| elegida.id == sensor.id)
    }

    /// La fila de la cifra elegida. Dice qué mide, para no confundirla con la de siempre.
    pub fn renglon_de(&self, cifra: CifraElegida<'a>) -> Renglon<'a> {
        let clase = self.tarjeta.clase;
        let rotulo = match cifra.sensor {
            Some(sensor) => match sensor.papel {
                Some(papel) if papeles(clase).contains(&papel) => Dato {
                    papel,
                    sensor: Some(sensor),
                }
                .rotulo(clase),
                _ => {
                    let (tipo, nombre) = (sensor.tipo.nombre(), cifra.nombre());
                    if nombre.starts_with(tipo) {
                        nombre
                    } else {
                        format!("{tipo} {nombre}")
                    }
                }
            },
            None => SIN_NOMBRE.into(),
        };
        Renglon {
            rotulo,
            sensor: cifra.sensor,
            motivo: cifra.motivo,
        }
    }

    /// El que tiene esa identidad, si ahora está y puede ir en la cifra de este Componente:
    /// es suyo o uno de sus datos principales.
    pub fn propio(&self, id: &Id) -> Option<&'a Sensor> {
        if !self.tarjeta.presente {
            return None;
        }
        let suyos = self.sensores().into_iter().map(|(_, sensor)| sensor);
        let papeles = papeles(self.tarjeta.clase).iter();
        let principales = papeles.flat_map(|papel| self.datos_con(*papel));
        let mut todos = suyos.chain(principales.filter_map(|dato| dato.sensor));
        todos.find(|sensor| sensor.id == *id)
    }

    pub fn datos(&self) -> Vec<Dato<'a>> {
        let papeles = papeles(self.tarjeta.clase).iter();
        papeles.map(|papel| self.dato(*papel)).collect()
    }

    /// Si es uno de los que siempre se ven en su panel, aunque ahora no esté.
    pub fn es_principal(&self, sensor: &Sensor) -> bool {
        let mut papeles = papeles(self.tarjeta.clase).iter();
        papeles.any(|papel| self.dato_o_visto(*papel).es(Some(sensor)))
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
        let Some(visto) = self.tarjeta.visto(dato.papel) else {
            let siguiente = self.datos().into_iter().find(|otro| otro.vivo().is_some());
            return siguiente.or(Some(dato));
        };
        let sensor = dato.sensor.or(Some(visto));
        Some(Dato { sensor, ..dato })
    }

    /// Todos los de la Instantánea, cada uno con el nombre de su Componente. La placa
    /// incluye los del Super I/O, y la RAM, los de los módulos y la memoria virtual.
    pub fn sensores(&self) -> Vec<(&'a str, &'a Sensor)> {
        let componentes = self.tarjeta.componentes(&self.instantanea.componentes);
        componentes.flat_map(con_su_componente).collect()
    }

    /// El Componente de un Sensor, si otro de la misma tarjeta tiene uno igual. Pasa con la
    /// memoria física y la virtual.
    pub fn origen(&self, sensor: &Sensor) -> Option<&'a str> {
        let propios = self.sensores();
        let (componente, _) = *propios.iter().find(|(_, otro)| otro.id == sensor.id)?;
        let mut iguales = propios
            .iter()
            .filter(|(_, otro)| otro.tipo == sensor.tipo && otro.nombre == sensor.nombre);
        iguales
            .any(|(de, _)| *de != componente)
            .then_some(componente)
    }

    /// El que tiene esa identidad, si ahora está. Puede ser de otro Componente, como el
    /// ventilador del CPU.
    pub fn sensor(&self, id: &Id) -> Option<&'a Sensor> {
        if !self.tarjeta.presente {
            return None;
        }
        let todos = self.instantanea.componentes.iter();
        let mut sensores = todos.flat_map(con_su_componente).map(|(_, s)| s);
        sensores.find(|sensor| sensor.id == *id)
    }

    pub fn dato(&self, papel: Papel) -> Dato<'a> {
        let sensor = self.datos_con(papel).first().and_then(|dato| dato.sensor);
        Dato { papel, sensor }
    }

    /// El primero de sus ventiladores principales que tiene Lectura.
    pub fn ventilador(&self) -> Option<(&'a Sensor, f64)> {
        let es_ventilador = |papel| matches!(papel, Papel::Ventilador | Papel::VentiladorDeCpu);
        let mut datos = self.datos();
        datos.retain(|dato| es_ventilador(dato.papel));
        datos.into_iter().find_map(Dato::vivo)
    }

    /// Lo mismo que `dato`. Si el Sensor ahora no está, el último que se vio, sin Lectura.
    pub fn dato_o_visto(&self, papel: Papel) -> Dato<'a> {
        let sensor = self.dato(papel).sensor.or(self.tarjeta.visto(papel));
        Dato { papel, sensor }
    }

    /// Todos los Sensores con ese papel. En la placa puede haber varios.
    pub fn datos_con(&self, papel: Papel) -> Vec<Dato<'a>> {
        if !self.tarjeta.presente {
            return vec![];
        }
        let todos = &self.instantanea.componentes;
        let sensores = self.tarjeta.con_papel(todos, papel).into_iter();
        sensores
            .map(|sensor| Dato {
                papel,
                sensor: Some(sensor),
            })
            .collect()
    }

    /// Si esta PC tiene ese dato, aunque ahora falte, o una Limitación explica que no se
    /// lo vea.
    pub fn existe(&self, dato: Dato) -> bool {
        dato.sensor.is_some() || (self.tarjeta.presente && self.causa(dato.papel).is_some())
    }

    /// Por qué un dato no tiene Lectura.
    pub fn motivo(&self, papel: Papel) -> &'static str {
        if !self.tarjeta.presente {
            return "no está";
        }
        self.causa(papel).unwrap_or("sin Lectura")
    }

    /// Lo mismo, para cualquier Sensor.
    pub fn motivo_de(&self, sensor: &Sensor) -> &'static str {
        match sensor.papel {
            Some(papel) => self.motivo(papel),
            None if !self.tarjeta.presente => "no está",
            None => "sin Lectura",
        }
    }

    /// Lo mismo, para el de la cifra elegida, que puede no haber aparecido nunca: sin papel,
    /// lo que necesita se deduce de la clase de su Componente.
    fn motivo_del_elegido(&self, sensor: Option<&Sensor>) -> &'static str {
        if let Some(papel) = sensor.and_then(|sensor| sensor.papel) {
            return self.motivo(papel);
        }
        if !self.tarjeta.presente {
            return "no está";
        }
        let tipo = sensor.map(|sensor| sensor.tipo);
        let requisito = match (self.tarjeta.clase, tipo) {
            // La da Windows.
            (ClaseDeComponente::Cpu, Some(TipoDeSensor::Carga)) => Requisito::Ninguno,
            (ClaseDeComponente::Cpu | ClaseDeComponente::PlacaMadre, _) => Requisito::Driver,
            (ClaseDeComponente::Disco, None | Some(TipoDeSensor::Temperatura)) => {
                Requisito::Permisos
            }
            _ => Requisito::Ninguno,
        };
        self.vigente(requisito).unwrap_or("sin Lectura")
    }

    /// Lo que impide leerlo, según las Limitaciones vigentes.
    fn causa(&self, papel: Papel) -> Option<&'static str> {
        self.vigente(necesita(self.tarjeta.clase, papel))
    }

    /// La Limitación vigente que impide leer algo con ese requisito.
    fn vigente(&self, requisito: Requisito) -> Option<&'static str> {
        let limitaciones = &self.instantanea.limitaciones;
        let vigente = |codigo: &str| limitaciones.iter().any(|l| l.codigo == codigo);
        // Sin permisos, el driver tampoco anda.
        let causas: &[_] = match requisito {
            Requisito::Ninguno => &[],
            Requisito::Permisos => &[Limitacion::SIN_ADMIN],
            Requisito::Driver => &[
                Limitacion::SIN_ADMIN,
                Limitacion::DRIVER_NO_INSTALADO,
                Limitacion::DRIVER_NO_RESPONDE,
            ],
        };
        let causa = causas.iter().find(|codigo| vigente(codigo));
        causa.and_then(|codigo| Limitacion::resumen_de(codigo))
    }

    /// El ancho no cambia porque la Lectura gane o pierda un dígito dentro de lo visto.
    pub fn ancho_reservado(&self, sensor: &Sensor, lectura: f64, talla: Talla) -> u16 {
        let extremos = self.acumulado.min_max(&sensor.id);
        let (min, max) = extremos.map_or((lectura, lectura), |e| (e.min, e.max));
        let anchos = [min, max, lectura].map(|v| talla.ancho_de(&sensor.tipo.numero(v)));
        anchos.into_iter().max().unwrap_or(0)
    }

    /// Una fila de un panel: nombre, Lectura, cambio y, si entra, la regla. `columna` es
    /// dónde empieza la Lectura.
    pub fn fila(
        &self,
        buffer: &mut Buffer,
        area: Rect,
        renglon: &Renglon,
        columna: u16,
        color: Color,
    ) {
        let (y, fin) = (area.y, area.right());
        let apoyo = Style::new().fg(TINTA_APOYO);
        let ciego = Style::new().fg(CIEGO);
        // Rótulo, Lectura, unidad, cambio y una regla de al menos ocho columnas.
        let entera = area.width >= columna + 23;
        let vivo = renglon.sensor.and_then(|s| Some((s, s.lectura?)));
        let rotulo = renglon.rotulo.as_str();
        // Si no entra, sale primero el Tipo, que ya lo dicen el color y la unidad.
        let en_su_columna = nombre_corto(rotulo, columna.saturating_sub(1));
        let Some((sensor, lectura)) = vivo else {
            let motivo = renglon.motivo;
            if entera {
                pon(buffer, area.x, y, &en_su_columna, apoyo);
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
                pon(buffer, area.x, y, &nombre_corto(rotulo, lugar), apoyo);
                pon_a_la_derecha(buffer, fin, y, &texto, ciego);
            }
            return;
        };

        let valor = Style::new().fg(color).bold();
        let numero = sensor.tipo.numero(lectura);
        let unidad = sensor.tipo.unidad();
        let cambio = self
            .acumulado
            .cambio(sensor)
            .map_or(" ", |(marca, _)| marca);
        if entera {
            let x = area.x + columna;
            pon(buffer, area.x, y, &en_su_columna, apoyo);
            pon_a_la_derecha(buffer, x + 7, y, &numero, valor);
            pon(buffer, x + 8, y, unidad, ciego);
            pon(buffer, x + 13, y, cambio, apoyo.bold());
            let lugar = Rect {
                x: x + 15,
                width: area.width - columna - 15,
                ..area
            };
            regla(buffer, lugar, self.acumulado, sensor, Some(lectura), color);
        } else {
            let ocupa = ancho(&numero) + ancho(unidad) + 3;
            let lugar = area.width.saturating_sub(ocupa + 1);
            pon(buffer, area.x, y, &nombre_corto(rotulo, lugar), apoyo);
            let x = pon(buffer, fin.saturating_sub(ocupa), y, &numero, valor);
            pon(buffer, x + 1, y, unidad, ciego);
            pon_a_la_derecha(buffer, fin, y, cambio, apoyo.bold());
        }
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
        if ancho(&min) + ancho(&max) >= area.width {
            return;
        }
        let ciego = Style::new().fg(CIEGO);
        let x = pon(buffer, area.x, area.y, &min, ciego) + 1;
        pon_a_la_derecha(buffer, area.right(), area.y, &max, ciego);
        let fin = area.right().saturating_sub(ancho(&max) + 1);
        let lugar = Rect {
            x,
            width: fin.saturating_sub(x),
            ..area
        };
        regla(buffer, lugar, self.acumulado, sensor, lectura, color);
    }
}

/// Del Mín al Máx. El bloque lleno es la Lectura; la estela, las anteriores.
pub fn regla(
    buffer: &mut Buffer,
    area: Rect,
    acumulado: &Acumulado,
    sensor: &Sensor,
    lectura: Option<f64>,
    color: Color,
) {
    let Some(extremos) = acumulado.min_max(&sensor.id) else {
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
    let recientes = acumulado.recientes(&sensor.id);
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

/// Los Sensores del Componente y de sus subcomponentes, con el nombre de quien los tiene.
fn con_su_componente(componente: &Componente) -> Vec<(&str, &Sensor)> {
    let propios = componente.sensores.iter();
    let mut sensores: Vec<_> = propios.map(|s| (componente.nombre.trim(), s)).collect();
    let subcomponentes = componente.subcomponentes.iter();
    sensores.extend(subcomponentes.flat_map(con_su_componente));
    sensores
}

/// Los Sensores con ese papel, del Componente y de sus subcomponentes.
pub fn con_papel(componente: &Componente, papel: Papel) -> Vec<&Sensor> {
    let propios = componente.sensores.iter();
    let mut sensores: Vec<_> = propios.filter(|s| s.papel == Some(papel)).collect();
    let subcomponentes = componente.subcomponentes.iter();
    sensores.extend(subcomponentes.flat_map(|c| con_papel(c, papel)));
    sensores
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
