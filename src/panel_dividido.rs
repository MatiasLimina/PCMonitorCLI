//! Vista Panel dividido: los Componentes a la izquierda y los Sensores del
//! elegido a la derecha.

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::widgets::{Block, Borders, HighlightSpacing, Row, Table};

use crate::acumulado::Acumulado;
use crate::filas::{Celdas, Contenido, Fila, Nodo, agregar_contenido, nodos};
use crate::fuente::{Componente, Id};
use crate::lista::Lista;

/// Las columnas de valores se ajustan a lo que muestran, para dejarle lugar al
/// nombre. Con este mínimo no se mueven cuando a una Lectura le cambian los dígitos.
const ANCHO_MINIMO_DE_VALOR: usize = 8;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Panel {
    #[default]
    Componentes,
    Sensores,
}

#[derive(Default)]
pub struct PanelDividido {
    activo: Panel,
    componentes: Lista<Id>,
    sensores: Lista<Nodo>,
}

impl PanelDividido {
    /// Incorpora los Componentes de una Instantánea nueva.
    pub fn actualizar(&mut self, anteriores: &[Componente], nuevos: &[Componente]) {
        let filas_anteriores = nodos(&self.filas(anteriores));
        self.con_componentes(nuevos, |lista| {
            lista.actualizar(&ids(anteriores), &ids(nuevos));
        });
        let filas = nodos(&self.filas(nuevos));
        self.sensores.actualizar(&filas_anteriores, &filas);
    }

    pub fn tecla(&mut self, tecla: KeyCode, componentes: &[Componente]) {
        match (tecla, self.activo) {
            (KeyCode::Left, _) | (KeyCode::Tab, Panel::Sensores) => {
                self.activo = Panel::Componentes;
            }
            (KeyCode::Right, _) | (KeyCode::Tab, Panel::Componentes) => {
                self.activo = Panel::Sensores;
            }
            (_, Panel::Componentes) => self.con_componentes(componentes, |lista| {
                lista.tecla(tecla, &ids(componentes));
            }),
            (_, Panel::Sensores) => {
                let filas = nodos(&self.filas(componentes));
                self.sensores.tecla(tecla, &filas);
            }
        }
    }

    /// Hace un cambio en la lista de Componentes. Si con eso se elige otro, sus
    /// Sensores se ven desde arriba.
    fn con_componentes(&mut self, componentes: &[Componente], cambio: impl Fn(&mut Lista<Id>)) {
        let antes = self.componentes.seleccion().cloned();
        cambio(&mut self.componentes);
        if self.componentes.seleccion() != antes.as_ref() {
            self.sensores = Lista::default();
            let filas = nodos(&self.filas(componentes));
            self.sensores.actualizar(&[], &filas);
        }
    }

    pub fn dibujar(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        componentes: &[Componente],
        acumulado: &Acumulado,
    ) {
        let [izquierda, derecha] =
            Layout::horizontal([Constraint::Percentage(34), Constraint::Fill(1)]).areas(area);

        let nombres = aplanar(componentes)
            .into_iter()
            .map(|(nivel, c)| Row::new([format!("{}{}", "  ".repeat(nivel), c.nombre)]));
        let tabla = Table::new(nombres, [Constraint::Fill(1)]);
        let tabla = self.resaltar(Panel::Componentes, Row::new(["Componentes"]), tabla);
        self.componentes
            .dibujar(frame, izquierda, &ids(componentes), tabla);

        let filas = self.filas(componentes);
        let celdas: Vec<_> = filas.iter().map(|f| celdas(f, acumulado)).collect();
        let ancho = ancho_de_valor(&celdas);
        let anchos = [
            Constraint::Fill(1),
            Constraint::Length(ancho),
            // La flecha.
            Constraint::Length(1),
            Constraint::Length(ancho),
            Constraint::Length(ancho),
        ];
        let tabla = Table::new(celdas, anchos).block(Block::new().borders(Borders::LEFT));
        let tabla = self.resaltar(Panel::Sensores, Celdas::encabezado().into(), tabla);
        self.sensores.dibujar(frame, derecha, &nodos(&filas), tabla);
    }

    /// El panel activo es el único con el encabezado subrayado, la marca `>` y la
    /// selección invertida. En el otro, la selección queda señalada sin llamar la
    /// atención.
    fn resaltar<'a>(&self, panel: Panel, encabezado: Row<'a>, tabla: Table<'a>) -> Table<'a> {
        // Sin filas, el encabezado queda en el mismo lugar.
        let tabla = tabla.highlight_spacing(HighlightSpacing::Always);
        if self.activo == panel {
            tabla
                .header(encabezado.bold().underlined())
                .highlight_symbol("> ")
                .row_highlight_style(Style::new().reversed())
        } else {
            tabla
                .header(encabezado)
                .highlight_symbol("· ")
                .row_highlight_style(Style::new().bold())
        }
    }

    /// Los Sensores del Componente elegido y de sus subcomponentes, todos a la vista.
    fn filas<'a>(&self, componentes: &'a [Componente]) -> Vec<Fila<'a>> {
        let mut filas = Vec::new();
        if let Some(elegido) = self.componentes.posicion(&ids(componentes)) {
            let (_, componente) = aplanar(componentes)[elegido];
            agregar_contenido(&mut filas, componente, 0, &|_| true);
        }
        filas
    }
}

/// Cada Componente seguido de sus subcomponentes, con su nivel.
fn aplanar(componentes: &[Componente]) -> Vec<(usize, &Componente)> {
    fn agregar<'a>(
        filas: &mut Vec<(usize, &'a Componente)>,
        nivel: usize,
        componentes: &'a [Componente],
    ) {
        for componente in componentes {
            filas.push((nivel, componente));
            agregar(filas, nivel + 1, &componente.subcomponentes);
        }
    }
    let mut filas = Vec::new();
    agregar(&mut filas, 0, componentes);
    filas
}

fn ids(componentes: &[Componente]) -> Vec<Id> {
    let filas = aplanar(componentes).into_iter();
    filas.map(|(_, componente)| componente.id.clone()).collect()
}

fn celdas(fila: &Fila, acumulado: &Acumulado) -> Celdas {
    let sangria = "  ".repeat(fila.nivel);
    match fila.contenido {
        Contenido::Rama(nombre) => Celdas::Rama(format!("{sangria}{nombre}")),
        Contenido::Sensor(sensor) => {
            Celdas::de_sensor(format!("{sangria}{}", sensor.nombre), sensor, acumulado)
        }
    }
}

fn ancho_de_valor(filas: &[Celdas]) -> u16 {
    let anchos = filas.iter().map(|celdas| match celdas {
        Celdas::Rama(_) => 0,
        Celdas::Columnas([_, valor, _, min, max]) => {
            let ancho = |texto: &String| texto.chars().count();
            ancho(valor).max(ancho(min)).max(ancho(max))
        }
    });
    anchos.max().unwrap_or(0).max(ANCHO_MINIMO_DE_VALOR) as u16
}
