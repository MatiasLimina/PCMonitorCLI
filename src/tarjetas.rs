//! Las tarjetas del pie: una por Componente, con su Lectura principal y su número.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::caracteres::Nivel;
use crate::colores::{CHAPA, GRAFITO, TINTA_APOYO, TINTA_FRIA, familia};
use crate::fuente::{ClaseDeComponente, Componente, Id, Papel, Sensor};
use crate::lienzo::{SIN_VALOR, acortar, ancho, pon, pon_a_la_derecha};
use crate::principales::{
    self, Contexto, Dato, MARCA_DE_ELEGIDA, Principales, con_papel, papeles, sin_sensor,
};

/// Las clases que llevan tarjeta, en el orden en que se numeran. "Otro" no lleva.
const ORDEN: [ClaseDeComponente; 5] = [
    ClaseDeComponente::Gpu,
    ClaseDeComponente::Cpu,
    ClaseDeComponente::PlacaMadre,
    ClaseDeComponente::Ram,
    ClaseDeComponente::Disco,
];
/// Hasta esta cantidad van como en el diseño. Con más, se achican.
const GRANDES: usize = 5;
const SEPARACION_GRANDE: u16 = 2;
const SEPARACION_CHICA: u16 = 1;
/// Con menos lugar, el nombre de un Sensor no dice cuál es.
const MINIMO_DEL_SENSOR: u16 = 4;
/// La clave de la tarjeta que reúne toda la RAM.
const CLAVE_DE_LA_RAM: &str = "ram";
/// Con menos no se distingue un modelo de otro ni entra "— sin permisos". Se le suman
/// las cifras del número.
const ANCHO_MINIMO: u16 = 19;
/// A cada lado, para decir cuántas no entraron.
const ANCHO_DE_AVISO: u16 = 4;

/// Lo que ocupa como mucho el nombre de un Sensor en el renglón de las tarjetas.
const NOMBRE_EN_EL_RENGLON: u16 = 14;

/// Qué Componentes reúne una tarjeta.
#[derive(PartialEq)]
enum Alcance {
    Uno(Id),
    /// La memoria física, la virtual y los módulos.
    TodaLaRam,
}

impl Alcance {
    fn de(componente: &Componente) -> Self {
        match componente.clase {
            ClaseDeComponente::Ram => Self::TodaLaRam,
            _ => Self::Uno(componente.id.clone()),
        }
    }
}

pub struct Tarjeta {
    alcance: Alcance,
    pub clase: ClaseDeComponente,
    pub nombre: String,
    /// Si está en la última Instantánea.
    pub presente: bool,
    /// Uno por cada dato principal que se vio alguna vez, sin la Lectura.
    vistos: Vec<Sensor>,
}

impl Tarjeta {
    /// Como estaba en la Instantánea de la que sale `componente`. Falta `actualizar`.
    pub fn new(componente: &Componente) -> Self {
        Self {
            alcance: Alcance::de(componente),
            clase: componente.clase,
            nombre: componente.nombre.trim().into(),
            presente: true,
            vistos: vec![],
        }
    }

    /// La identifica también de una vez que se abre la app a la otra.
    pub fn clave(&self) -> &str {
        match &self.alcance {
            Alcance::Uno(id) => id.como_texto(),
            Alcance::TodaLaRam => CLAVE_DE_LA_RAM,
        }
    }

    /// Los Componentes que reúne, de los de primer nivel de una Instantánea.
    pub fn componentes<'a>(&self, todos: &'a [Componente]) -> impl Iterator<Item = &'a Componente> {
        todos.iter().filter(|c| Alcance::de(c) == self.alcance)
    }

    /// Hay una Instantánea nueva.
    pub fn actualizar(&mut self, todos: &[Componente]) {
        let propios: Vec<_> = self.componentes(todos).collect();
        self.presente = !propios.is_empty();
        // La RAM se llama como la memoria física, que es la que tiene el uso.
        let con_uso = |c: &&&Componente| c.sensores.iter().any(|s| s.papel == Some(Papel::Uso));
        if let Some(componente) = propios.iter().find(con_uso).or(propios.first()) {
            self.nombre = componente.nombre.trim().into();
        }
        if !self.presente {
            return;
        }
        for papel in papeles(self.clase) {
            if let Some(sensor) = self.con_papel(todos, *papel).first() {
                self.vistos.retain(|visto| visto.papel != Some(*papel));
                self.vistos.push(Sensor {
                    lectura: None,
                    ..(*sensor).clone()
                });
            }
        }
    }

    /// El último Sensor que se vio con ese papel, sin la Lectura.
    pub fn visto(&self, papel: Papel) -> Option<&Sensor> {
        self.vistos.iter().find(|visto| visto.papel == Some(papel))
    }

    /// Los Sensores de una Instantánea que tienen ese papel para esta tarjeta.
    pub fn con_papel<'a>(&self, todos: &'a [Componente], papel: Papel) -> Vec<&'a Sensor> {
        // Al ventilador del CPU lo mide la placa, también si lo muestra el CPU.
        let de_la_placa = matches!(
            papel,
            Papel::VentiladorDeCpu | Papel::ControlDeVentiladorDeCpu
        );
        let componentes: Vec<_> = if de_la_placa {
            let placas = todos.iter();
            placas
                .filter(|c| c.clase == ClaseDeComponente::PlacaMadre)
                .collect()
        } else {
            self.componentes(todos).collect()
        };
        let sensores = componentes.into_iter();
        sensores.flat_map(|c| con_papel(c, papel)).collect()
    }
}

/// Se identifican por su posición, que no cambia: ninguna se va, aunque su Componente
/// ya no esté. El número que se ve es la posición más uno.
#[derive(Default)]
pub struct Tarjetas(Vec<Tarjeta>);

impl Tarjetas {
    /// Incorpora los Componentes de una Instantánea. Los nuevos van al final.
    pub fn actualizar(&mut self, componentes: &[Componente]) {
        for clase in ORDEN {
            for componente in componentes.iter().filter(|c| c.clase == clase) {
                let nueva = Tarjeta::new(componente);
                if self.0.iter().all(|t| t.alcance != nueva.alcance) {
                    self.0.push(nueva);
                }
            }
        }
        for tarjeta in &mut self.0 {
            tarjeta.actualizar(componentes);
        }
    }

    pub fn cantidad(&self) -> usize {
        self.0.len()
    }

    pub fn tarjeta(&self, posicion: usize) -> &Tarjeta {
        &self.0[posicion]
    }

    pub fn primera_de(&self, clase: ClaseDeComponente) -> Option<usize> {
        self.0.iter().position(|t| t.clase == clase)
    }

    pub fn con_clave(&self, clave: &str) -> Option<usize> {
        self.0.iter().position(|t| t.clave() == clave)
    }

    /// La posición de la tarjeta con ese número, si hay una.
    pub fn con_numero(&self, numero: char) -> Option<usize> {
        let posicion = numero as usize - '1' as usize;
        (posicion < self.cantidad()).then_some(posicion)
    }

    /// Las filas que ocupan al pie.
    pub fn alto(&self) -> u16 {
        if self.son_grandes() { 5 } else { 4 }
    }

    /// Los del número más largo.
    fn digitos(&self) -> u16 {
        ancho(&self.cantidad().to_string())
    }

    fn son_grandes(&self) -> bool {
        self.cantidad() <= GRANDES
    }

    /// `estado` dice, por posición, dónde está cada una: de lo más largo a lo más corto.
    pub fn dibujar(
        &self,
        buffer: &mut Buffer,
        area: Rect,
        enfocada: Option<usize>,
        estado: impl Fn(usize) -> Vec<String>,
        contexto: &Contexto,
    ) {
        let reparto = self.repartir(area, enfocada);
        let total = self.cantidad();
        let apoyo = Style::new().fg(TINTA_APOYO);
        let (antes, despues) = (reparto.desde, total - reparto.desde - reparto.caben);
        if antes > 0 {
            pon(buffer, area.x + 1, area.y + 1, &format!("← {antes}"), apoyo);
            pon(buffer, area.x + 1, area.y + 2, "más", apoyo);
        }
        if despues > 0 {
            let fin = area.right() - 1;
            pon_a_la_derecha(buffer, fin, area.y + 1, &format!("{despues} →"), apoyo);
            pon_a_la_derecha(buffer, fin, area.y + 2, "más", apoyo);
        }
        for i in 0..reparto.caben {
            let posicion = reparto.desde + i;
            let cara = Cara {
                numero: posicion + 1,
                digitos: self.digitos(),
                enfocada: enfocada == Some(posicion),
                estados: estado(posicion),
                principales: contexto.principales(posicion),
            };
            let lugar = Rect {
                x: reparto.x + i as u16 * (reparto.ancho + reparto.separacion),
                width: reparto.ancho,
                ..area
            };
            chapa(buffer, lugar, contexto.nivel);
            if self.son_grandes() {
                cara.grande(buffer, lugar);
            } else {
                cara.chica(buffer, lugar);
            }
        }
    }

    /// En un renglón, para una ventana chica: el número, la clase y, si se pide, la Lectura
    /// principal. La de la enfocada ya está a la vista. Si no entran todas, dice cuántas
    /// quedan a cada lado.
    pub fn dibujar_en_un_renglon(
        &self,
        buffer: &mut Buffer,
        area: Rect,
        enfocada: Option<usize>,
        con_lectura: bool,
        contexto: &Contexto,
    ) {
        let armar = |con_nombre: bool| -> Vec<String> {
            let posiciones = 0..self.cantidad();
            let textos = posiciones.map(|posicion| {
                let tarjeta = &self.0[posicion];
                let elegida = enfocada == Some(posicion);
                let marca = if elegida { "►" } else { " " };
                let mut texto = format!("{marca}{} {}", posicion + 1, tarjeta.clase.nombre());
                if con_lectura && !elegida {
                    let principales = contexto.principales(posicion);
                    // Que no se confunda con la de siempre.
                    if let Some(cifra) = principales.cifra_elegida() {
                        texto += &if con_nombre {
                            format!(" {}", cifra.nombre_corto(NOMBRE_EN_EL_RENGLON))
                        } else {
                            MARCA_DE_ELEGIDA.into()
                        };
                    }
                    texto += &format!(" {}", lectura_corta(&principales));
                }
                texto + " "
            });
            textos.collect()
        };
        let util = area.width - 2;
        let ocupan = |textos: &[String]| textos.iter().map(|t| ancho(t) + 1).sum::<u16>();
        let mut textos = armar(true);
        if ocupan(&textos) > util + 1 {
            textos = armar(false);
        }
        let total = textos.len();
        // Cuántas entran desde esa posición, con una columna de por medio.
        let entran = |desde: usize, util: u16| {
            let mut ocupado = 0;
            let anchos = textos[desde..].iter().map(|texto| ancho(texto) + 1);
            let entran = anchos.take_while(|ancho| {
                ocupado += ancho;
                ocupado <= util + 1
            });
            entran.count()
        };
        let (mut desde, mut caben, mut x) = (0, entran(0, util), area.x + 1);
        if caben < total {
            let util = util - 2 * ANCHO_DE_AVISO - 2;
            x += ANCHO_DE_AVISO + 1;
            // Se corre lo justo para que se vea la enfocada.
            caben = entran(desde, util);
            while desde + caben <= enfocada.unwrap_or(0) {
                desde += 1;
                caben = entran(desde, util);
            }
        }
        let apoyo = Style::new().fg(TINTA_APOYO);
        let despues = total - desde - caben;
        if desde > 0 {
            pon(buffer, area.x + 1, area.y, &format!("← {desde}"), apoyo);
        }
        if despues > 0 {
            let texto = format!("{despues} →");
            pon_a_la_derecha(buffer, area.right() - 1, area.y, &texto, apoyo);
        }
        for (texto, posicion) in textos[desde..desde + caben].iter().zip(desde..) {
            let estilo = if enfocada == Some(posicion) {
                Style::new().fg(GRAFITO).bg(TINTA_APOYO)
            } else {
                Style::new().fg(TINTA_FRIA).bg(CHAPA)
            };
            x = pon(buffer, x, area.y, texto, estilo.bold()) + 1;
        }
    }

    fn repartir(&self, area: Rect, enfocada: Option<usize>) -> Reparto {
        let total = self.cantidad();
        let util = area.width - 2;
        let grande = ancho_repartido(util, GRANDES, SEPARACION_GRANDE);
        let mut reparto = Reparto {
            desde: 0,
            caben: total,
            x: area.x + 1,
            ancho: grande,
            separacion: SEPARACION_GRANDE,
        };
        if self.son_grandes() {
            return reparto;
        }
        reparto.separacion = SEPARACION_CHICA;
        reparto.ancho = ancho_repartido(util, total, SEPARACION_CHICA).min(grande);
        let minimo = ANCHO_MINIMO + self.digitos();
        if reparto.ancho >= minimo {
            return reparto;
        }
        // Va por tandas, así las tarjetas no se corren con cada cambio de foco.
        let util = util - 2 * ANCHO_DE_AVISO;
        let caben = usize::from((util + SEPARACION_CHICA) / (minimo + SEPARACION_CHICA));
        reparto.caben = caben;
        reparto.x += ANCHO_DE_AVISO;
        reparto.ancho = ancho_repartido(util, caben, SEPARACION_CHICA);
        reparto.desde = (enfocada.unwrap_or(0) / caben * caben).min(total - caben);
        reparto
    }
}

/// Qué tarjetas se ven y dónde.
struct Reparto {
    /// La posición de la primera.
    desde: usize,
    caben: usize,
    x: u16,
    ancho: u16,
    separacion: u16,
}

/// La Lectura principal, sin decimales. El ancho del número no depende del momento, para que
/// las demás tarjetas no se corran.
fn lectura_corta(principales: &Principales) -> String {
    let vivo = match principales.cifra_elegida() {
        Some(cifra) => cifra.vivo(),
        None => principales.principal_o_carga().and_then(Dato::vivo),
    };
    let Some((sensor, lectura)) = vivo else {
        return SIN_VALOR.into();
    };
    let numero = |valor: f64| format!("{valor:.0}");
    let extremos = principales.acumulado.min_max(&sensor.id);
    let extremos = extremos.map_or([lectura; 2], |e| [e.min, e.max]);
    let anchos = extremos.map(|valor| numero(valor).len());
    let reservado = anchos[0].max(anchos[1]);
    let cambio = principales.acumulado.cambio(sensor);
    let cambio = cambio.map_or("", |(marca, _)| marca);
    let unidad = sensor.tipo.unidad();
    format!("{:>reservado$} {unidad}{cambio}", numero(lectura))
}

/// El ancho de cada una si `cantidad` se reparten `util` columnas.
fn ancho_repartido(util: u16, cantidad: usize, separacion: u16) -> u16 {
    let cantidad = cantidad as u16;
    ((util + separacion) / cantidad).saturating_sub(separacion)
}

/// El fondo de una tarjeta, con el bisel. En ASCII no hay con qué dibujarlo.
fn chapa(buffer: &mut Buffer, lugar: Rect, nivel: Nivel) {
    let centro = Rect {
        y: lugar.y + 1,
        height: lugar.height - 2,
        ..lugar
    };
    buffer.set_style(centro, Style::new().bg(CHAPA));
    if nivel == Nivel::Ascii {
        return;
    }
    let bisel = Style::new().fg(CHAPA).bg(GRAFITO);
    let medio = usize::from(lugar.width) - 2;
    let arriba = format!("▗{}▖", "▄".repeat(medio));
    let abajo = format!("▝{}▘", "▀".repeat(medio));
    pon(buffer, lugar.x, lugar.y, &arriba, bisel);
    pon(buffer, lugar.x, lugar.bottom() - 1, &abajo, bisel);
}

/// Lo que se escribe en una tarjeta.
struct Cara<'a> {
    numero: usize,
    digitos: u16,
    enfocada: bool,
    estados: Vec<String>,
    principales: Principales<'a>,
}

impl Cara<'_> {
    fn grande(&self, buffer: &mut Buffer, lugar: Rect) {
        let apoyo = Style::new().fg(TINTA_APOYO);
        let tarjeta = self.principales.tarjeta;
        let (x, y, fin) = (lugar.x + 6, lugar.y + 1, lugar.right() - 2);
        self.numero(buffer, lugar.x + 2, y);
        // Sin lugar para los dos, el modelo dice más que la clase.
        let mut fin_del_nombre = fin;
        if lugar.width >= 25 {
            let clase = tarjeta.clase.nombre();
            pon_a_la_derecha(buffer, fin, y, clase, apoyo);
            fin_del_nombre -= ancho(clase) + 1;
        }
        self.nombre(buffer, x, y, fin_del_nombre - x);

        let sigue = self.lectura(buffer, x, y + 1, fin - x);
        if let Some((sensor, lectura, _)) = self.dato_vivo() {
            // Alineada con las de las otras tarjetas, salvo que la Lectura sea larga.
            let regla = sigue.max(x + 8) + 2;
            let regla = Rect::new(regla, y + 1, fin.saturating_sub(regla), 1);
            if regla.width >= 8 {
                let color = familia(sensor.tipo).vivo;
                let acumulado = self.principales.acumulado;
                principales::regla(buffer, regla, acumulado, sensor, Some(lectura), color);
            }
        }

        let estado = self.estados.iter().find(|texto| ancho(texto) <= fin - x);
        pon(buffer, x, y + 2, estado.map_or("", |e| e), apoyo);
    }

    fn chica(&self, buffer: &mut Buffer, lugar: Rect) {
        let (x, y) = (lugar.x + 4 + self.digitos, lugar.y + 1);
        let columnas = lugar.right() - 1 - x;
        self.numero(buffer, lugar.x + 1, y);
        self.nombre(buffer, x, y, columnas);
        self.lectura(buffer, x, y + 1, columnas);
    }

    /// El número. El de la enfocada lleva `►` y los colores invertidos.
    fn numero(&self, buffer: &mut Buffer, x: u16, y: u16) {
        let (marca, estilo) = if self.enfocada {
            ("►", Style::new().fg(GRAFITO).bg(TINTA_APOYO))
        } else {
            (" ", Style::new().fg(TINTA_FRIA).bg(GRAFITO))
        };
        let digitos = usize::from(self.digitos);
        let texto = format!("{marca}{:<digitos$} ", self.numero);
        pon(buffer, x, y, &texto, estilo.bold());
    }

    fn nombre(&self, buffer: &mut Buffer, x: u16, y: u16, columnas: u16) {
        let nombre = nombre_corto(&self.principales.tarjeta.nombre, columnas);
        pon(buffer, x, y, &nombre, Style::new().fg(TINTA_FRIA).bold());
    }

    /// La Lectura principal o por qué no la hay. Devuelve la columna que sigue.
    fn lectura(&self, buffer: &mut Buffer, x: u16, y: u16, columnas: u16) -> u16 {
        // La Lectura manda sobre el nombre; la marca, sobre el final de la causa.
        let con_nombre = |texto: String| {
            let lugar = columnas.saturating_sub(ancho(&texto) + 1);
            match self.principales.cifra_elegida() {
                Some(cifra) if lugar >= MINIMO_DEL_SENSOR => {
                    format!("{} {texto}", cifra.nombre_corto(lugar))
                }
                Some(_) if lugar > 0 || self.dato_vivo().is_none() => {
                    format!("{MARCA_DE_ELEGIDA} {texto}")
                }
                _ => texto,
            }
        };
        let Some((sensor, lectura, reemplaza)) = self.dato_vivo() else {
            let motivo = self.motivo();
            let texto = con_nombre(format!("{SIN_VALOR} {motivo}"));
            let texto = acortar(&texto, columnas);
            return pon(buffer, x, y, &texto, Style::new().fg(TINTA_APOYO));
        };
        let mut texto = sensor.tipo.formatear(lectura);
        if reemplaza {
            texto = format!("{} {texto}", sin_sensor(Papel::Uso));
        }
        // La marca de la elegida manda sobre el cambio.
        let marca = self.principales.elegida.map_or(0, |_| 2);
        if let Some((cambio, _)) = self.principales.acumulado.cambio(sensor)
            && ancho(&texto) + 2 + marca <= columnas
        {
            texto = format!("{texto} {cambio}");
        }
        let estilo = Style::new().fg(familia(sensor.tipo).vivo).bold();
        pon(buffer, x, y, &acortar(&con_nombre(texto), columnas), estilo)
    }

    /// El de la cifra elegida. Si no hay, el dato principal o, si no tiene Lectura, la Carga. Los demás no dicen lo mismo:
    /// la velocidad de un disco no reemplaza a su temperatura. Lo último es si es un
    /// reemplazo.
    fn dato_vivo(&self) -> Option<(&Sensor, f64, bool)> {
        if let Some(cifra) = self.principales.cifra_elegida() {
            let (sensor, lectura) = cifra.vivo()?;
            return Some((sensor, lectura, false));
        }
        let dato = self.principales.principal_o_carga()?;
        let (sensor, lectura) = dato.vivo()?;
        let principal = papeles(self.principales.tarjeta.clase).first();
        Some((sensor, lectura, principal != Some(&dato.papel)))
    }

    fn motivo(&self) -> &'static str {
        if let Some(cifra) = self.principales.cifra_elegida() {
            return cifra.motivo;
        }
        let datos = self.principales.datos();
        datos.first().map_or("sin Lectura", |primero| {
            self.principales.motivo(primero.papel)
        })
    }
}

/// Lo que entre del nombre. Los fabricantes ponen el modelo al final, así que primero
/// salen las palabras del principio.
pub fn nombre_corto(nombre: &str, columnas: u16) -> String {
    let mut corto = nombre;
    while ancho(corto) > columnas
        && let Some((_, resto)) = corto.split_once(' ')
    {
        corto = resto.trim_start();
    }
    acortar(corto, columnas)
}
