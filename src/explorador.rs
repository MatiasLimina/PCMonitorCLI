//! Vista Explorador: todos los Sensores de la Instantánea, con un filtro.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::{Paragraph, Widget, Wrap};

use crate::acumulado::Acumulado;
use crate::colores::{
    CHAPA, CIAN_FOCO, CIEGO, FILA_ACTIVA, GRAFITO, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO, familia,
};
use crate::desplegable::{EN_SU_PANEL, desplazamiento};
use crate::fuente::{ClaseDeComponente, Componente, Id, Sensor, TipoDeSensor};
use crate::lienzo::{SIN_VALOR, acortar, ancho, pon, pon_a_la_derecha, vigas};
use crate::lista::{self, Lista};
use crate::marco::{self, Ayuda, Marco, titulo};
use crate::minimo::{Minimo, encabezado};
use crate::principales::{Contexto, Principales, regla};
use crate::tablero::Tablero;
use crate::tarjetas::nombre_corto;

/// Desde este ancho, los Componentes y los Tipos van en una columna al costado.
const ANCHO_CON_COSTADO: u16 = 110;
const COSTADO: u16 = 33;
/// Con menos ancho, el Tipo y el Componente del filtro no entran al lado de lo escrito.
const ANCHO_CON_ELEGIDOS: u16 = 64;
/// Lo que ocupan en la viga "94/240", las separaciones y los bordes.
const ANCHO_DEL_TITULO: u16 = 17;
/// Sin marco, lo que ocupan la barra, el cursor y por cuál Sensor va.
const ANCHO_DE_LA_CUENTA: u16 = 12;
/// Lo que se puede escribir en el filtro.
const LETRAS: usize = 38;
/// Lo que ocupan los Tipos de sensor con "Todos" y los bordes.
const ALTO_DE_LOS_TIPOS: u16 = TipoDeSensor::TODOS.len() as u16 + 3;

/// Un Componente de primer nivel.
#[derive(Clone, PartialEq)]
pub enum Raiz {
    /// La posición de su tarjeta. Toda la RAM comparte una.
    Tarjeta(usize),
    /// Los de clase "Otro".
    SinTarjeta(Id),
}

/// Lo que el explorador no puede hacer solo.
pub enum Pedido<'a> {
    Volver,
    Agrandar(Raiz, &'a Sensor),
    /// En el panel de su Componente. Si ya estaba, soltarlo.
    Fijar(Raiz, &'a Sensor),
}

/// Los Sensores propios de un Componente o de un subcomponente.
struct Grupo<'a> {
    de: Raiz,
    /// Desde el Componente de primer nivel: "Placa madre › Super I/O".
    camino: String,
    clase: ClaseDeComponente,
    /// Por Tipo de sensor.
    sensores: Vec<&'a Sensor>,
}

impl<'a> Grupo<'a> {
    /// Los de un Componente de primer nivel, sin los que no tienen Sensores.
    fn todos(de: &Raiz, componente: &'a Componente) -> Vec<Self> {
        let mut grupos = Vec::new();
        Self::agregar(&mut grupos, de, componente.clase, "", componente);
        grupos
    }

    fn agregar(
        grupos: &mut Vec<Self>,
        de: &Raiz,
        clase: ClaseDeComponente,
        padre: &str,
        componente: &'a Componente,
    ) {
        let camino = format!("{padre}{}", componente.nombre.trim());
        let hijos = format!("{camino} › ");
        let mut sensores: Vec<_> = componente.sensores.iter().collect();
        if !sensores.is_empty() {
            sensores.sort_by_key(|sensor| sensor.tipo as usize);
            grupos.push(Self {
                de: de.clone(),
                camino,
                clase,
                sensores,
            });
        }
        for subcomponente in &componente.subcomponentes {
            Self::agregar(grupos, de, clase, &hijos, subcomponente);
        }
    }

    /// `None` si no tiene tarjeta.
    fn principales<'c>(&self, contexto: &Contexto<'c>) -> Option<Principales<'c>> {
        match self.de {
            Raiz::Tarjeta(posicion) => Some(contexto.principales(posicion)),
            Raiz::SinTarjeta(_) => None,
        }
    }

    /// El título, con el número de la tarjeta si tiene.
    fn titulo(&self) -> String {
        match self.de {
            Raiz::Tarjeta(posicion) => format!("{} {}", posicion + 1, self.camino),
            Raiz::SinTarjeta(_) => self.camino.clone(),
        }
    }
}

/// Los que no tienen tarjeta.
fn sin_tarjeta<'a>(contexto: &Contexto<'a>) -> impl Iterator<Item = &'a Componente> {
    let todos = contexto.instantanea.componentes.iter();
    todos.filter(|c| c.clase == ClaseDeComponente::Otro)
}

/// Toda la Instantánea, en el orden de las tarjetas y con los demás al final.
fn grupos<'a>(contexto: &Contexto<'a>) -> Vec<Grupo<'a>> {
    let con_tarjeta = (0..contexto.tarjetas.cantidad()).flat_map(|posicion| {
        let tarjeta = contexto.tarjetas.tarjeta(posicion);
        let componentes = tarjeta.componentes(&contexto.instantanea.componentes);
        componentes.flat_map(move |c| Grupo::todos(&Raiz::Tarjeta(posicion), c))
    });
    let otros =
        sin_tarjeta(contexto).flat_map(|c| Grupo::todos(&Raiz::SinTarjeta(c.id.clone()), c));
    con_tarjeta.chain(otros).collect()
}

/// Los Componentes por los que se puede filtrar, con su nombre.
fn componentes(contexto: &Contexto) -> Vec<(Raiz, String)> {
    let tarjetas = contexto.tarjetas;
    let con_tarjeta = (0..tarjetas.cantidad()).map(|posicion| {
        (
            Raiz::Tarjeta(posicion),
            tarjetas.tarjeta(posicion).nombre.clone(),
        )
    });
    let otros =
        sin_tarjeta(contexto).map(|c| (Raiz::SinTarjeta(c.id.clone()), c.nombre.trim().into()));
    con_tarjeta.chain(otros).collect()
}

/// Sin tildes ni mayúsculas, para comparar.
fn llano(texto: &str) -> String {
    let letras = texto.chars().flat_map(char::to_lowercase);
    let sin_tilde = letras.map(|letra| match letra {
        'á' => 'a',
        'é' => 'e',
        'í' => 'i',
        'ó' => 'o',
        'ú' | 'ü' => 'u',
        'ñ' => 'n',
        otra => otra,
    });
    sin_tilde.collect()
}

#[derive(Default)]
struct Filtro {
    texto: String,
    tipo: Option<TipoDeSensor>,
    /// Con su nombre, por si deja de estar.
    componente: Option<(Raiz, String)>,
}

/// Un Sensor y qué partes del filtro cumple.
struct Fila<'a> {
    /// La posición de su grupo.
    grupo: usize,
    sensor: &'a Sensor,
    texto: bool,
    tipo: bool,
    componente: bool,
}

impl Filtro {
    fn activo(&self) -> bool {
        !self.texto.is_empty() || self.tipo.is_some() || self.componente.is_some()
    }

    /// Todos los Sensores, coincidan o no.
    fn revisar<'a>(&self, grupos: &[Grupo<'a>]) -> Vec<Fila<'a>> {
        let buscado = llano(&self.texto);
        let palabras: Vec<_> = buscado.split_whitespace().collect();
        let filas = grupos.iter().enumerate().flat_map(|(i, grupo)| {
            let componente = self
                .componente
                .as_ref()
                .is_none_or(|(de, _)| *de == grupo.de);
            let palabras = &palabras;
            grupo.sensores.iter().map(move |sensor| {
                let tipo = sensor.tipo;
                let todo = llano(&format!(
                    "{} {} {} {} {}",
                    grupo.camino,
                    grupo.clase.nombre(),
                    tipo.nombre(),
                    sensor.nombre,
                    tipo.unidad()
                ));
                Fila {
                    grupo: i,
                    sensor,
                    texto: palabras.iter().all(|palabra| todo.contains(palabra)),
                    tipo: self.tipo.is_none_or(|elegido| elegido == tipo),
                    componente,
                }
            })
        });
        filas.collect()
    }

    /// Lo que se dice si nada coincide.
    fn sin_resultados(&self) -> String {
        if !self.activo() {
            return "No hay Sensores".into();
        }
        let mut texto = String::from("Ningún Sensor coincide");
        if !self.texto.is_empty() {
            texto += &format!(" con \"{}\"", self.texto);
        }
        if let Some(tipo) = self.tipo {
            texto += &format!(" en {}", tipo.nombre());
        }
        if let Some((_, nombre)) = &self.componente {
            texto += &format!(" de {nombre}");
        }
        texto + ".\n\nEsc borra el filtro."
    }
}

impl Fila<'_> {
    fn coincide(&self) -> bool {
        self.texto && self.tipo && self.componente
    }
}

#[derive(Default)]
pub struct Explorador {
    filtro: Filtro,
    /// Si las letras y los números van al filtro. Si no, son órdenes sobre la lista.
    escribiendo: bool,
    lista: Lista<Id>,
    /// Los que coinciden, en el orden en que se ven.
    hallados: Vec<Id>,
}

impl Explorador {
    pub fn escribiendo(&self) -> bool {
        self.escribiendo
    }

    /// Se entra a la vista, con el filtro listo para escribir.
    pub fn abrir(&mut self, contexto: &Contexto) {
        self.escribiendo = true;
        self.filtrar(contexto);
    }

    /// Hay una Instantánea nueva: lo elegido sigue elegido, y el filtro queda como estaba.
    pub fn actualizar(&mut self, contexto: &Contexto) {
        let hallados = self.buscar(contexto);
        self.lista.actualizar(&self.hallados, &hallados);
        self.hallados = hallados;
    }

    fn buscar(&self, contexto: &Contexto) -> Vec<Id> {
        let filas = self.filtro.revisar(&grupos(contexto)).into_iter();
        let hallados = filas.filter(Fila::coincide);
        hallados.map(|fila| fila.sensor.id.clone()).collect()
    }

    /// Cambió el filtro: se vuelve a empezar por el primero.
    fn filtrar(&mut self, contexto: &Contexto) {
        self.lista = Lista::default();
        self.hallados.clear();
        self.actualizar(contexto);
    }

    pub fn tecla<'a>(&mut self, tecla: KeyEvent, contexto: &Contexto<'a>) -> Option<Pedido<'a>> {
        match tecla.code {
            KeyCode::Right | KeyCode::Left => {
                self.otro_tipo(tecla.code == KeyCode::Right);
                self.filtrar(contexto);
            }
            KeyCode::Tab | KeyCode::BackTab => {
                self.otro_componente(tecla.code == KeyCode::Tab, contexto);
                self.filtrar(contexto);
            }
            KeyCode::Esc => {
                let borra = self.esc_borra();
                self.filtro = Filtro::default();
                if !borra {
                    return Some(Pedido::Volver);
                }
                self.abrir(contexto);
            }
            _ if self.escribiendo => self.escribir(tecla, contexto),
            otra => return self.ordenar(otra, contexto),
        }
        None
    }

    /// Si `Esc` borra el filtro en vez de salir.
    fn esc_borra(&self) -> bool {
        self.filtro.activo() && (self.escribiendo || self.hallados.is_empty())
    }

    /// Da la vuelta por los Tipos, pasando por "todos".
    fn otro_tipo(&mut self, adelante: bool) {
        let opciones: Vec<_> = std::iter::once(None)
            .chain(TipoDeSensor::TODOS.map(Some))
            .collect();
        let actual = opciones.iter().position(|tipo| *tipo == self.filtro.tipo);
        self.filtro.tipo = opciones[siguiente(actual, opciones.len(), adelante)];
    }

    /// Lo mismo, por los Componentes.
    fn otro_componente(&mut self, adelante: bool, contexto: &Contexto) {
        let con_nombre = componentes(contexto).into_iter().map(Some);
        let mut opciones: Vec<_> = std::iter::once(None).chain(con_nombre).collect();
        let elegido = self.filtro.componente.as_ref().map(|(de, _)| de);
        let mut des = opciones
            .iter()
            .map(|opcion| opcion.as_ref().map(|(de, _)| de));
        let actual = des.position(|de| de == elegido);
        let siguiente = siguiente(actual, opciones.len(), adelante);
        self.filtro.componente = opciones.swap_remove(siguiente);
    }

    fn escribir(&mut self, tecla: KeyEvent, contexto: &Contexto) {
        match tecla.code {
            KeyCode::Enter | KeyCode::Down => {
                self.escribiendo = self.hallados.is_empty();
                return;
            }
            KeyCode::Backspace => {
                self.filtro.texto.pop();
            }
            KeyCode::Char(letra) => {
                let con = |tecla_modificadora| tecla.modifiers.contains(tecla_modificadora);
                // Las dos juntas son AltGr.
                let es_texto = con(KeyModifiers::CONTROL) == con(KeyModifiers::ALT);
                if !es_texto || self.filtro.texto.chars().count() >= LETRAS {
                    return;
                }
                self.filtro.texto.push(letra);
            }
            _ => return,
        }
        self.filtrar(contexto);
    }

    fn ordenar<'a>(&mut self, tecla: KeyCode, contexto: &Contexto<'a>) -> Option<Pedido<'a>> {
        match tecla {
            KeyCode::Char('/') => self.escribiendo = true,
            KeyCode::Up if self.lista.posicion(&self.hallados).unwrap_or(0) == 0 => {
                self.escribiendo = true;
            }
            KeyCode::Char(numero @ '1'..='9') => {
                let posicion = contexto.tarjetas.con_numero(numero)?;
                let de = Raiz::Tarjeta(posicion);
                let nombre = contexto.tarjetas.tarjeta(posicion).nombre.clone();
                let elegido = self.filtro.componente.take();
                let repetido = elegido.is_some_and(|(elegido, _)| elegido == de);
                self.filtro.componente = (!repetido).then_some((de, nombre));
                self.filtrar(contexto);
            }
            KeyCode::Enter | KeyCode::Char('p') => {
                let elegido = self.lista.seleccion()?;
                let (de, sensor) = grupos(contexto).into_iter().find_map(|grupo| {
                    let sensor = grupo.sensores.iter().find(|s| s.id == *elegido)?;
                    Some((grupo.de, *sensor))
                })?;
                return Some(match tecla {
                    KeyCode::Enter => Pedido::Agrandar(de, sensor),
                    _ => Pedido::Fijar(de, sensor),
                });
            }
            otra => self.lista.tecla(otra, &self.hallados),
        }
        None
    }

    pub fn dibujar(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        contexto: &Contexto,
        tablero: &Tablero,
    ) {
        let tarjetas = contexto.tarjetas;
        let marco = Marco::new(frame.area(), area, tarjetas).con_tarjetas();
        let buffer = frame.buffer_mut();
        let grupos = grupos(contexto);
        let filas = self.filtro.revisar(&grupos);
        marco.barra(buffer, self.ayudas(tarjetas.cantidad()));
        let del_filtro = self.filtro.componente.as_ref().map(|(de, _)| de);
        let enfocada = match del_filtro {
            Some(Raiz::Tarjeta(posicion)) => Some(*posicion),
            _ => None,
        };
        if let Some(pie) = marco.pie.filter(|_| !marco.completo) {
            // Las Lecturas están en la tabla.
            tarjetas.dibujar_en_un_renglon(buffer, pie, enfocada, false, contexto);
        } else if let Some(pie) = marco.pie {
            let coinciden = |posicion| {
                let de = Raiz::Tarjeta(posicion);
                let filas = filas.iter().filter(|f| f.texto && f.tipo);
                let cantidad = filas.filter(|f| grupos[f.grupo].de == de).count();
                vec![format!("coinciden {cantidad}")]
            };
            tarjetas.dibujar(buffer, pie, enfocada, coinciden, contexto);
        }
        let zona = marco.zona;
        if !marco::se_distingue(zona) {
            self.sin_marco(buffer, zona, contexto, &grupos, &filas);
            return;
        }
        let con_costado = zona.width >= ANCHO_CON_COSTADO;
        let corrida = if con_costado { COSTADO - 1 } else { 0 };
        let derecha = Rect {
            x: zona.x + corrida,
            width: zona.width - corrida,
            ..zona
        };
        if con_costado {
            let costado = Rect {
                width: COSTADO,
                ..zona
            };
            self.costado(buffer, costado, derecha, contexto, &grupos, &filas);
        } else {
            vigas(buffer, &[derecha]);
        }

        let total = filas.len();
        let filas: Vec<_> = filas.into_iter().filter(Fila::coincide).collect();
        let elegidos = self.tipo_y_componente(derecha.width);
        // Sin lugar al lado de lo escrito, van en la viga.
        if let Some(elegidos) = elegidos.filter(|_| derecha.width < ANCHO_CON_ELEGIDOS) {
            let texto = format!("{}/{total}", filas.len());
            titulo(buffer, derecha, &texto, &[&elegidos], false);
        } else {
            let texto = format!("{} de {total} Sensores", filas.len());
            titulo(buffer, derecha, &texto, &[EN_SU_PANEL], false);
        }
        self.renglon_del_filtro(buffer, derecha, con_costado);
        let resto = Rect {
            y: derecha.y + 2,
            height: derecha.height - 3,
            ..derecha
        };
        if filas.is_empty() {
            let lugar = Rect {
                x: resto.x + 2,
                y: resto.y + 1,
                width: resto.width - 4,
                height: resto.height - 1,
            };
            let aviso = Paragraph::new(self.filtro.sin_resultados());
            aviso
                .style(Style::new().fg(TINTA_FRIA))
                .wrap(Wrap { trim: true })
                .render(lugar, buffer);
            return;
        }
        self.tabla(buffer, resto, contexto, &grupos, &filas, tablero);
    }

    /// El Tipo y el Componente por los que se filtra, para la viga de un panel de ese ancho.
    /// `None` si no se filtra por ninguno.
    fn tipo_y_componente(&self, columnas: u16) -> Option<String> {
        let tipo = self.filtro.tipo.map(TipoDeSensor::nombre);
        let nombre = self.filtro.componente.as_ref().map(|(_, nombre)| nombre);
        let caben = columnas.saturating_sub(ANCHO_DEL_TITULO);
        match (tipo, nombre) {
            (None, None) => None,
            (Some(tipo), None) => Some(acortar(tipo, caben)),
            (None, Some(nombre)) => Some(nombre_corto(nombre, caben)),
            (Some(tipo), Some(nombre)) => {
                // Se reparten el lugar.
                let nombre = nombre_corto(nombre, caben.saturating_sub(ancho(tipo) + 2).max(8));
                let tipo = acortar(tipo, caben.saturating_sub(ancho(&nombre) + 2));
                Some(format!("{tipo}, {nombre}"))
            }
        }
    }

    /// Donde no se distingue un panel: lo escrito y un renglón por Sensor. Con uno solo, el
    /// Sensor elegido.
    fn sin_marco(
        &mut self,
        buffer: &mut Buffer,
        zona: Rect,
        contexto: &Contexto,
        grupos: &[Grupo],
        filas: &[Fila],
    ) {
        let filas: Vec<_> = filas.iter().filter(|fila| fila.coincide()).collect();
        let elegido = self.lista.posicion(&self.hallados);
        let mut area = zona;
        if area.height > 1 {
            // Si no entra todo, se ve lo último que se escribió.
            let caben = usize::from(area.width.saturating_sub(ANCHO_DE_LA_CUENTA));
            let escrito = &self.filtro.texto;
            let sobran = escrito.chars().count().saturating_sub(caben);
            let escrito: String = escrito.chars().skip(sobran).collect();
            let cursor = if self.escribiendo { "█" } else { "" };
            let mut texto = format!("/ {escrito}{cursor}");
            let lugar = area
                .width
                .saturating_sub(ancho(&texto) + ANCHO_DE_LA_CUENTA);
            if let Some(elegidos) = self.tipo_y_componente(lugar + ANCHO_DEL_TITULO)
                && lugar >= 8
            {
                texto += &format!(" {elegidos}");
            }
            encabezado(buffer, area, &texto, elegido, filas.len());
            area.y += 1;
            area.height -= 1;
        }
        self.lista.medir(area.height);
        if filas.is_empty() {
            let aviso = Paragraph::new(self.filtro.sin_resultados());
            aviso
                .style(Style::new().fg(TINTA_FRIA))
                .wrap(Wrap { trim: true })
                .render(area, buffer);
            return;
        }
        let desde = lista::desde(elegido, filas.len(), area.height);
        for ((i, fila), lugar) in filas.iter().enumerate().skip(desde).zip(area.rows()) {
            let sensor = fila.sensor;
            let principales = grupos[fila.grupo].principales(contexto);
            let motivo = principales.map_or("sin Lectura", |p| p.motivo_de(sensor));
            let minimo = Minimo::de_una_lista(&sensor.nombre, sensor, motivo, elegido == Some(i));
            minimo.dibujar(buffer, lugar, contexto.acumulado);
        }
    }

    /// Lo escrito. Sin la columna del costado, dice también el Tipo y el Componente.
    fn renglon_del_filtro(&self, buffer: &mut Buffer, lugar: Rect, con_costado: bool) {
        let (x, y) = (lugar.x + 2, lugar.y + 1);
        let fin = lugar.right() - 2;
        let columnas = if con_costado { 60 } else { 37 }.min(fin - x);
        let fondo = if self.escribiendo {
            FILA_ACTIVA
        } else {
            GRAFITO
        };
        let base = Style::new().bg(fondo);
        pon(buffer, x, y, &" ".repeat(columnas.into()), base);
        pon(buffer, x, y, "/", base.fg(TINTA_MANDO).bold());
        // Si no entra todo, se ve lo último que se escribió.
        let caben = usize::from(columnas - 3);
        let texto = &self.filtro.texto;
        let sobran = texto.chars().count().saturating_sub(caben);
        let texto: String = texto.chars().skip(sobran).collect();
        let sigue = pon(buffer, x + 2, y, &texto, base.fg(TINTA_FRIA).bold());
        if self.escribiendo {
            pon(buffer, sigue, y, " ", Style::new().bg(TINTA_FRIA));
        }
        if texto.is_empty() {
            let ayuda = if self.escribiendo {
                "nombre, Tipo, unidad o Componente"
            } else {
                "sin texto"
            };
            let ayuda = acortar(ayuda, columnas - 4);
            pon(buffer, x + 4, y, &ayuda, base.fg(TINTA_APOYO));
        }
        let x = x + columnas + 2;
        if con_costado || x >= fin || lugar.width < ANCHO_CON_ELEGIDOS {
            return;
        }
        let tipo = self
            .filtro
            .tipo
            .map_or("todos los Tipos", TipoDeSensor::nombre);
        let componente = self.filtro.componente.as_ref();
        let texto = match componente {
            Some((_, nombre)) => {
                let caben = (fin - x).saturating_sub(ancho(tipo) + 2);
                format!("{tipo}, {}", nombre_corto(nombre, caben))
            }
            None => tipo.into(),
        };
        let texto = acortar(&texto, fin - x);
        pon(buffer, x, y, &texto, Style::new().fg(TINTA_APOYO));
    }

    /// Los Componentes, los Tipos y, si hay lugar, el Sensor elegido. Cada número es cuántos
    /// se verían al elegir esa opción.
    fn costado(
        &self,
        buffer: &mut Buffer,
        lugar: Rect,
        derecha: Rect,
        contexto: &Contexto,
        grupos: &[Grupo],
        filas: &[Fila],
    ) {
        let componentes = componentes(contexto);
        // "Todos" y los bordes. Si no entra, los Tipos tienen prioridad.
        let alto = componentes.len() as u16 + 3;
        let tope = (lugar.height + 1).saturating_sub(ALTO_DE_LOS_TIPOS);
        let alto = alto.min(tope.max(lugar.height / 2)).max(3);
        let arriba = Rect {
            height: alto,
            ..lugar
        };
        let abajo = Rect {
            y: arriba.bottom() - 1,
            height: lugar.height - alto + 1,
            ..lugar
        };
        vigas(buffer, &[arriba, abajo, derecha]);
        titulo(buffer, arriba, "Componente", &["Tab"], false);
        titulo(buffer, abajo, "Tipo de sensor", &["← →"], false);

        let del_filtro = self.filtro.componente.as_ref().map(|(de, _)| de);
        let sin_componente = || filas.iter().filter(|f| f.texto && f.tipo);
        let digitos = contexto.tarjetas.cantidad().to_string().len();
        let mut opciones = vec![Opcion {
            texto: "Todos".into(),
            cantidad: sin_componente().count(),
            elegida: del_filtro.is_none(),
            color: None,
        }];
        opciones.extend(componentes.iter().map(|(de, nombre)| {
            let numero = match de {
                Raiz::Tarjeta(posicion) => (posicion + 1).to_string(),
                Raiz::SinTarjeta(_) => String::new(),
            };
            let caben = lugar.width - 10 - digitos as u16;
            Opcion {
                texto: format!("{numero:>digitos$} {}", nombre_corto(nombre, caben)),
                cantidad: sin_componente()
                    .filter(|f| grupos[f.grupo].de == *de)
                    .count(),
                elegida: del_filtro == Some(de),
                color: None,
            }
        }));
        self.opciones(buffer, arriba, &opciones);

        let sin_tipo = || filas.iter().filter(|f| f.texto && f.componente);
        let mut opciones = vec![Opcion {
            texto: "Todos".into(),
            cantidad: sin_tipo().count(),
            elegida: self.filtro.tipo.is_none(),
            color: None,
        }];
        opciones.extend(TipoDeSensor::TODOS.map(|tipo| Opcion {
            texto: tipo.nombre().into(),
            cantidad: sin_tipo().filter(|f| f.sensor.tipo == tipo).count(),
            elegida: self.filtro.tipo == Some(tipo),
            color: Some(familia(tipo).medio),
        }));
        self.opciones(buffer, abajo, &opciones);

        let y = abajo.y + 1 + opciones.len() as u16 + 1;
        let elegido = filas
            .iter()
            .find(|f| Some(&f.sensor.id) == self.lista.seleccion());
        if let Some(fila) = elegido.filter(|_| y + 4 < abajo.bottom()) {
            let sensor = fila.sensor;
            for (y, (texto, estilo)) in (y..).zip([
                ("Elegido", Style::new().fg(CIEGO)),
                (&sensor.nombre, Style::new().fg(TINTA_FRIA).bold()),
                (
                    sensor.tipo.nombre(),
                    Style::new().fg(familia(sensor.tipo).vivo),
                ),
                (&grupos[fila.grupo].camino, Style::new().fg(TINTA_APOYO)),
            ]) {
                let texto = acortar(texto, lugar.width - 4);
                pon(buffer, lugar.x + 2, y, &texto, estilo);
            }
        }
    }

    /// Un renglón por opción. Si no entran todas, siempre se ve la elegida.
    fn opciones(&self, buffer: &mut Buffer, lugar: Rect, opciones: &[Opcion]) {
        let area = Rect {
            x: lugar.x + 1,
            y: lugar.y + 1,
            width: lugar.width - 2,
            height: lugar.height - 2,
        };
        let elegida = opciones.iter().position(|opcion| opcion.elegida);
        let desde = lista::desde(elegida, opciones.len(), area.height);
        for (opcion, fila) in opciones[desde..].iter().zip(area.rows()) {
            let mut estilo = Style::new().fg(if opcion.cantidad == 0 {
                CIEGO
            } else {
                TINTA_APOYO
            });
            if opcion.elegida {
                // Se enciende cuando las teclas ya no van al texto.
                estilo = if self.escribiendo {
                    Style::new().fg(TINTA_FRIA).bg(FILA_ACTIVA)
                } else {
                    Style::new().fg(GRAFITO).bg(TINTA_APOYO)
                };
                estilo = estilo.bold();
                buffer.set_style(fila, estilo);
                pon(buffer, fila.x, fila.y, "►", estilo);
            } else if let Some(color) = opcion.color {
                pon(buffer, fila.x + 1, fila.y, "▌", Style::new().fg(color));
            }
            pon(buffer, fila.x + 2, fila.y, &opcion.texto, estilo);
            let cantidad = opcion.cantidad.to_string();
            pon_a_la_derecha(buffer, fila.right() - 1, fila.y, &cantidad, estilo);
        }
        desplazamiento(buffer, area, desde, opciones.len());
    }

    /// `lugar` va de borde a borde y empieza en el encabezado.
    fn tabla(
        &mut self,
        buffer: &mut Buffer,
        lugar: Rect,
        contexto: &Contexto,
        grupos: &[Grupo],
        filas: &[Fila],
        tablero: &Tablero,
    ) {
        // De todos, no solo de los que coinciden: al filtrar, las columnas no se corren.
        let nombres = grupos.iter().flat_map(|grupo| &grupo.sensores);
        let largo = nombres.map(|sensor| ancho(&sensor.nombre)).max();
        let columnas = Columnas::new(lugar, largo.unwrap_or(0));
        columnas.encabezado(buffer, lugar.y);
        let area = Rect {
            x: lugar.x + 1,
            y: lugar.y + 1,
            width: lugar.width - 2,
            height: lugar.height - 1,
        };
        self.lista.medir(area.height);

        // `None` es el título del grupo.
        let mut renglones = Vec::new();
        for (i, fila) in filas.iter().enumerate() {
            if i == 0 || filas[i - 1].grupo != fila.grupo {
                renglones.push((fila.grupo, None));
            }
            renglones.push((fila.grupo, Some(fila.sensor)));
        }
        let elegido = self.lista.seleccion();
        let es_el_elegido = |sensor: &Sensor| Some(&sensor.id) == elegido;
        let actual = renglones
            .iter()
            .position(|(_, s)| s.is_some_and(es_el_elegido));
        let desde = lista::desde(actual, renglones.len(), area.height);
        for ((grupo, sensor), fila) in renglones[desde..].iter().zip(area.rows()) {
            let grupo = &grupos[*grupo];
            let Some(sensor) = *sensor else {
                let estilo = Style::new().fg(TINTA_FRIA).bg(CHAPA).bold();
                buffer.set_style(fila, estilo);
                let titulo = acortar(&grupo.titulo(), fila.width - 1);
                pon(buffer, fila.x + 1, fila.y, &titulo, estilo);
                continue;
            };
            let principales = grupo.principales(contexto);
            let motivo = principales.map_or("sin Lectura", |p| p.motivo_de(sensor));
            let fijo = principales.is_some_and(|p| tablero.en_su_panel(&p, sensor));
            let elegido = es_el_elegido(sensor);
            if elegido {
                buffer.set_style(fila, Style::new().bg(FILA_ACTIVA));
                let marca = Style::new().fg(TINTA_FRIA).bold();
                pon(buffer, fila.x, fila.y, "►", marca);
            }
            if fijo {
                pon(buffer, fila.x + 2, fila.y, "■", Style::new().fg(CIAN_FOCO));
            }
            columnas.fila(buffer, fila.y, sensor, contexto.acumulado, motivo, elegido);
        }
        desplazamiento(buffer, area, desde, renglones.len());
    }

    fn ayudas(&self, tarjetas: usize) -> Vec<Ayuda> {
        let esc = if self.esc_borra() { "borrar" } else { "volver" };
        if self.escribiendo {
            return marco::ayudas(&[
                (true, "A-Z", "filtrar", 0),
                (true, "↓ Enter", "lista", 0),
                (true, "← →", "Tipo", 0),
                (true, "Tab", "Componente", 0),
                (true, "Esc", esc, 0),
            ]);
        }
        let componente = match tarjetas {
            0 => "Tab".into(),
            _ => format!("{} Tab", marco::numeros(tarjetas)),
        };
        marco::ayudas(&[
            (true, "↑↓", "elegir", 3),
            (true, "← →", "Tipo", 0),
            (true, &componente, "Componente", 2),
            (true, "p", "fijar", 0),
            (true, "Enter", "en grande", 0),
            (true, "/", "filtrar", 1),
            (true, "r", "Mín/Máx", 4),
            (true, "g", "caracteres", 6),
            (true, "q", "salir", 5),
            marco::AYUDA,
            (true, "Esc", esc, 0),
        ])
    }
}

/// La posición que sigue, dando la vuelta. Si la actual ya no está, la primera.
fn siguiente(actual: Option<usize>, cantidad: usize, adelante: bool) -> usize {
    let paso = if adelante { 1 } else { cantidad - 1 };
    actual.map_or(0, |actual| (actual + paso) % cantidad)
}

/// Una opción del costado.
struct Opcion {
    texto: String,
    cantidad: usize,
    elegida: bool,
    color: Option<Color>,
}

/// Dónde va cada dato de una fila. Sin ancho para todo, primero se van el Tipo y la regla y
/// después el Mín y el Máx.
struct Columnas {
    nombre: u16,
    tipo: Option<u16>,
    /// Donde termina la Lectura.
    lectura: u16,
    /// Donde termina el Mín.
    min: Option<u16>,
    /// Donde empieza el Máx.
    max: u16,
}

impl Columnas {
    /// `lugar` incluye los bordes. `largo` es el del nombre más largo: si hace falta, le saca
    /// lugar a la regla.
    fn new(lugar: Rect, largo: u16) -> Self {
        let (nombre, fin) = (lugar.x + 5, lugar.right() - 2);
        let util = fin - nombre;
        let con_tipo = util >= 97;
        let con_extremos = util >= 47;
        let fijas = if con_extremos { 35 } else { 15 };
        let del_nombre = if con_tipo {
            26
        } else {
            (util - fijas).min(if con_extremos { largo.max(24) } else { util })
        };
        let tipo = nombre + del_nombre;
        let lectura = tipo + if con_tipo { 23 } else { 0 } + 8;
        Self {
            nombre,
            tipo: con_tipo.then_some(tipo),
            lectura,
            min: con_extremos.then_some(lectura + 17),
            max: fin - 9,
        }
    }

    fn encabezado(&self, buffer: &mut Buffer, y: u16) {
        let ciego = Style::new().fg(CIEGO);
        pon(buffer, self.nombre, y, "Sensor", ciego);
        if let Some(tipo) = self.tipo {
            pon(buffer, tipo, y, "Tipo", ciego);
        }
        pon_a_la_derecha(buffer, self.lectura, y, "Lectura", ciego);
        let Some(min) = self.min else {
            return;
        };
        pon_a_la_derecha(buffer, min, y, "Mín", ciego);
        // Se lee de corrido con el "Máx" que sigue.
        let recorrido = "recorrido desde Mín hasta";
        let x = self.max.saturating_sub(ancho(recorrido) + 1);
        if x > min {
            pon(buffer, x, y, recorrido, ciego);
        }
        pon(buffer, self.max, y, "Máx", ciego);
    }

    fn fila(
        &self,
        buffer: &mut Buffer,
        y: u16,
        sensor: &Sensor,
        acumulado: &Acumulado,
        motivo: &str,
        elegido: bool,
    ) {
        let ciego = Style::new().fg(CIEGO);
        let apoyo = Style::new().fg(TINTA_APOYO);
        let tipo = sensor.tipo;
        let (numero, color) = match sensor.lectura {
            Some(lectura) => (tipo.numero(lectura), familia(tipo).vivo),
            // Sin la columna del Mín, la causa va pegada y le saca lugar al nombre.
            None if self.min.is_none() => (format!("{SIN_VALOR} {motivo}"), CIEGO),
            None => (SIN_VALOR.into(), CIEGO),
        };
        let estilo = Style::new().fg(color).bold();
        let corrida = if sensor.lectura.is_none() && self.min.is_none() {
            8
        } else {
            0
        };
        pon_a_la_derecha(buffer, self.lectura + corrida, y, &numero, estilo);

        // Una Lectura muy larga le saca lugar al nombre.
        let fin = (self.lectura + corrida).saturating_sub(ancho(&numero) + 1);
        let fin = self.tipo.map_or(fin, |tipo| tipo - 1);
        let nombre = acortar(&sensor.nombre, fin.saturating_sub(self.nombre));
        let estilo = if elegido {
            apoyo.fg(TINTA_FRIA).bold()
        } else {
            apoyo
        };
        pon(buffer, self.nombre, y, &nombre, estilo);
        if let Some(columna) = self.tipo {
            pon(buffer, columna, y, tipo.nombre(), ciego);
        }

        let extremos = acumulado.min_max(&sensor.id).filter(|_| self.min.is_some());
        if sensor.lectura.is_some() {
            pon(buffer, self.lectura + 1, y, tipo.unidad(), ciego);
            let cambio = acumulado.cambio(sensor).map_or("", |(marca, _)| marca);
            pon(buffer, self.lectura + 6, y, cambio, apoyo.bold());
        } else if extremos.is_none() && self.min.is_some() {
            // Ocupa también el lugar del Mín y el Máx.
            let motivo = acortar(motivo, self.max + 8 - self.lectura);
            pon(buffer, self.lectura + 1, y, &motivo, ciego);
        }
        let Some((extremos, min)) = extremos.zip(self.min) else {
            return;
        };
        pon_a_la_derecha(buffer, min, y, &tipo.numero(extremos.min), ciego);
        pon(buffer, self.max, y, &tipo.numero(extremos.max), ciego);
        let lugar = Rect::new(min + 1, y, self.max.saturating_sub(min + 2), 1);
        if lugar.width >= 8 {
            regla(
                buffer,
                lugar,
                acumulado,
                sensor,
                sensor.lectura,
                familia(tipo).vivo,
            );
        }
    }
}
