//! Dónde se dibuja cada panel en una ventana. El Acomodo es lo que eligió el usuario; esto sale
//! de él y del tamaño, y se calcula de nuevo en cada dibujo.

use std::ops::Range;

use ratatui::layout::Rect;

use crate::acomodo::{ANCHOS, Acomodo, COLUMNAS, Lugar};
use crate::marco::ANCHO_DE_UN_PANEL;

/// Los renglones que siempre tiene un panel: ninguna clase pasa de cinco datos principales.
const DATOS: u16 = 5;
/// Lo que necesita una fila sin fijados. Comparte un borde con la de al lado.
const ALTO_DE_FILA: u16 = DATOS + 1;
/// Lo que suma la cifra más chica a un panel angosto que no la lleva como texto.
const ALTO_DE_LA_CIFRA: u16 = 3;
/// Con esto un panel solo muestra la cifra mediana, la regla y todos sus datos.
const ALTO_COMODO: u16 = 13;
/// Desde este ancho, la cifra y las filas de un panel entran una al lado de la otra.
pub const ANCHO_APAISADO: u16 = 70;

/// Las menos que ocupa un panel en ese ancho para que se distinga. Si al lado no entra otro,
/// toda la fila.
pub fn columnas_minimas(ancho: u16) -> u16 {
    let util = ancho.saturating_sub(1);
    let entra = |columnas: &u16| {
        let al_lado_entra_otro = columnas * 2 <= COLUMNAS;
        al_lado_entra_otro && columnas * util / COLUMNAS + 1 >= ANCHO_DE_UN_PANEL
    };
    ANCHOS.into_iter().find(entra).unwrap_or(COLUMNAS)
}

/// `a / b` al entero más cercano.
pub fn redondear(a: u16, b: u16) -> u16 {
    (a + b / 2) / b
}

pub struct Plano {
    /// El primero que se ve: los anteriores quedan arriba.
    pub desde: usize,
    /// El rectángulo de cada uno de los que se ven. Los vecinos comparten el borde.
    pub lugares: Vec<Rect>,
    /// Cuántos quedan abajo.
    pub abajo: usize,
    /// El hueco más grande que queda.
    pub libre: Option<Rect>,
}

impl Plano {
    /// Las filas que entran enteras, con la del panel elegido entre ellas. Con `con_cifra`,
    /// una fila entra solo si sus paneles muestran la cifra dibujada; si no, puede ir como texto.
    pub fn new(acomodo: &Acomodo, zona: Rect, con_cifra: bool) -> Self {
        let reparto = acomodo.lugares(columnas_minimas(zona.width));
        let columna = |n: u16| zona.x + redondear(n * (zona.width - 1), COLUMNAS);
        let ancho = |lugar: &Lugar| columna(lugar.hasta) - columna(lugar.desde) + 1;

        // Lo que necesita cada fila para no cortar ningún panel, sin el borde de abajo.
        let cantidad = reparto
            .last()
            .map_or(0, |lugar| usize::from(lugar.fila) + 1);
        let mut altos = vec![ALTO_DE_FILA; cantidad];
        for (panel, lugar) in acomodo.paneles().iter().zip(&reparto) {
            let mut necesita = ALTO_DE_FILA + acomodo.fijados_en(panel.tarjeta).count() as u16;
            if con_cifra && ancho(lugar) < ANCHO_APAISADO {
                necesita += ALTO_DE_LA_CIFRA;
            }
            let alto = &mut altos[usize::from(lugar.fila)];
            *alto = (*alto).max(necesita);
        }

        let alto = zona.height - 1;
        let elegida = reparto.get(acomodo.foco()).map_or(0, |lugar| lugar.fila);
        let filas = tanda(&altos, elegida.into(), alto);
        let bordes = bordes(&altos, filas.clone(), alto);
        let fila = |f: usize| zona.y + bordes[f - filas.start];
        let tramo = |f: usize, desde: u16, hasta: u16| {
            let (x, y) = (columna(desde), fila(f));
            Rect::new(x, y, columna(hasta) - x + 1, fila(f + 1) - y + 1)
        };

        let a_la_vista = |lugar: &&Lugar| filas.contains(&lugar.fila.into());
        let desde = reparto
            .iter()
            .take_while(|lugar| !a_la_vista(lugar))
            .count();
        let lugares = reparto.iter().filter(a_la_vista);
        let lugares: Vec<_> = lugares
            .map(|lugar| tramo(lugar.fila.into(), lugar.desde, lugar.hasta))
            .collect();

        let mut huecos = vec![Rect {
            y: fila(filas.end),
            height: zona.bottom() - fila(filas.end),
            ..zona
        }];
        for f in filas.clone() {
            let de_la_fila = reparto.iter().filter(|lugar| usize::from(lugar.fila) == f);
            let ocupadas = de_la_fila.map(|lugar| lugar.hasta).max().unwrap_or(0);
            if ocupadas < COLUMNAS {
                huecos.push(tramo(f, ocupadas, COLUMNAS));
            }
        }
        Self {
            abajo: reparto.len() - desde - lugares.len(),
            desde,
            lugares,
            libre: huecos.into_iter().max_by_key(|hueco| hueco.area()),
        }
    }
}

/// Las filas que se ven. Van por tandas, así los paneles no se corren con cada cambio de foco.
/// La última tanda se completa hacia arriba.
fn tanda(altos: &[u16], elegida: usize, alto: u16) -> Range<usize> {
    let entran = |filas: Range<usize>| altos[filas].iter().sum::<u16>() <= alto;
    let mut desde = 0;
    let mut hasta = 0;
    while hasta < altos.len() && (hasta <= elegida || entran(desde..hasta + 1)) {
        if hasta > desde && !entran(desde..hasta + 1) {
            desde = hasta;
        }
        hasta += 1;
    }
    while hasta == altos.len() && desde > 0 && entran(desde - 1..hasta) {
        desde -= 1;
    }
    desde..hasta
}

/// Dónde empieza cada fila que se ve y dónde termina la última. Lo que sobra se reparte.
fn bordes(altos: &[u16], filas: Range<usize>, alto: u16) -> Vec<u16> {
    let visibles = &altos[filas];
    let cantidad = visibles.len() as u16;
    if let ([unica], 1) = (visibles, altos.len()) {
        // Una sola no estira sus paneles hasta abajo si no hace falta.
        let comoda = redondear(alto * 3, 5).max(*unica).max(ALTO_COMODO);
        return vec![0, comoda.min(alto)];
    }
    let sobra = alto.saturating_sub(visibles.iter().sum());
    let borde = |n: u16| {
        let hasta: u16 = visibles[..n.into()].iter().sum();
        (hasta + redondear(n * sobra, cantidad.max(1))).min(alto)
    };
    (0..=cantidad).map(borde).collect()
}
