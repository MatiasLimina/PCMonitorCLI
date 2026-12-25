#![cfg(debug_assertions)]

use std::collections::HashSet;

use pcmonitor::fuente::{Componente, FuenteDeSensores, Id, Sensor};
use pcmonitor::fuente_falsa::{Escenario, FuenteFalsa};

/// Los Componentes de varios pedidos seguidos a una Fuente recién creada.
fn pedidos(cantidad: usize) -> Vec<Vec<Componente>> {
    let mut fuente = FuenteFalsa::new(Escenario::Normal);
    (0..cantidad)
        .map(|_| fuente.instantanea().unwrap().componentes)
        .collect()
}

fn ids(componentes: &[Componente]) -> Vec<&Id> {
    componentes
        .iter()
        .flat_map(|c| {
            let propios = std::iter::once(&c.id).chain(c.sensores.iter().map(|s| &s.id));
            propios.chain(ids(&c.subcomponentes))
        })
        .collect()
}

fn sensores(componentes: &[Componente]) -> Vec<&Sensor> {
    componentes
        .iter()
        .flat_map(|c| c.sensores.iter().chain(sensores(&c.subcomponentes)))
        .collect()
}

fn lecturas(componentes: &[Componente]) -> Vec<Option<f64>> {
    sensores(componentes).iter().map(|s| s.lectura).collect()
}

#[test]
fn los_valores_varian_en_cada_pedido_siempre_con_la_misma_secuencia() {
    let secuencia: Vec<_> = pedidos(50).iter().map(|c| lecturas(c)).collect();
    let repetida: Vec<_> = pedidos(50).iter().map(|c| lecturas(c)).collect();

    assert_eq!(secuencia, repetida);
    for par in secuencia.windows(2) {
        assert_ne!(par[0], par[1]);
    }
}

#[test]
fn normal_incluye_sensores_sin_lectura_y_estaticos() {
    let pedidos = pedidos(50);
    let por_sensor = |i: usize| pedidos.iter().map(move |c| lecturas(c)[i]);
    let cantidad = lecturas(&pedidos[0]).len();

    let sin_lectura = (0..cantidad).any(|i| por_sensor(i).all(|l| l.is_none()));
    let estatico = (0..cantidad).any(|i| {
        let primera = lecturas(&pedidos[0])[i];
        primera.is_some() && por_sensor(i).all(|l| l == primera)
    });

    assert!(sin_lectura, "falta un Sensor sin Lectura");
    assert!(estatico, "falta un Sensor estático");
}

#[test]
fn los_ids_son_unicos_y_estables() {
    let pedidos = pedidos(2);
    let primero = ids(&pedidos[0]);

    assert!(!primero.is_empty());
    assert_eq!(primero.iter().collect::<HashSet<_>>().len(), primero.len());
    assert_eq!(primero, ids(&pedidos[1]));
}
