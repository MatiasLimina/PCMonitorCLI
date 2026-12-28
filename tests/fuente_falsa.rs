#![cfg(debug_assertions)]

use std::collections::HashSet;

use pcmonitor::fuente::{
    ClaseDeComponente, Componente, FuenteDeSensores, Id, Papel, Sensor, TipoDeSensor,
};
use pcmonitor::fuente_falsa::{Escenario, FuenteFalsa};

/// Los Componentes de varios pedidos seguidos a una Fuente recién creada.
fn pedidos(escenario: Escenario, cantidad: usize) -> Vec<Vec<Componente>> {
    let mut fuente = FuenteFalsa::new(escenario);
    (0..cantidad)
        .map(|_| fuente.instantanea().unwrap().unwrap().componentes)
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
    for escenario in Escenario::TODOS {
        let secuencia = || -> Vec<_> {
            let pedidos = pedidos(escenario, 50);
            pedidos.iter().map(|c| lecturas(c)).collect()
        };

        assert_eq!(secuencia(), secuencia(), "{escenario:?}");
        for par in secuencia().windows(2) {
            assert_ne!(par[0], par[1], "{escenario:?}");
        }
    }
}

#[test]
fn normal_incluye_sensores_sin_lectura_y_estaticos() {
    let pedidos = pedidos(Escenario::Normal, 50);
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

fn ids_de_sensores(componentes: &[Componente]) -> Vec<&Id> {
    sensores(componentes).iter().map(|s| &s.id).collect()
}

/// El Sensor en cada pedido: `None` si no está.
fn seguir<'a>(pedidos: &'a [Vec<Componente>], id: &Id) -> Vec<Option<&'a Sensor>> {
    let buscar = |c: &'a Vec<Componente>| sensores(c).into_iter().find(|s| s.id == *id);
    pedidos.iter().map(buscar).collect()
}

#[test]
fn en_sensores_intermitentes_hay_sensores_que_se_van_y_vuelven() {
    let pedidos = pedidos(Escenario::SensoresIntermitentes, 50);
    let todos: HashSet<_> = pedidos.iter().flat_map(|c| ids_de_sensores(c)).collect();
    let vuelve = |estados: Vec<bool>| {
        let cambios = estados.windows(2).filter(|par| par[0] != par[1]);
        // Está, falta y vuelve a estar.
        estados[0] && cambios.count() >= 2
    };

    let presente = |id: &Id| -> Vec<bool> {
        let estados = seguir(&pedidos, id).into_iter();
        estados.map(|s| s.is_some()).collect()
    };
    assert!(todos.iter().any(|id| vuelve(presente(id))), "ninguno se va");

    let con_lectura = |id: &Id| -> Vec<bool> {
        let estados = seguir(&pedidos, id).into_iter();
        // Uno que falta no cuenta: acá importa el que está sin Lectura.
        estados.flatten().map(|s| s.lectura.is_some()).collect()
    };
    assert!(
        todos.iter().any(|id| vuelve(con_lectura(id))),
        "ninguno pierde la Lectura"
    );

    let fijo = |id: &Id| presente(id).into_iter().all(|esta| esta);
    assert!(todos.iter().any(|id| fijo(id)), "todos se van");
    let componentes: HashSet<_> = pedidos.iter().map(|c| c.len()).collect();
    assert!(componentes.len() > 1, "ningún Componente se va entero");
}

#[test]
fn los_ids_son_unicos_y_estables() {
    for escenario in Escenario::TODOS {
        let pedidos = pedidos(escenario, 2);
        let primero = ids(&pedidos[0]);

        assert!(!primero.is_empty());
        assert_eq!(primero.iter().collect::<HashSet<_>>().len(), primero.len());
        assert_eq!(primero, ids(&pedidos[1]));
    }
}

fn codigos(escenario: Escenario) -> Vec<String> {
    let instantanea = FuenteFalsa::new(escenario).instantanea().unwrap().unwrap();
    let limitaciones = instantanea.limitaciones.into_iter();
    limitaciones.map(|limitacion| limitacion.codigo).collect()
}

#[test]
fn cada_escenario_trae_las_limitaciones_que_le_tocan() {
    assert_eq!(codigos(Escenario::SinAdmin), ["sin_admin"]);
    assert_eq!(codigos(Escenario::SinDriver), ["driver_no_instalado"]);
    assert_eq!(codigos(Escenario::Normal), [""; 0]);
    assert_eq!(codigos(Escenario::SensoresIntermitentes), [""; 0]);
}

/// Los Tipos de sensor que trae el Componente principal con ese id.
fn tipos(escenario: Escenario, id: &str) -> HashSet<TipoDeSensor> {
    let pedidos = pedidos(escenario, 1);
    let componente = pedidos[0].iter().find(|c| c.id == Id::new(id));
    let componente = componente.unwrap_or_else(|| panic!("falta {id} en {escenario:?}"));
    let sensores = sensores(std::slice::from_ref(componente));
    sensores.iter().map(|sensor| sensor.tipo).collect()
}

#[test]
fn sin_admin_y_sin_driver_traen_solo_los_sensores_que_se_podrian_leer() {
    use TipoDeSensor::*;

    for escenario in [Escenario::SinAdmin, Escenario::SinDriver] {
        // Necesitan el driver: el Super I/O, casi todo el CPU y lo que informa
        // cada módulo de RAM.
        assert_eq!(tipos(escenario, "placa"), HashSet::new());
        assert_eq!(tipos(escenario, "cpu"), HashSet::from([Carga]));
        let pedidos = pedidos(escenario, 1);
        let ram = pedidos[0].iter().find(|c| c.id == Id::new("ram")).unwrap();
        let nombres: Vec<_> = ram.sensores.iter().map(|s| s.nombre.as_str()).collect();
        assert_eq!(nombres, ["Memoria", "Usada", "Disponible"]);
        assert_eq!(tipos(escenario, "gpu"), tipos(Escenario::Normal, "gpu"));
    }
    // El estado del disco no usa el driver, pero sí pide permisos.
    assert_eq!(
        tipos(Escenario::SinDriver, "disco"),
        tipos(Escenario::Normal, "disco")
    );
    assert_eq!(
        tipos(Escenario::SinAdmin, "disco"),
        HashSet::from([Throughput])
    );
}

#[test]
fn normal_trae_todas_las_clases_con_sus_papeles_y_varios_discos() {
    use ClaseDeComponente::*;
    let pedidos = pedidos(Escenario::Normal, 1);
    let papeles = |clase| -> Vec<HashSet<Papel>> {
        let componentes = pedidos[0].iter().filter(|c| c.clase == clase);
        componentes
            .map(|c| {
                let sensores = sensores(std::slice::from_ref(c));
                sensores.iter().filter_map(|s| s.papel).collect()
            })
            .collect()
    };

    let casos: [(_, &[Papel]); 5] = [
        (
            Gpu,
            &[
                Papel::Temperatura,
                Papel::Uso,
                Papel::Ventilador,
                Papel::Consumo,
                Papel::MemoriaUsada,
            ],
        ),
        (
            Cpu,
            &[Papel::Temperatura, Papel::Uso, Papel::Consumo, Papel::Reloj],
        ),
        (
            PlacaMadre,
            &[
                Papel::Temperatura,
                Papel::VentiladorDeCpu,
                Papel::ControlDeVentiladorDeCpu,
                Papel::Ventilador,
                Papel::ControlDeVentilador,
            ],
        ),
        (
            Ram,
            &[Papel::Uso, Papel::MemoriaUsada, Papel::MemoriaDisponible],
        ),
        (
            Disco,
            &[
                Papel::Temperatura,
                Papel::LecturaDeDisco,
                Papel::EscrituraDeDisco,
            ],
        ),
    ];
    for (clase, esperados) in casos {
        let traidos = papeles(clase);
        assert!(!traidos.is_empty(), "falta {clase:?}");
        for papeles in traidos {
            assert_eq!(papeles, esperados.iter().copied().collect(), "{clase:?}");
        }
    }
    assert!(papeles(Disco).len() > 1, "un solo disco");
}

/// El CI busca esta marca para comprobar que la versión de distribución no los trae.
#[test]
fn los_componentes_principales_se_llaman_de_ejemplo() {
    for escenario in Escenario::TODOS {
        for componente in pedidos(escenario, 50).iter().flatten() {
            assert!(
                componente.nombre.ends_with("de ejemplo"),
                "{}",
                componente.nombre
            );
        }
    }
}

#[test]
fn cada_escenario_se_elige_por_su_nombre() {
    let nombres = [
        "normal",
        "sin-admin",
        "sin-driver",
        "sensores-intermitentes",
    ];
    for nombre in nombres {
        assert_eq!(Escenario::con_nombre(nombre).unwrap().nombre(), nombre);
    }

    let error = Escenario::con_nombre("inventado").unwrap_err().to_string();
    for texto in nombres.into_iter().chain(["inventado"]) {
        assert!(error.contains(texto), "falta {texto}: {error}");
    }
}
