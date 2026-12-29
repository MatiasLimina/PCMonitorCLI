//! Primer punto de prueba de la spec, para el giro del ventilador: Instantáneas, teclas y
//! reloj adentro, pantalla afuera.

mod comun;

use std::time::{Duration, Instant};

use comun::{
    FuenteGuionada, HORA, NORMAL, apretar, dashboard, dashboard_con_demoras, dibujar, instantanea,
    pantalla, pc, ram,
};
use pcmonitor::dashboard::Dashboard;
use pcmonitor::fuente::Componente;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode::{self, Char, Enter, Esc, Tab};

/// Con cinco aspas, el dibujo se repite cada quinto de vuelta: 0,5236 s a 1900 RPM. A
/// estas RPM tarda justo diez cuadros.
const UN_QUINTO_POR_SEGUNDO: f64 = 994.8377;

const fn ms(cuantos: u64) -> Duration {
    Duration::from_millis(cuantos)
}

fn con_rpm(rpm: f64) -> Vec<Componente> {
    pc([50.0, 20.0, rpm, 40.0, 2.0], [50.0, 20.0, rpm, 40.0, 2.0])
}

/// Un dashboard abierto en `inicio`. La Fuente no contesta ningún pedido posterior.
fn abierto(componentes: Vec<Componente>, teclas: &[KeyCode]) -> (Dashboard, Instant) {
    let primera = Some(Ok(instantanea(componentes)));
    let mut d = dashboard_con_demoras(std::iter::once(primera).chain((0..100).map(|_| None)));
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    apretar(&mut d, teclas.iter().copied());
    (d, inicio)
}

fn ver(d: &mut Dashboard) -> Buffer {
    dibujar(d, 150, 40)
}

/// Lo que se ve en cada cuadro, desde el primero, contando el de `inicio`.
fn cuadros(d: &mut Dashboard, inicio: Instant, cuantos: u64) -> Vec<Buffer> {
    let mut vistos = vec![ver(d)];
    for cuadro in 1..=cuantos {
        d.avanzar(inicio + ms(100) * cuadro as u32).unwrap();
        vistos.push(ver(d));
    }
    vistos
}

/// En qué cuadro se vuelve a ver lo mismo que al principio.
fn cuando_se_repite(rpm: f64) -> Option<usize> {
    let (mut d, inicio) = abierto(con_rpm(rpm), &[Enter, Char('1')]);
    let vistos = cuadros(&mut d, inicio, 12);
    (1..vistos.len()).find(|n| vistos[*n] == vistos[0])
}

#[test]
fn el_giro_es_proporcional_a_las_rpm() {
    assert_eq!(cuando_se_repite(UN_QUINTO_POR_SEGUNDO), Some(10));
    assert_eq!(cuando_se_repite(2.0 * UN_QUINTO_POR_SEGUNDO), Some(5));
}

/// La app con todas las clases, con el ventilador de la GPU y el del CPU a `rpm`.
fn completa(rpm: Option<f64>) -> Vec<Componente> {
    let mut componentes = con_rpm(0.0);
    componentes[0].subcomponentes[0].sensores[0].lectura = rpm;
    componentes[2].sensores[3].lectura = rpm;
    componentes.extend(ram(54.0));
    componentes
}

#[test]
fn animar_no_pide_instantaneas_de_mas() {
    // Una por segundo, de 0 a 3 s: si pide otra, la Fuente guionada falla.
    let guion = [51.0, 52.0, 53.0, 54.0].map(|t| pc(NORMAL, [t, 20.0, 1000.0, 40.0, 2.0]));
    let mut d = dashboard(guion.map(|c| Ok(instantanea(c))));
    let inicio = Instant::now();
    let (mut ahora, mut dibujos) = (inicio, 0);
    // Lo que hace la app: avanzar, dibujar y esperar.
    while ahora < inicio + ms(4000) {
        d.avanzar(ahora).unwrap();
        ver(&mut d);
        dibujos += 1;
        ahora += d.espera(ahora);
    }
    assert!((38..=44).contains(&dibujos), "{dibujos} en 4 s");
    apretar(&mut d, [Char('2')]);
    assert!(pantalla(&mut d, 150, 40).join("\n").contains("Máx 54.0"));
}

#[test]
fn el_teclado_no_acelera_ni_frena_el_giro() {
    let (mut d, inicio) = abierto(con_rpm(UN_QUINTO_POR_SEGUNDO), &[Enter, Char('1')]);
    let primero = ver(&mut d);
    for milis in (0..=1000).step_by(20) {
        d.avanzar(inicio + ms(milis)).unwrap();
        let igual = ver(&mut d) == primero;
        assert_eq!(igual, !(100..1000).contains(&milis), "{milis} ms");
    }
}

/// Cuánto espera la app para volver a dibujar, después de mostrar esa pantalla.
fn espera(componentes: Vec<Componente>, teclas: &[KeyCode], ancho: u16, alto: u16) -> Duration {
    let (mut d, inicio) = abierto(componentes, teclas);
    pantalla(&mut d, ancho, alto);
    d.espera(inicio)
}

#[test]
fn redibuja_mas_seguido_solo_si_hay_un_ventilador_girando_a_la_vista() {
    let girando = || completa(Some(1200.0));
    let en_grande = [Enter, Char('1')];
    assert_eq!(espera(girando(), &[], 150, 40), ms(100));
    assert_eq!(espera(girando(), &en_grande, 150, 40), ms(100));
    assert_eq!(espera(girando(), &en_grande, 80, 24), ms(100));
    // El menú no lo tapa.
    assert_eq!(espera(girando(), &[Char('n')], 150, 40), ms(100));
    assert_eq!(espera(girando(), &[Enter, Char('3')], 150, 40), ms(1000));

    let sin_giro = [
        (
            "la RAM no tiene",
            girando(),
            &[Enter, Char('4')][..],
            150,
            40,
        ),
        ("en el explorador", girando(), &[Char('/')], 150, 40),
        ("en el panel no entra", girando(), &[Tab], 120, 34),
        ("en una ventana chica no entra", girando(), &[], 80, 24),
        ("con la ventana tapada", girando(), &en_grande, 79, 24),
        ("detenido", completa(Some(0.0)), &en_grande, 150, 40),
        (
            "se muestra como 0",
            completa(Some(0.4)),
            &en_grande,
            150,
            40,
        ),
        ("sin Lectura", completa(None), &en_grande, 150, 40),
    ];
    for (caso, componentes, teclas, ancho, alto) in sin_giro {
        assert_eq!(espera(componentes, teclas, ancho, alto), ms(1000), "{caso}");
    }
}

#[test]
fn se_anima_un_solo_ventilador_por_pantalla() {
    let otro = |n: usize| {
        let mut fan = completa(Some(900.0))[2].sensores[3].clone();
        fan.nombre = format!("System Fan #{n}");
        fan.id = pcmonitor::fuente::Id::new(&fan.nombre);
        fan
    };
    let mut componentes = completa(Some(1200.0));
    componentes[0].subcomponentes[0]
        .sensores
        .extend([otro(1), otro(2)]);
    for teclas in [
        &[][..],
        &[Enter, Char('1')],
        &[Enter, Char('2')],
        &[Enter, Char('3')],
    ] {
        let (mut d, inicio) = abierto(componentes.clone(), teclas);
        let vistos = cuadros(&mut d, inicio, 3);
        let lugares = vistos[0].area.positions();
        let cambian: Vec<_> = lugares.filter(|p| vistos[0][*p] != vistos[3][*p]).collect();
        let recorrido = |eje: fn(&ratatui::layout::Position) -> u16| {
            let valores = cambian.iter().map(eje);
            valores.clone().max().unwrap() - valores.min().unwrap() + 1
        };
        // El más grande mide 22 columnas por 11 filas.
        assert!(recorrido(|p| p.x) <= 22, "{teclas:?}");
        assert!(recorrido(|p| p.y) <= 11, "{teclas:?}");
    }
}

fn cabecera(d: &mut Dashboard) -> String {
    pantalla(d, 150, 40)[0].clone()
}

fn barra(d: &mut Dashboard) -> String {
    pantalla(d, 150, 40)[39].clone()
}

#[test]
fn v_frena_el_ventilador_y_lo_suelta() {
    for vista in [&[][..], &[Enter, Char('1')]] {
        let (mut d, inicio) = abierto(con_rpm(1200.0), vista);
        let vistos = cuadros(&mut d, inicio, 2);
        assert!(vistos[1] != vistos[2]);

        apretar(&mut d, [Char('v')]);
        assert!(cabecera(&mut d).ends_with("Ventilador quieto. v lo suelta"));
        let quietos = cuadros(&mut d, inicio + ms(200), 5);
        assert!(quietos.iter().all(|cuadro| *cuadro == quietos[0]));
        assert_eq!(d.espera(inicio + ms(700)), ms(300));

        apretar(&mut d, [Char('v')]);
        assert!(cabecera(&mut d).ends_with("Ventilador suelto: gira según sus RPM"));
        // Sigue desde donde estaba.
        let sueltos = cuadros(&mut d, inicio + ms(700), 2);
        assert!(sueltos[0] != sueltos[2]);
    }
}

#[test]
fn frenado_sigue_asi_al_cambiar_de_vista() {
    let teclas = [Char('v'), Enter, Char('1'), Esc, Enter];
    assert_eq!(espera(con_rpm(1200.0), &teclas, 150, 40), ms(1000));
}

#[test]
fn al_soltarlo_sigue_desde_donde_estaba() {
    let (mut d, inicio) = abierto(con_rpm(1200.0), &[Char('v')]);
    let quieto = ver(&mut d);
    apretar(&mut d, [Char('v')]);
    d.avanzar(inicio + ms(900)).unwrap();
    // Sin la cabecera, que cambia de aviso.
    assert!(ver(&mut d).content[150..] == quieto.content[150..]);
}

#[test]
fn la_barra_muestra_v_solo_si_hay_un_ventilador_para_frenar() {
    let (mut d, _) = abierto(completa(Some(1200.0)), &[Enter, Char('1')]);
    assert!(barra(&mut d).contains(" v  ventilador"));
    // Frenado, es la que lo suelta.
    apretar(&mut d, [Char('v')]);
    assert!(barra(&mut d).contains(" v  ventilador"));
    apretar(&mut d, [Char('4')]);
    assert!(!barra(&mut d).contains("ventilador"));
}

#[test]
fn las_aspas_frenadas_no_se_confunden_con_un_ventilador_detenido() {
    let nota = "dibujo quieto";
    let ver = |rpm, teclas: &[KeyCode]| {
        let (mut d, _) = abierto(completa(Some(rpm)), teclas);
        pantalla(&mut d, 150, 40).join("\n")
    };
    assert!(!ver(1200.0, &[Enter, Char('1')]).contains(nota));
    assert!(ver(1200.0, &[Enter, Char('1'), Char('v')]).contains(nota));
    assert!(!ver(0.0, &[Enter, Char('1'), Char('v')]).contains(nota));
}

#[test]
fn si_windows_pide_menos_movimiento_no_gira_y_v_lo_explica() {
    let primera = Some(Ok(instantanea(con_rpm(1200.0))));
    let fuente = FuenteGuionada([primera].into());
    let mut d = Dashboard::new(Box::new(fuente), None, || HORA.into(), false, None);
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    apretar(&mut d, [Enter, Char('1')]);

    let vistos = cuadros(&mut d, inicio, 5);
    assert!(vistos.iter().all(|cuadro| *cuadro == vistos[0]));
    assert_eq!(d.espera(inicio + ms(500)), ms(500));
    assert!(!barra(&mut d).contains(" v "));

    // Las veces que sea: no lo suelta.
    for _ in 0..2 {
        apretar(&mut d, [Char('v')]);
        let aviso = "Windows pide menos movimiento: el ventilador queda quieto";
        assert!(cabecera(&mut d).ends_with(aviso));
        assert_eq!(d.espera(inicio + ms(500)), ms(500));
    }
}
