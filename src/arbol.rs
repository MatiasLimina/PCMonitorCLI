//! Vista Árbol: `Componente → Tipo de sensor → Sensor`.

use std::collections::HashMap;

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Rect};
use ratatui::style::Style;
use ratatui::widgets::{Row, Table};

use crate::acumulado::Acumulado;
use crate::filas::{Celdas, Contenido, Fila, Nodo, agregar_componente, nodos};
use crate::fuente::{Componente, TipoDeSensor};
use crate::lista::Lista;

/// Qué ramas están abiertas y dónde está parado el usuario.
#[derive(Default)]
pub struct Arbol {
    /// Si cada rama vista hasta ahora está expandida. Las que desaparecen quedan,
    /// para volver como estaban.
    ramas: HashMap<Nodo, bool>,
    lista: Lista<Nodo>,
}

impl Arbol {
    /// Incorpora los Componentes de una Instantánea nueva.
    pub fn actualizar(&mut self, anteriores: &[Componente], nuevos: &[Componente]) {
        let filas_anteriores = nodos(&self.filas(anteriores));
        for componente in nuevos {
            self.registrar(componente);
        }
        let filas = nodos(&self.filas(nuevos));
        self.lista.actualizar(&filas_anteriores, &filas);
    }

    pub fn tecla(&mut self, tecla: KeyCode, componentes: &[Componente]) {
        match tecla {
            KeyCode::Char('e') => self.ramas.values_mut().for_each(|r| *r = true),
            KeyCode::Char('c') => {
                // Lo único que queda a la vista son las raíces.
                while self.subir_al_padre(componentes) {}
                self.ramas.values_mut().for_each(|r| *r = false);
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                if let Some(expandida) = self.rama_seleccionada() {
                    *expandida = !*expandida;
                }
            }
            KeyCode::Right => {
                if let Some(expandida) = self.rama_seleccionada() {
                    *expandida = true;
                }
            }
            KeyCode::Left => match self.rama_seleccionada() {
                Some(expandida @ true) => *expandida = false,
                _ => {
                    self.subir_al_padre(componentes);
                }
            },
            otra => {
                let filas = nodos(&self.filas(componentes));
                self.lista.tecla(otra, &filas);
            }
        }
    }

    pub fn dibujar(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        componentes: &[Componente],
        acumulado: &Acumulado,
    ) {
        let filas = self.filas(componentes);
        let anchos = [
            Constraint::Fill(1),
            Constraint::Length(12),
            // La flecha.
            Constraint::Length(1),
            Constraint::Length(12),
            Constraint::Length(12),
        ];
        let dibujadas = filas.iter().map(|fila| self.dibujar_fila(fila, acumulado));
        let tabla = Table::new(dibujadas, anchos)
            .header(Celdas::encabezado().into())
            .row_highlight_style(Style::new().reversed())
            .highlight_symbol("> ");
        self.lista.dibujar(frame, area, &nodos(&filas), tabla);
    }

    /// `None` si la selección es un Sensor o no hay.
    fn rama_seleccionada(&mut self) -> Option<&mut bool> {
        self.ramas.get_mut(self.lista.seleccion()?)
    }

    /// Devuelve si había un padre.
    fn subir_al_padre(&mut self, componentes: &[Componente]) -> bool {
        let filas = self.filas(componentes);
        let padre = self.lista.posicion(&nodos(&filas)).and_then(|actual| {
            // Las filas van en profundidad: el padre es la anterior menos anidada.
            let nivel = filas[actual].nivel;
            filas[..actual].iter().rfind(|fila| fila.nivel < nivel)
        });
        match padre.map(|fila| fila.nodo.clone()) {
            Some(nodo) => {
                self.lista.seleccionar(nodo);
                true
            }
            None => false,
        }
    }

    /// Una rama nueva se abre solo si lleva hasta una Temperatura. Devuelve si
    /// el Componente la tiene, propia o en un subcomponente.
    fn registrar(&mut self, componente: &Componente) -> bool {
        let mut con_temperatura = false;
        for sensor in &componente.sensores {
            let es_temperatura = sensor.tipo == TipoDeSensor::Temperatura;
            con_temperatura |= es_temperatura;
            self.ramas
                .entry(Nodo::Tipo(componente.id.clone(), sensor.tipo))
                .or_insert(es_temperatura);
        }
        for subcomponente in &componente.subcomponentes {
            con_temperatura |= self.registrar(subcomponente);
        }
        self.ramas
            .entry(Nodo::Componente(componente.id.clone()))
            .or_insert(con_temperatura);
        con_temperatura
    }

    fn expandida(&self, nodo: &Nodo) -> bool {
        self.ramas.get(nodo).copied().unwrap_or(false)
    }

    /// Las filas a la vista, de arriba abajo: las de una rama colapsada no están.
    fn filas<'a>(&self, componentes: &'a [Componente]) -> Vec<Fila<'a>> {
        let mut filas = Vec::new();
        for componente in componentes {
            agregar_componente(&mut filas, componente, 0, &|nodo| self.expandida(nodo));
        }
        filas
    }

    fn dibujar_fila(&self, fila: &Fila, acumulado: &Acumulado) -> Row<'static> {
        let sangria = "  ".repeat(fila.nivel);
        let celdas = match fila.contenido {
            Contenido::Rama(nombre) => {
                let marca = if self.expandida(&fila.nodo) {
                    "▼"
                } else {
                    "►"
                };
                Celdas::solo_nombre(format!("{sangria}{marca} {nombre}"))
            }
            Contenido::Sensor(sensor) => {
                // Dos espacios en el lugar de la marca de las ramas.
                let nombre = format!("{sangria}  {}", sensor.nombre);
                Celdas::de_sensor(nombre, sensor, acumulado)
            }
        };
        celdas.into()
    }
}
