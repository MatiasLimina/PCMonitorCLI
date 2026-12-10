//! PROTOTIPO DESCARTABLE — Ticket #8: Comportamiento del dashboard en vivo.
//!
//! Pregunta que responde:
//! 1. Estructura del árbol de Componentes y Sensores con columnas Valor / Mín / Máx y unidades.
//! 2. Navegación con teclado (scroll, colapsar/expandir, salir).
//! 3. Cadencia de refresco y cómo se percibe el cambio de Lecturas.
//! 4. Dónde y cómo aparece la Limitación de permisos ("faltan datos: abrí como administrador").
//!
//! Tres variantes estructurales cambiables en vivo (1 / 2 / 3):
//! - A: Árbol estilo HWMonitor (Componente -> Tipo de sensor -> Sensor)
//! - B: Árbol directo sin subgrupos de Tipo (Componente -> Sensor + columna Tipo)
//! - C: Panel dividido maestro-detalle (Componentes a la izquierda | Sensores a la derecha)

mod fake_source;
mod model;

use std::collections::{BTreeMap, HashSet};
use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState};
use ratatui::{Frame, Terminal};

use fake_source::FuenteFalsa;
use model::{
    AcumuladorMinMax, Componente, DireccionCambio, EstadoSensor, Instantanea, Sensor, TipoSensor,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Variante {
    ArbolHWMonitor,
    ArbolDirecto,
    PanelDividido,
}

impl Variante {
    fn etiqueta(self) -> &'static str {
        match self {
            Self::ArbolHWMonitor => "1: Árbol HWMonitor (Comp → Tipo → Sensor)",
            Self::ArbolDirecto => "2: Árbol directo (Comp → Sensor + col. Tipo)",
            Self::PanelDividido => "3: Panel dividido (Componentes | Sensores)",
        }
    }

    fn siguiente(self) -> Self {
        match self {
            Self::ArbolHWMonitor => Self::ArbolDirecto,
            Self::ArbolDirecto => Self::PanelDividido,
            Self::PanelDividido => Self::ArbolHWMonitor,
        }
    }

    fn anterior(self) -> Self {
        match self {
            Self::ArbolHWMonitor => Self::PanelDividido,
            Self::ArbolDirecto => Self::ArbolHWMonitor,
            Self::PanelDividido => Self::ArbolDirecto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FeedbackCambio {
    Ninguno,
    Flecha,
    Destello,
}

impl FeedbackCambio {
    fn etiqueta(self) -> &'static str {
        match self {
            Self::Ninguno => "Ninguno",
            Self::Flecha => "Flecha ↑↓",
            Self::Destello => "Destello",
        }
    }

    fn siguiente(self) -> Self {
        match self {
            Self::Ninguno => Self::Flecha,
            Self::Flecha => Self::Destello,
            Self::Destello => Self::Ninguno,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UbicacionLimitacion {
    BannerSuperior,
    BannerInferior,
    Descartable,
}

impl UbicacionLimitacion {
    fn etiqueta(self) -> &'static str {
        match self {
            Self::BannerSuperior => "Banner superior",
            Self::BannerInferior => "Banner inferior",
            Self::Descartable => "Superior descartable [x]",
        }
    }

    fn siguiente(self) -> Self {
        match self {
            Self::BannerSuperior => Self::BannerInferior,
            Self::BannerInferior => Self::Descartable,
            Self::Descartable => Self::BannerSuperior,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FocoDividido {
    Componentes,
    Sensores,
}

#[derive(Debug, Clone)]
enum FilaArbol {
    Componente {
        clave: String,
        nombre: String,
        profundidad: usize,
        padre: Option<usize>,
        total_sensores: usize,
    },
    GrupoTipo {
        clave: String,
        tipo: TipoSensor,
        profundidad: usize,
        padre: Option<usize>,
        cantidad: usize,
    },
    Sensor {
        sensor: Sensor,
        profundidad: usize,
        padre: Option<usize>,
    },
}

impl FilaArbol {
    fn clave_colapsable(&self) -> Option<&str> {
        match self {
            Self::Componente { clave, .. } | Self::GrupoTipo { clave, .. } => Some(clave),
            Self::Sensor { .. } => None,
        }
    }

    fn padre(&self) -> Option<usize> {
        match self {
            Self::Componente { padre, .. }
            | Self::GrupoTipo { padre, .. }
            | Self::Sensor { padre, .. } => *padre,
        }
    }
}

#[derive(Debug, Clone)]
struct FilaComp {
    id: String,
    nombre: String,
    profundidad: usize,
    tiene_hijos: bool,
    padre: Option<usize>,
    total_sensores: usize,
}

#[derive(Debug, Clone)]
enum FilaDetalle {
    EncabezadoComp(String),
    EncabezadoTipo(TipoSensor),
    Sensor(Sensor),
}

const CADENCIAS_MS: &[u64] = &[250, 500, 1000, 2000];

struct App {
    fuente: FuenteFalsa,
    instantanea: Instantanea,
    acumulador: AcumuladorMinMax,
    variante: Variante,
    cadencia_idx: usize,
    feedback: FeedbackCambio,
    sin_admin: bool,
    ubicacion_limitacion: UbicacionLimitacion,
    limitacion_descartada: bool,
    pausado: bool,
    ticks: u64,
    ultimo_tick: Instant,
    colapsados: HashSet<String>,
    tabla_arbol: TableState,
    // Estado específico de Variante C (Panel dividido)
    foco_dividido: FocoDividido,
    tabla_comps: TableState,
    tabla_detalle: TableState,
}

impl App {
    fn nueva() -> Self {
        let mut fuente = FuenteFalsa::nueva();
        let sin_admin = false;
        let instantanea = fuente.pedir_instantanea(sin_admin);
        let mut acumulador = AcumuladorMinMax::default();
        acumulador.actualizar(&instantanea);

        let mut tabla_arbol = TableState::default();
        tabla_arbol.select(Some(0));
        let mut tabla_comps = TableState::default();
        tabla_comps.select(Some(0));
        let mut tabla_detalle = TableState::default();
        tabla_detalle.select(Some(0));

        Self {
            fuente,
            instantanea,
            acumulador,
            variante: Variante::ArbolHWMonitor,
            cadencia_idx: 2, // 1000 ms (decisión #7)
            feedback: FeedbackCambio::Flecha,
            sin_admin,
            ubicacion_limitacion: UbicacionLimitacion::BannerSuperior,
            limitacion_descartada: false,
            pausado: false,
            ticks: 1,
            ultimo_tick: Instant::now(),
            colapsados: HashSet::new(),
            tabla_arbol,
            foco_dividido: FocoDividido::Componentes,
            tabla_comps,
            tabla_detalle,
        }
    }

    fn cadencia(&self) -> Duration {
        Duration::from_millis(CADENCIAS_MS[self.cadencia_idx])
    }

    fn cadencia_texto(&self) -> String {
        let ms = CADENCIAS_MS[self.cadencia_idx];
        if ms >= 1000 {
            format!("{} s", ms / 1000)
        } else {
            format!("{ms} ms")
        }
    }

    fn refrescar(&mut self) {
        self.instantanea = self.fuente.pedir_instantanea(self.sin_admin);
        self.acumulador.actualizar(&self.instantanea);
        self.ticks += 1;
        self.ultimo_tick = Instant::now();
        self.ajustar_selecciones();
    }

    fn contar_sensores_totales(&self) -> usize {
        self.instantanea
            .componentes
            .iter()
            .map(contar_sensores_comp)
            .sum()
    }

    fn construir_filas_arbol(&self, agrupar_por_tipo: bool) -> Vec<FilaArbol> {
        let mut filas = Vec::new();
        for comp in &self.instantanea.componentes {
            self.agregar_comp_arbol(comp, 0, None, agrupar_por_tipo, &mut filas);
        }
        filas
    }

    fn agregar_comp_arbol(
        &self,
        comp: &Componente,
        profundidad: usize,
        padre: Option<usize>,
        agrupar_por_tipo: bool,
        filas: &mut Vec<FilaArbol>,
    ) {
        let clave = format!("comp:{}", comp.id);
        let idx_actual = filas.len();
        filas.push(FilaArbol::Componente {
            clave: clave.clone(),
            nombre: comp.nombre.clone(),
            profundidad,
            padre,
            total_sensores: contar_sensores_comp(comp),
        });

        if self.colapsados.contains(&clave) {
            return;
        }

        for sub in &comp.subcomponentes {
            self.agregar_comp_arbol(sub, profundidad + 1, Some(idx_actual), agrupar_por_tipo, filas);
        }

        if agrupar_por_tipo {
            let mut por_tipo: BTreeMap<TipoSensor, Vec<&Sensor>> = BTreeMap::new();
            for s in &comp.sensores {
                por_tipo.entry(s.tipo).or_default().push(s);
            }
            for (tipo, sensores) in por_tipo {
                let clave_tipo = format!("tipo:{}:{:?}", comp.id, tipo);
                let idx_tipo = filas.len();
                filas.push(FilaArbol::GrupoTipo {
                    clave: clave_tipo.clone(),
                    tipo,
                    profundidad: profundidad + 1,
                    padre: Some(idx_actual),
                    cantidad: sensores.len(),
                });
                if !self.colapsados.contains(&clave_tipo) {
                    for s in sensores {
                        filas.push(FilaArbol::Sensor {
                            sensor: (*s).clone(),
                            profundidad: profundidad + 2,
                            padre: Some(idx_tipo),
                        });
                    }
                }
            }
        } else {
            for s in &comp.sensores {
                filas.push(FilaArbol::Sensor {
                    sensor: s.clone(),
                    profundidad: profundidad + 1,
                    padre: Some(idx_actual),
                });
            }
        }
    }

    fn construir_filas_comps(&self) -> Vec<FilaComp> {
        let mut filas = Vec::new();
        for comp in &self.instantanea.componentes {
            self.agregar_fila_comp(comp, 0, None, &mut filas);
        }
        filas
    }

    fn agregar_fila_comp(
        &self,
        comp: &Componente,
        profundidad: usize,
        padre: Option<usize>,
        filas: &mut Vec<FilaComp>,
    ) {
        let idx = filas.len();
        filas.push(FilaComp {
            id: comp.id.clone(),
            nombre: comp.nombre.clone(),
            profundidad,
            tiene_hijos: !comp.subcomponentes.is_empty(),
            padre,
            total_sensores: contar_sensores_comp(comp),
        });
        let clave = format!("comp:{}", comp.id);
        if !self.colapsados.contains(&clave) {
            for sub in &comp.subcomponentes {
                self.agregar_fila_comp(sub, profundidad + 1, Some(idx), filas);
            }
        }
    }

    fn buscar_comp_por_id<'a>(comps: &'a [Componente], id: &str) -> Option<&'a Componente> {
        for c in comps {
            if c.id == id {
                return Some(c);
            }
            if let Some(found) = Self::buscar_comp_por_id(&c.subcomponentes, id) {
                return Some(found);
            }
        }
        None
    }

    fn construir_filas_detalle(&self, comp_id: &str) -> Vec<FilaDetalle> {
        let mut filas = Vec::new();
        if let Some(comp) = Self::buscar_comp_por_id(&self.instantanea.componentes, comp_id) {
            agregar_detalle_comp(comp, false, &mut filas);
        }
        filas
    }

    fn ajustar_selecciones(&mut self) {
        let len_arbol = match self.variante {
            Variante::ArbolHWMonitor => self.construir_filas_arbol(true).len(),
            Variante::ArbolDirecto => self.construir_filas_arbol(false).len(),
            Variante::PanelDividido => 0,
        };
        clamp_table(&mut self.tabla_arbol, len_arbol);

        let comps = self.construir_filas_comps();
        clamp_table(&mut self.tabla_comps, comps.len());
        if let Some(idx) = self.tabla_comps.selected() {
            if let Some(c) = comps.get(idx) {
                let det = self.construir_filas_detalle(&c.id);
                clamp_table(&mut self.tabla_detalle, det.len());
            }
        }
    }

    fn colapsar_todo(&mut self) {
        fn rec(comp: &Componente, set: &mut HashSet<String>) {
            set.insert(format!("comp:{}", comp.id));
            for sub in &comp.subcomponentes {
                rec(sub, set);
            }
        }
        for c in &self.instantanea.componentes {
            rec(c, &mut self.colapsados);
        }
        self.ajustar_selecciones();
    }

    fn expandir_todo(&mut self) {
        self.colapsados.clear();
        self.ajustar_selecciones();
    }

    fn manejar_tecla(&mut self, code: KeyCode, modifiers: KeyModifiers) -> bool {
        if modifiers.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('c') {
            return true;
        }
        match code {
            KeyCode::Char('q') | KeyCode::Esc => return true,

            // Controles del prototipo
            KeyCode::Char('1') => {
                self.variante = Variante::ArbolHWMonitor;
                self.ajustar_selecciones();
            }
            KeyCode::Char('2') => {
                self.variante = Variante::ArbolDirecto;
                self.ajustar_selecciones();
            }
            KeyCode::Char('3') => {
                self.variante = Variante::PanelDividido;
                self.ajustar_selecciones();
            }
            KeyCode::Char('[') => {
                self.variante = self.variante.anterior();
                self.ajustar_selecciones();
            }
            KeyCode::Char(']') => {
                self.variante = self.variante.siguiente();
                self.ajustar_selecciones();
            }
            KeyCode::Char('r') => {
                self.cadencia_idx = (self.cadencia_idx + 1) % CADENCIAS_MS.len();
            }
            KeyCode::Char('f') => {
                self.feedback = self.feedback.siguiente();
            }
            KeyCode::Char('p') => {
                self.pausado = !self.pausado;
            }
            KeyCode::Char('0') => {
                self.acumulador.reiniciar();
                self.acumulador.actualizar(&self.instantanea);
            }
            KeyCode::Char('a') => {
                self.sin_admin = !self.sin_admin;
                self.limitacion_descartada = false;
                self.refrescar();
            }
            KeyCode::Char('w') => {
                if !self.sin_admin {
                    self.sin_admin = true;
                    self.limitacion_descartada = false;
                    self.refrescar();
                } else {
                    self.ubicacion_limitacion = self.ubicacion_limitacion.siguiente();
                    self.limitacion_descartada = false;
                }
            }
            KeyCode::Char('x') => {
                if self.sin_admin && self.ubicacion_limitacion == UbicacionLimitacion::Descartable {
                    self.limitacion_descartada = !self.limitacion_descartada;
                }
            }
            KeyCode::Char('e') => self.expandir_todo(),
            KeyCode::Char('c') => self.colapsar_todo(),

            // Navegación
            KeyCode::Down | KeyCode::Char('j') => self.mover_seleccion(1),
            KeyCode::Up | KeyCode::Char('k') => self.mover_seleccion(-1),
            KeyCode::PageDown => self.mover_seleccion(10),
            KeyCode::PageUp => self.mover_seleccion(-10),
            KeyCode::Home | KeyCode::Char('g') => self.ir_extremo(false),
            KeyCode::End | KeyCode::Char('G') => self.ir_extremo(true),

            KeyCode::Enter | KeyCode::Char(' ') => self.alternar_nodo_actual(),
            KeyCode::Left | KeyCode::Char('h') => self.accion_izquierda(),
            KeyCode::Right | KeyCode::Char('l') => self.accion_derecha(),
            KeyCode::Tab => {
                if self.variante == Variante::PanelDividido {
                    self.foco_dividido = match self.foco_dividido {
                        FocoDividido::Componentes => FocoDividido::Sensores,
                        FocoDividido::Sensores => FocoDividido::Componentes,
                    };
                }
            }
            _ => {}
        }
        false
    }

    fn mover_seleccion(&mut self, delta: isize) {
        match self.variante {
            Variante::ArbolHWMonitor | Variante::ArbolDirecto => {
                let len = self
                    .construir_filas_arbol(self.variante == Variante::ArbolHWMonitor)
                    .len();
                step_table(&mut self.tabla_arbol, len, delta);
            }
            Variante::PanelDividido => match self.foco_dividido {
                FocoDividido::Componentes => {
                    let comps = self.construir_filas_comps();
                    let antes = self.tabla_comps.selected();
                    step_table(&mut self.tabla_comps, comps.len(), delta);
                    if self.tabla_comps.selected() != antes {
                        self.tabla_detalle.select(Some(0));
                    }
                }
                FocoDividido::Sensores => {
                    let comps = self.construir_filas_comps();
                    if let Some(c) = self.tabla_comps.selected().and_then(|i| comps.get(i)) {
                        let len = self.construir_filas_detalle(&c.id).len();
                        step_table(&mut self.tabla_detalle, len, delta);
                    }
                }
            },
        }
    }

    fn ir_extremo(&mut self, al_final: bool) {
        match self.variante {
            Variante::ArbolHWMonitor | Variante::ArbolDirecto => {
                let len = self
                    .construir_filas_arbol(self.variante == Variante::ArbolHWMonitor)
                    .len();
                if len > 0 {
                    self.tabla_arbol.select(Some(if al_final { len - 1 } else { 0 }));
                }
            }
            Variante::PanelDividido => match self.foco_dividido {
                FocoDividido::Componentes => {
                    let len = self.construir_filas_comps().len();
                    if len > 0 {
                        self.tabla_comps.select(Some(if al_final { len - 1 } else { 0 }));
                        self.tabla_detalle.select(Some(0));
                    }
                }
                FocoDividido::Sensores => {
                    let comps = self.construir_filas_comps();
                    if let Some(c) = self.tabla_comps.selected().and_then(|i| comps.get(i)) {
                        let len = self.construir_filas_detalle(&c.id).len();
                        if len > 0 {
                            self.tabla_detalle
                                .select(Some(if al_final { len - 1 } else { 0 }));
                        }
                    }
                }
            },
        }
    }

    fn alternar_nodo_actual(&mut self) {
        match self.variante {
            Variante::ArbolHWMonitor | Variante::ArbolDirecto => {
                let filas = self.construir_filas_arbol(self.variante == Variante::ArbolHWMonitor);
                if let Some(idx) = self.tabla_arbol.selected() {
                    if let Some(clave) = filas.get(idx).and_then(FilaArbol::clave_colapsable) {
                        if !self.colapsados.remove(clave) {
                            self.colapsados.insert(clave.to_string());
                        }
                        self.ajustar_selecciones();
                    }
                }
            }
            Variante::PanelDividido => {
                if self.foco_dividido == FocoDividido::Componentes {
                    let comps = self.construir_filas_comps();
                    if let Some(idx) = self.tabla_comps.selected() {
                        if let Some(c) = comps.get(idx) {
                            if c.tiene_hijos {
                                let clave = format!("comp:{}", c.id);
                                if !self.colapsados.remove(&clave) {
                                    self.colapsados.insert(clave);
                                }
                                self.ajustar_selecciones();
                            }
                        }
                    }
                }
            }
        }
    }

    fn accion_izquierda(&mut self) {
        match self.variante {
            Variante::ArbolHWMonitor | Variante::ArbolDirecto => {
                let filas = self.construir_filas_arbol(self.variante == Variante::ArbolHWMonitor);
                let Some(idx) = self.tabla_arbol.selected() else {
                    return;
                };
                let Some(fila) = filas.get(idx) else {
                    return;
                };
                if let Some(clave) = fila.clave_colapsable() {
                    if !self.colapsados.contains(clave) {
                        self.colapsados.insert(clave.to_string());
                        self.ajustar_selecciones();
                        return;
                    }
                }
                if let Some(p) = fila.padre() {
                    self.tabla_arbol.select(Some(p));
                }
            }
            Variante::PanelDividido => match self.foco_dividido {
                FocoDividido::Sensores => self.foco_dividido = FocoDividido::Componentes,
                FocoDividido::Componentes => {
                    let comps = self.construir_filas_comps();
                    if let Some(idx) = self.tabla_comps.selected() {
                        if let Some(c) = comps.get(idx) {
                            let clave = format!("comp:{}", c.id);
                            if c.tiene_hijos && !self.colapsados.contains(&clave) {
                                self.colapsados.insert(clave);
                                self.ajustar_selecciones();
                            } else if let Some(p) = c.padre {
                                self.tabla_comps.select(Some(p));
                                self.tabla_detalle.select(Some(0));
                            }
                        }
                    }
                }
            },
        }
    }

    fn accion_derecha(&mut self) {
        match self.variante {
            Variante::ArbolHWMonitor | Variante::ArbolDirecto => {
                let filas = self.construir_filas_arbol(self.variante == Variante::ArbolHWMonitor);
                let Some(idx) = self.tabla_arbol.selected() else {
                    return;
                };
                if let Some(clave) = filas.get(idx).and_then(FilaArbol::clave_colapsable) {
                    if self.colapsados.remove(clave) {
                        self.ajustar_selecciones();
                    }
                }
            }
            Variante::PanelDividido => {
                if self.foco_dividido == FocoDividido::Componentes {
                    let comps = self.construir_filas_comps();
                    if let Some(idx) = self.tabla_comps.selected() {
                        if let Some(c) = comps.get(idx) {
                            let clave = format!("comp:{}", c.id);
                            if c.tiene_hijos && self.colapsados.remove(&clave) {
                                self.ajustar_selecciones();
                                return;
                            }
                        }
                    }
                    self.foco_dividido = FocoDividido::Sensores;
                }
            }
        }
    }
}

fn contar_sensores_comp(comp: &Componente) -> usize {
    comp.sensores.len()
        + comp
            .subcomponentes
            .iter()
            .map(contar_sensores_comp)
            .sum::<usize>()
}

fn agregar_detalle_comp(comp: &Componente, mostrar_titulo: bool, out: &mut Vec<FilaDetalle>) {
    if mostrar_titulo {
        out.push(FilaDetalle::EncabezadoComp(comp.nombre.clone()));
    }
    let mut por_tipo: BTreeMap<TipoSensor, Vec<&Sensor>> = BTreeMap::new();
    for s in &comp.sensores {
        por_tipo.entry(s.tipo).or_default().push(s);
    }
    for (tipo, sensores) in por_tipo {
        out.push(FilaDetalle::EncabezadoTipo(tipo));
        for s in sensores {
            out.push(FilaDetalle::Sensor((*s).clone()));
        }
    }
    for sub in &comp.subcomponentes {
        agregar_detalle_comp(sub, true, out);
    }
}

fn clamp_table(state: &mut TableState, len: usize) {
    if len == 0 {
        state.select(None);
    } else {
        let cur = state.selected().unwrap_or(0);
        state.select(Some(cur.min(len - 1)));
    }
}

fn step_table(state: &mut TableState, len: usize, delta: isize) {
    if len == 0 {
        state.select(None);
        return;
    }
    let cur = state.selected().unwrap_or(0) as isize;
    let next = (cur + delta).clamp(0, (len - 1) as isize) as usize;
    state.select(Some(next));
}

fn render(frame: &mut Frame, app: &mut App) {
    let hay_limitacion = !app.instantanea.limitaciones.is_empty();
    let mostrar_banner_arriba = hay_limitacion
        && matches!(
            app.ubicacion_limitacion,
            UbicacionLimitacion::BannerSuperior | UbicacionLimitacion::Descartable
        )
        && !(app.ubicacion_limitacion == UbicacionLimitacion::Descartable
            && app.limitacion_descartada);
    let mostrar_banner_abajo =
        hay_limitacion && app.ubicacion_limitacion == UbicacionLimitacion::BannerInferior;

    let mut constraints = vec![Constraint::Length(1)]; // Cabecera de la app
    if mostrar_banner_arriba {
        constraints.push(Constraint::Length(2));
    }
    constraints.push(Constraint::Min(8)); // Contenido principal
    if mostrar_banner_abajo {
        constraints.push(Constraint::Length(2));
    }
    constraints.push(Constraint::Length(1)); // Ayuda de navegación de la app
    constraints.push(Constraint::Length(3)); // Barra clara del PROTOTIPO

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(frame.area());

    let mut idx = 0;
    render_cabecera(frame, app, chunks[idx]);
    idx += 1;

    if mostrar_banner_arriba {
        render_banner_limitacion(frame, app, chunks[idx]);
        idx += 1;
    }

    let area_principal = chunks[idx];
    idx += 1;

    match app.variante {
        Variante::ArbolHWMonitor => render_arbol(frame, app, area_principal, true),
        Variante::ArbolDirecto => render_arbol(frame, app, area_principal, false),
        Variante::PanelDividido => render_dividido(frame, app, area_principal),
    }

    if mostrar_banner_abajo {
        render_banner_limitacion(frame, app, chunks[idx]);
        idx += 1;
    }

    render_pie_app(frame, app, chunks[idx]);
    idx += 1;

    render_barra_prototipo(frame, app, chunks[idx]);
}

fn render_cabecera(frame: &mut Frame, app: &App, area: Rect) {
    let estado = if app.pausado { "PAUSADO" } else { "EN VIVO" };
    let estado_color = if app.pausado { Color::Yellow } else { Color::Green };
    let sensores = app.contar_sensores_totales();

    let mut spans = vec![
        Span::styled(
            " PCMonitorCLI ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            format!("● {estado}"),
            Style::default().fg(estado_color).add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!(
            "  Refresco: {}  Tick: #{}  Sensores: {}",
            app.cadencia_texto(),
            app.ticks,
            sensores
        )),
    ];

    if !app.instantanea.limitaciones.is_empty()
        && app.ubicacion_limitacion == UbicacionLimitacion::Descartable
        && app.limitacion_descartada
    {
        spans.push(Span::raw("  "));
        spans.push(Span::styled(
            " [! sin_admin — abrí como admin | x mostrar] ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ));
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_banner_limitacion(frame: &mut Frame, app: &App, area: Rect) {
    let texto = app
        .instantanea
        .limitaciones
        .iter()
        .map(|l| {
            let sufijo = if app.ubicacion_limitacion == UbicacionLimitacion::Descartable {
                "  [x ocultar]"
            } else {
                ""
            };
            format!("⚠ [{}] {}{}", l.codigo, l.mensaje, sufijo)
        })
        .collect::<Vec<_>>()
        .join(" | ");

    let banner = Paragraph::new(texto)
        .style(
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
        .wrap(ratatui::widgets::Wrap { trim: true });

    frame.render_widget(banner, area);
}

fn render_arbol(frame: &mut Frame, app: &mut App, area: Rect, agrupar_por_tipo: bool) {
    let filas = app.construir_filas_arbol(agrupar_por_tipo);
    let recien_tick = app.ultimo_tick.elapsed() < Duration::from_millis(320);

    let rows: Vec<Row> = filas
        .iter()
        .map(|fila| match fila {
            FilaArbol::Componente {
                clave,
                nombre,
                profundidad,
                total_sensores,
                ..
            } => {
                let icono = if app.colapsados.contains(clave) {
                    "▶"
                } else {
                    "▼"
                };
                let indent = "  ".repeat(*profundidad);
                let label = format!("{indent}{icono} {nombre} ({total_sensores})");
                let estilo = Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD);
                if agrupar_por_tipo {
                    Row::new(vec![Cell::from(label), Cell::from(""), Cell::from(""), Cell::from("")])
                        .style(estilo)
                } else {
                    Row::new(vec![
                        Cell::from(label),
                        Cell::from(""),
                        Cell::from(""),
                        Cell::from(""),
                        Cell::from(""),
                    ])
                    .style(estilo)
                }
            }
            FilaArbol::GrupoTipo {
                clave,
                tipo,
                profundidad,
                cantidad,
                ..
            } => {
                let icono = if app.colapsados.contains(clave) {
                    "▶"
                } else {
                    "▼"
                };
                let indent = "  ".repeat(*profundidad);
                let label = format!("{indent}{icono} {} ({cantidad})", tipo.nombre());
                Row::new(vec![
                    Cell::from(label),
                    Cell::from(""),
                    Cell::from(""),
                    Cell::from(""),
                ])
                .style(Style::default().fg(Color::Gray).add_modifier(Modifier::BOLD))
            }
            FilaArbol::Sensor {
                sensor,
                profundidad,
                ..
            } => {
                let indent = "  ".repeat(*profundidad);
                let label = format!("{indent}{}", sensor.nombre);
                let estado = app.acumulador.por_id.get(&sensor.id).copied();
                let (c_val, c_min, c_max) =
                    celdas_lectura(sensor, estado, app.feedback, recien_tick);

                if agrupar_por_tipo {
                    Row::new(vec![Cell::from(label), c_val, c_min, c_max])
                } else {
                    Row::new(vec![
                        Cell::from(label),
                        Cell::from(sensor.tipo.nombre_corto())
                            .style(Style::default().fg(Color::DarkGray)),
                        c_val,
                        c_min,
                        c_max,
                    ])
                }
            }
        })
        .collect();

    let titulo = if agrupar_por_tipo {
        " Sensores — Variante 1: Componente → Tipo de sensor → Sensor "
    } else {
        " Sensores — Variante 2: Componente → Sensor (columna Tipo) "
    };

    let (header, widths): (Row, Vec<Constraint>) = if agrupar_por_tipo {
        (
            Row::new(vec![
                Cell::from("Sensor"),
                Cell::from(Line::from("Valor").alignment(Alignment::Right)),
                Cell::from(Line::from("Mín").alignment(Alignment::Right)),
                Cell::from(Line::from("Máx").alignment(Alignment::Right)),
            ])
            .style(Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED)),
            vec![
                Constraint::Min(34),
                Constraint::Length(14),
                Constraint::Length(13),
                Constraint::Length(13),
            ],
        )
    } else {
        (
            Row::new(vec![
                Cell::from("Sensor"),
                Cell::from("Tipo"),
                Cell::from(Line::from("Valor").alignment(Alignment::Right)),
                Cell::from(Line::from("Mín").alignment(Alignment::Right)),
                Cell::from(Line::from("Máx").alignment(Alignment::Right)),
            ])
            .style(Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED)),
            vec![
                Constraint::Min(28),
                Constraint::Length(9),
                Constraint::Length(14),
                Constraint::Length(13),
                Constraint::Length(13),
            ],
        )
    };

    let tabla = Table::new(rows, widths)
        .header(header)
        .block(Block::default().borders(Borders::ALL).title(titulo))
        .row_highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▸ ");

    frame.render_stateful_widget(tabla, area, &mut app.tabla_arbol);
}

fn render_dividido(frame: &mut Frame, app: &mut App, area: Rect) {
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(34), Constraint::Percentage(66)])
        .split(area);

    let comps = app.construir_filas_comps();
    let seleccionado_id = app
        .tabla_comps
        .selected()
        .and_then(|i| comps.get(i))
        .map(|c| c.id.clone());

    let comp_rows: Vec<Row> = comps
        .iter()
        .map(|c| {
            let indent = "  ".repeat(c.profundidad);
            let clave = format!("comp:{}", c.id);
            let icono = if !c.tiene_hijos {
                "•"
            } else if app.colapsados.contains(&clave) {
                "▶"
            } else {
                "▼"
            };
            Row::new(vec![
                Cell::from(format!("{indent}{icono} {}", c.nombre)),
                Cell::from(Line::from(format!("{}", c.total_sensores)).alignment(Alignment::Right))
                    .style(Style::default().fg(Color::DarkGray)),
            ])
        })
        .collect();

    let borde_izq = if app.foco_dividido == FocoDividido::Componentes {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let tabla_izq = Table::new(comp_rows, [Constraint::Min(20), Constraint::Length(4)])
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(borde_izq)
                .title(" Componentes [Tab/→] "),
        )
        .row_highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▸ ");

    frame.render_stateful_widget(tabla_izq, panes[0], &mut app.tabla_comps);

    let detalle = seleccionado_id
        .as_deref()
        .map(|id| app.construir_filas_detalle(id))
        .unwrap_or_default();
    let recien_tick = app.ultimo_tick.elapsed() < Duration::from_millis(320);

    let det_rows: Vec<Row> = detalle
        .iter()
        .map(|f| match f {
            FilaDetalle::EncabezadoComp(nombre) => Row::new(vec![
                Cell::from(format!("▸ {nombre}")),
                Cell::from(""),
                Cell::from(""),
                Cell::from(""),
            ])
            .style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            FilaDetalle::EncabezadoTipo(tipo) => Row::new(vec![
                Cell::from(format!("  {}", tipo.nombre())),
                Cell::from(""),
                Cell::from(""),
                Cell::from(""),
            ])
            .style(Style::default().fg(Color::Gray).add_modifier(Modifier::BOLD)),
            FilaDetalle::Sensor(sensor) => {
                let estado = app.acumulador.por_id.get(&sensor.id).copied();
                let (c_val, c_min, c_max) =
                    celdas_lectura(sensor, estado, app.feedback, recien_tick);
                Row::new(vec![Cell::from(format!("    {}", sensor.nombre)), c_val, c_min, c_max])
            }
        })
        .collect();

    let borde_der = if app.foco_dividido == FocoDividido::Sensores {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let titulo_der = seleccionado_id
        .as_deref()
        .and_then(|id| App::buscar_comp_por_id(&app.instantanea.componentes, id))
        .map(|c| format!(" Sensores: {} [←/Tab] ", c.nombre))
        .unwrap_or_else(|| " Sensores ".to_string());

    let header_der = Row::new(vec![
        Cell::from("Sensor"),
        Cell::from(Line::from("Valor").alignment(Alignment::Right)),
        Cell::from(Line::from("Mín").alignment(Alignment::Right)),
        Cell::from(Line::from("Máx").alignment(Alignment::Right)),
    ])
    .style(Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED));

    let tabla_der = Table::new(
        det_rows,
        [
            Constraint::Min(24),
            Constraint::Length(14),
            Constraint::Length(13),
            Constraint::Length(13),
        ],
    )
    .header(header_der)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(borde_der)
            .title(titulo_der),
    )
    .row_highlight_style(
        Style::default()
            .bg(Color::DarkGray)
            .add_modifier(Modifier::BOLD),
    )
    .highlight_symbol("▸ ");

    frame.render_stateful_widget(tabla_der, panes[1], &mut app.tabla_detalle);
}

fn celdas_lectura(
    sensor: &Sensor,
    estado: Option<EstadoSensor>,
    feedback: FeedbackCambio,
    recien_tick: bool,
) -> (Cell<'static>, Cell<'static>, Cell<'static>) {
    let val_str = sensor.tipo.formatear(sensor.lectura);
    let min_str = sensor
        .tipo
        .formatear(estado.and_then(|e| e.min));
    let max_str = sensor
        .tipo
        .formatear(estado.and_then(|e| e.max));

    let mut val_style = if sensor.lectura.is_none() {
        Style::default().fg(Color::DarkGray)
    } else {
        Style::default()
    };
    let mut min_style = Style::default().fg(Color::Gray);
    let mut max_style = Style::default().fg(Color::Gray);

    let val_final = match (feedback, estado) {
        (FeedbackCambio::Flecha, Some(e)) => {
            let flecha = match e.direccion {
                DireccionCambio::Subio => " ↑",
                DireccionCambio::Bajo => " ↓",
                DireccionCambio::Igual => "  ",
            };
            format!("{val_str}{flecha}")
        }
        (FeedbackCambio::Destello, Some(e)) if recien_tick => {
            if e.cambio_valor {
                val_style = Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD);
            }
            if e.nuevo_min {
                min_style = Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD);
            }
            if e.nuevo_max {
                max_style = Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD);
            }
            val_str
        }
        _ => val_str,
    };

    (
        Cell::from(Line::from(val_final).alignment(Alignment::Right)).style(val_style),
        Cell::from(Line::from(min_str).alignment(Alignment::Right)).style(min_style),
        Cell::from(Line::from(max_str).alignment(Alignment::Right)).style(max_style),
    )
}

fn render_pie_app(frame: &mut Frame, app: &App, area: Rect) {
    let extra = if app.variante == Variante::PanelDividido {
        " | Tab/←/→ cambiar panel"
    } else {
        " | Enter/Espacio/←/→ colapsar"
    };
    let texto = format!(
        " ↑/↓ j/k mover | PgUp/PgDn | Home/End{extra} | e expandir / c colapsar todo | 0 reiniciar Mín/Máx | q salir"
    );
    frame.render_widget(
        Paragraph::new(texto).style(Style::default().fg(Color::Gray)),
        area,
    );
}

fn render_barra_prototipo(frame: &mut Frame, app: &App, area: Rect) {
    let admin_lbl = if app.sin_admin {
        "SIN ADMIN (Limitación activa)"
    } else {
        "Con admin (completo)"
    };
    let linea1 = format!(
        "Variante [1/2/3 o [/]]: {}   |   [r] Cadencia: {}   |   [f] Cambio: {}   |   [p] {}",
        app.variante.etiqueta(),
        app.cadencia_texto(),
        app.feedback.etiqueta(),
        if app.pausado { "Reanudar" } else { "Pausar" },
    );
    let linea2 = format!(
        "[a] Permisos: {admin_lbl}   |   [w] Ubicación Limitación: {}",
        app.ubicacion_limitacion.etiqueta(),
    );

    let p = Paragraph::new(vec![Line::from(linea1), Line::from(linea2)])
        .block(
            Block::default()
                .borders(Borders::TOP)
                .title(" [PROTOTIPO DESCARTABLE — Controles de evaluación #8] ")
                .style(Style::default().fg(Color::Magenta)),
        )
        .style(Style::default().fg(Color::White));

    frame.render_widget(p, area);
}

fn main() -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = ejecutar_loop(&mut terminal);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    res
}

fn ejecutar_loop(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> io::Result<()> {
    let mut app = App::nueva();

    loop {
        terminal.draw(|f| render(f, &mut app))?;

        let timeout = Duration::from_millis(50);
        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press && app.manejar_tecla(key.code, key.modifiers) {
                    break;
                }
            }
        }

        if !app.pausado && app.ultimo_tick.elapsed() >= app.cadencia() {
            app.refrescar();
        }
    }

    Ok(())
}
