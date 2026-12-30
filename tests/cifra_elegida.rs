//! El Sensor que el usuario pone en la cifra de un Componente: se ve en todas las vistas.

mod comun;

use std::time::{Duration, Instant};

use comun::{
    NORMAL, abrir, apretar, dashboard, disco, instantanea, pantalla, pc, ram, recorrer, sensor,
};
use pcmonitor::dashboard::Dashboard;
use pcmonitor::fuente::{Componente, Id, Instantanea, Limitacion, Sensor, TipoDeSensor};
use ratatui::crossterm::event::KeyCode::{BackTab, Char, Down, End, Enter, Esc, Home, Tab};

/// La GPU con esa Lectura en el punto caliente. La común es 50.
fn con_punto_caliente(lectura: Option<f64>) -> Vec<Componente> {
    let mut componentes = pc(NORMAL, NORMAL);
    componentes[2].sensores[1].lectura = lectura;
    componentes
}

fn sin_punto_caliente() -> Vec<Componente> {
    let mut componentes = pc(NORMAL, NORMAL);
    componentes[2].sensores.remove(1);
    componentes
}

/// Desde el tablero, pone en la cifra de la GPU el punto caliente y vuelve.
fn elegir_punto_caliente(d: &mut Dashboard) {
    apretar(d, [Char('1'), Enter, Char('s'), Down, Down, Down, Enter]);
    let grande = ver(d);
    assert!(grande.contains("Temperatura  Punto caliente"), "{grande}");
    apretar(d, [Esc]);
}

fn ver(d: &mut Dashboard) -> String {
    pantalla(d, 150, 40).join("\n")
}

/// Lo que hay entre los bordes del primer panel, que es el de la GPU, sin el ventilador
/// dibujado.
fn panel(d: &mut Dashboard) -> Vec<String> {
    let filas = pantalla(d, 150, 40);
    let filas = filas[2..34].iter().filter(|fila| fila.starts_with('┃'));
    let dentro = filas.map(|fila| sin_ventilador(fila.split('┃').nth(1).unwrap()));
    dentro.filter(|fila| !fila.is_empty()).collect()
}

fn sin_ventilador(fila: &str) -> String {
    let fila = fila.trim();
    let corte = fila.find("        ").unwrap_or(fila.len());
    fila[..corte].into()
}

/// La Lectura de la primera tarjeta del pie.
fn tarjeta(d: &mut Dashboard) -> String {
    let filas = pantalla(d, 150, 40);
    filas[filas.len() - 4].chars().take(28).collect()
}

fn cuantas(filas: &[String], texto: &str) -> usize {
    filas.iter().filter(|fila| fila.contains(texto)).count()
}

fn avanzar(d: &mut Dashboard, segundos: u64) {
    d.avanzar(Instant::now() + Duration::from_secs(segundos))
        .unwrap();
}

/// Un dashboard que ya mostró la primera, con las otras por venir.
fn con_lo_que_viene(guion: impl IntoIterator<Item = Vec<Componente>>) -> Dashboard {
    let mut d = dashboard(guion.into_iter().map(|c| Ok(instantanea(c))));
    avanzar(&mut d, 0);
    d
}

#[test]
fn la_eleccion_cambia_la_cifra_del_panel_y_de_la_tarjeta() {
    let mut d = abrir([con_punto_caliente(Some(72.0))]);
    assert!(panel(&mut d)[0].starts_with("Temperatura Núcleo"));
    assert!(tarjeta(&mut d).contains("50.0 °C"));

    elegir_punto_caliente(&mut d);

    let filas = panel(&mut d);
    // Dice cuál es, y la común sigue abajo.
    assert_eq!(filas[0], "Temperatura Punto caliente");
    assert_eq!(cuantas(&filas, "Punto caliente"), 1, "{filas:#?}");
    assert_eq!(cuantas(&filas, "Temperatura Núcleo"), 1, "{filas:#?}");
    assert_eq!(cuantas(&filas, "Mín 72.0"), 1, "{filas:#?}");
    let tarjeta = tarjeta(&mut d);
    assert!(tarjeta.contains(" caliente 72.0 °C"), "{tarjeta}");
}

#[test]
fn dura_al_salir_y_volver_y_cero_la_saca_de_todas_las_vistas() {
    let mut d = abrir([con_punto_caliente(Some(72.0))]);
    let antes = ver(&mut d);
    elegir_punto_caliente(&mut d);

    apretar(&mut d, [Enter]);
    let grande = ver(&mut d);
    assert!(grande.contains("Temperatura  Punto caliente"), "{grande}");
    assert!(grande.contains("0 vuelve a los datos por defecto"));
    apretar(&mut d, [Tab, BackTab]);
    assert_eq!(ver(&mut d), grande);

    apretar(&mut d, [Char('0')]);
    assert!(ver(&mut d).contains("Temperatura  Núcleo"));
    // El aviso de la cabecera se va con la próxima tecla.
    apretar(&mut d, [Esc, Tab, BackTab]);
    apretar(&mut d, [Char('1')]);
    apretar(&mut d, [Esc]);
    let despues = ver(&mut d);
    assert_eq!(panel_de(&despues), panel_de(&antes));
}

/// Sin la cabecera ni el foco.
fn panel_de(texto: &str) -> Vec<String> {
    let filas = texto.lines().skip(2).take(30);
    let dentro = filas.filter_map(|fila| fila.split('┃').nth(1).map(sin_ventilador));
    dentro.collect()
}

#[test]
fn elegir_el_principal_en_la_lista_tambien_la_saca() {
    let mut d = abrir([con_punto_caliente(Some(72.0))]);
    elegir_punto_caliente(&mut d);
    apretar(&mut d, [Enter, Char('s'), Home, Enter, Esc]);
    assert_eq!(panel(&mut d)[0], "Temperatura Núcleo");
}

#[test]
fn sin_lectura_se_ve_la_raya_con_la_causa_y_nunca_otro() {
    let sin_gpu = || pc(NORMAL, NORMAL).into_iter().take(2).collect();
    let mut d = con_lo_que_viene([
        con_punto_caliente(Some(72.0)),
        con_punto_caliente(None),
        sin_punto_caliente(),
        sin_gpu(),
        con_punto_caliente(Some(73.0)),
    ]);
    elegir_punto_caliente(&mut d);

    for segundo in [2, 4] {
        avanzar(&mut d, segundo);
        let filas = panel(&mut d);
        assert_eq!(filas[0], "Temperatura Punto caliente", "{segundo}");
        assert!(filas[1].starts_with("—  sin Lectura"), "{filas:#?}");
        assert_eq!(cuantas(&filas, "Temperatura Núcleo"), 1);
        let tarjeta = tarjeta(&mut d);
        assert!(tarjeta.contains("— sin Lectura"), "{tarjeta}");
        for (ancho, alto) in [(80, 24), (40, 12), (30, 4), (60, 2)] {
            let filas = pantalla(&mut d, ancho, alto).join("\n");
            assert!(filas.contains('—'), "{ancho}x{alto}: {filas}");
        }
    }

    avanzar(&mut d, 6);
    let filas = panel(&mut d);
    assert_eq!(filas[0], "Este Componente no está");
    assert!(filas[1].starts_with("Temperatura Punto caliente"));
    assert!(tarjeta(&mut d).contains("— no está"));

    avanzar(&mut d, 8);
    assert_eq!(cuantas(&panel(&mut d), "Mín 72.0"), 1);
    assert!(tarjeta(&mut d).contains("73.0 °C"));
}

#[test]
fn la_causa_es_la_limitacion_si_es_lo_que_lo_impide() {
    let con_nucleo = |lectura| {
        let mut componentes = pc(NORMAL, NORMAL);
        let nucleo = sensor("Núcleo #3", TipoDeSensor::Temperatura, lectura);
        componentes[1].sensores.push(nucleo);
        componentes
    };
    let sin_permisos = Instantanea {
        limitaciones: vec![Limitacion::sin_admin()],
        ..instantanea(con_nucleo(None))
    };
    let mut d = dashboard([Ok(instantanea(con_nucleo(Some(61.0)))), Ok(sin_permisos)]);
    avanzar(&mut d, 0);
    apretar(&mut d, [Char('2'), Char('s'), Home]);
    while !ver(&mut d).contains("► Núcleo #3") && !ver(&mut d).contains("►  Núcleo #3") {
        apretar(&mut d, [Down]);
    }
    apretar(&mut d, [Enter, Esc]);
    avanzar(&mut d, 2);
    let filas = ver(&mut d);
    assert!(filas.contains("Temperatura Núcleo #3"), "{filas}");
    assert!(filas.contains("—  sin permisos"), "{filas}");
}

#[test]
fn u_la_deshace_y_r_la_olvida() {
    let mut d = abrir([con_punto_caliente(Some(72.0))]);
    elegir_punto_caliente(&mut d);
    apretar(&mut d, [Char('u')]);
    assert_eq!(panel(&mut d)[0], "Temperatura Núcleo");

    elegir_punto_caliente(&mut d);
    apretar(&mut d, [Char('R')]);
    assert_eq!(panel(&mut d)[0], "Temperatura Núcleo");
    apretar(&mut d, [Char('u')]);
    assert_eq!(panel(&mut d)[0], "Temperatura Punto caliente");
}

#[test]
fn un_fijado_que_pasa_a_la_cifra_no_se_ve_dos_veces_y_despues_vuelve() {
    let mut d = abrir([con_punto_caliente(Some(72.0))]);
    apretar(&mut d, [Char('1'), Enter, Char('s'), Down, Down, Down]);
    apretar(&mut d, [Char('p'), Enter, Esc]);
    assert_eq!(cuantas(&panel(&mut d), "Punto caliente"), 1);

    apretar(&mut d, [Enter, Char('0'), Esc]);
    let filas = panel(&mut d);
    assert_eq!(filas[0], "Temperatura Núcleo");
    assert_eq!(cuantas(&filas, "Punto caliente"), 1);
}

#[test]
fn fijar_el_que_ya_es_la_cifra_no_cambia_nada_y_lo_dice() {
    let mut d = abrir([con_punto_caliente(Some(72.0))]);
    elegir_punto_caliente(&mut d);
    apretar(&mut d, [Enter, Char('p')]);
    let cabecera = pantalla(&mut d, 150, 40)[0].clone();
    assert!(cabecera.contains("ya es la cifra"), "{cabecera}");
    apretar(&mut d, [Char('0'), Esc]);
    assert_eq!(cuantas(&panel(&mut d), "Punto caliente"), 0);
}

#[test]
fn un_dato_principal_elegido_deja_su_fila() {
    let mut d = abrir([con_punto_caliente(Some(72.0))]);
    apretar(
        &mut d,
        [Char('1'), Enter, Char('s'), Down, Down, Enter, Esc],
    );
    let filas = panel(&mut d);
    assert_eq!(filas[0], "Carga Núcleo");
    assert_eq!(cuantas(&filas, "Carga Núcleo"), 1, "{filas:#?}");
    assert_eq!(cuantas(&filas, "Temperatura Núcleo"), 1, "{filas:#?}");
}

#[test]
fn en_grande_la_temperatura_comun_sigue_a_la_vista() {
    let mut d = abrir([con_punto_caliente(Some(72.0))]);
    elegir_punto_caliente(&mut d);
    apretar(&mut d, [Enter]);
    let filas = ver(&mut d);
    assert_eq!(filas.matches("Temperatura Núcleo").count(), 1, "{filas}");
    // Si pasó a un instrumento, no se repite.
    apretar(&mut d, [Char('s'), Home, Down, Down, Enter]);
    let filas = ver(&mut d);
    assert!(filas.contains("Carga  Núcleo"), "{filas}");
    assert_eq!(filas.matches("Temperatura Núcleo").count(), 1, "{filas}");
}

#[test]
fn en_una_ventana_chica_tambien_se_ve_cual_es() {
    let mut componentes = con_punto_caliente(Some(72.0));
    componentes.extend(ram(54.0));
    componentes.push(disco("Disco A", 31.0));
    let mut d = abrir([componentes]);
    elegir_punto_caliente(&mut d);
    // Con el foco en el CPU, la de la GPU va en el renglón de las tarjetas.
    apretar(&mut d, [Char('2')]);
    let filas = pantalla(&mut d, 119, 34).join("\n");
    assert!(filas.contains("1 GPU Punto caliente 72 °C"), "{filas}");
    // Si no entran los nombres, queda la marca.
    let filas = pantalla(&mut d, 80, 24);
    let pie = filas.iter().find(|f| f.contains("1 GPU")).unwrap();
    assert!(pie.contains("1 GPU* 72 °C"), "{pie}");
    // Y donde no entra ni un panel.
    for (ancho, alto) in [(34, 10), (100, 6), (34, 3)] {
        let filas = pantalla(&mut d, ancho, alto).join("\n");
        assert!(filas.contains("caliente"), "{ancho}x{alto}: {filas}");
    }
}

#[test]
fn desde_el_explorador_sigue_siendo_temporal() {
    let mut d = abrir([con_punto_caliente(Some(72.0))]);
    apretar(&mut d, [Char('/')]);
    apretar(&mut d, "caliente".chars().map(Char));
    apretar(&mut d, [Enter, Enter]);
    assert!(ver(&mut d).contains("Temperatura  Punto caliente"));
    apretar(&mut d, [Esc, Esc]);
    apretar(&mut d, [Char('1')]);
    assert!(!ver(&mut d).contains("Punto caliente"));

    // En la lista de esa misma vista, queda.
    apretar(&mut d, [Char('/')]);
    apretar(&mut d, "caliente".chars().map(Char));
    apretar(&mut d, [Enter, Enter, Char('s'), Enter, Esc, Esc]);
    assert!(ver(&mut d).contains("Temperatura Punto caliente"));
}

#[test]
fn distingue_la_memoria_virtual_de_la_fisica() {
    let mut componentes = pc(NORMAL, NORMAL);
    componentes.extend(ram(54.0));
    let mut d = abrir([componentes]);
    apretar(&mut d, [Char('4'), Char('4'), Char('s'), Home]);
    while !ver(&mut d).contains("►  Memoria (Memoria virtual)")
        && !ver(&mut d).contains("► Memoria (Memoria virtual)")
    {
        apretar(&mut d, [Down]);
    }
    apretar(&mut d, [Enter, Esc]);
    let filas = ver(&mut d);
    assert!(filas.contains("Carga Memoria (Memoria virtual)"), "{filas}");
}

#[test]
fn en_ningun_tamano_se_rompe() {
    for lectura in [Some(72.0), Some(123456.7), None] {
        let guion = vec![instantanea(con_punto_caliente(lectura))];
        let mut d = recorrer(guion);
        elegir_punto_caliente(&mut d);
        for en_grande in [false, true] {
            if en_grande {
                apretar(&mut d, [Enter]);
            }
            for ancho in (1..=160).step_by(13) {
                for alto in (1..=45).step_by(2) {
                    pantalla(&mut d, ancho, alto);
                }
            }
        }
    }
}

#[test]
fn un_sensor_que_pasa_a_ser_de_otro_componente_no_se_muestra() {
    let id = Id::new("Temperatura/Punto caliente");
    let mut mudado = sin_punto_caliente();
    mudado[1].sensores.push(Sensor {
        id,
        ..sensor("Punto caliente", TipoDeSensor::Temperatura, Some(99.0))
    });
    let mut d = con_lo_que_viene([con_punto_caliente(Some(72.0)), mudado]);
    elegir_punto_caliente(&mut d);
    avanzar(&mut d, 2);
    assert!(tarjeta(&mut d).contains("— sin Lectura"));
}

#[test]
fn elegir_no_trae_el_panel_que_no_esta() {
    let mut componentes = pc(NORMAL, NORMAL);
    componentes.push(disco("Disco A", 31.0));
    let mut d = abrir([componentes]);
    apretar(&mut d, [Enter, Char('4'), Char('s'), End, Enter, Esc]);
    let filas = ver(&mut d);
    assert!(filas.contains("Escrito 36.2 MB/s"), "{filas}");
    assert_eq!(comun::paneles(&mut d).len(), 2);
}

#[test]
fn en_lo_mas_angosto_igual_se_nota_que_no_es_la_de_siempre() {
    // Con muchas, las tarjetas son angostas y la causa no deja lugar para el nombre.
    let mut componentes = comun::con_muchos(12);
    let nucleo = sensor("Núcleo #3", TipoDeSensor::Temperatura, None);
    componentes[1].sensores.push(nucleo);
    let con_limitacion = Instantanea {
        limitaciones: vec![Limitacion::driver_no_instalado()],
        ..instantanea(componentes)
    };
    let mut d = recorrer(vec![con_limitacion]);
    apretar(&mut d, [Char('2'), Char('s'), Home]);
    while !ver(&mut d).contains("►  Núcleo #3") && !ver(&mut d).contains("► Núcleo #3") {
        apretar(&mut d, [Down]);
    }
    apretar(&mut d, [Enter, Esc]);
    let filas = pantalla(&mut d, 120, 34).join("\n");
    assert!(filas.contains("* — falta"), "{filas}");

    // Si no entra el rótulo, sale el Tipo, no lo que distingue al Sensor.
    let mut d = abrir([con_punto_caliente(Some(72.0))]);
    elegir_punto_caliente(&mut d);
    let filas = pantalla(&mut d, 36, 8).join("\n");
    assert!(filas.contains("caliente"), "{filas}");
}

#[test]
fn el_principal_que_falta_tampoco_se_repite_en_grande() {
    let mut componentes = pc(NORMAL, NORMAL);
    let es_temperatura = |s: &Sensor| s.tipo == TipoDeSensor::Temperatura;
    componentes[1].sensores.retain(|s| !es_temperatura(s));
    let sin_permisos = Instantanea {
        limitaciones: vec![Limitacion::sin_admin()],
        ..instantanea(componentes)
    };
    let mut d = recorrer(vec![sin_permisos]);
    // Primero otro, porque la Carga ya está de reemplazo.
    apretar(&mut d, [Char('2'), Char('s'), End, Enter]);
    apretar(&mut d, [Char('s'), Home]);
    while !ver(&mut d).contains("►■ Carga Total") {
        apretar(&mut d, [Down]);
    }
    apretar(&mut d, [Enter]);
    let filas = ver(&mut d);
    assert!(filas.contains("Carga  Total"), "{filas}");
    assert_eq!(filas.matches("sin permisos").count(), 1, "{filas}");
}

#[test]
fn en_una_tarjeta_angosta_la_marca_le_gana_al_cambio() {
    let mut antes = comun::con_muchos(12);
    antes.push(disco("Disco Z", 40.0));
    let mut despues = comun::con_muchos(12);
    despues.push(disco("Disco Z", 40.0));
    for (lista, lectura) in [(&mut antes, 1234.5), (&mut despues, 1300.5)] {
        lista[3].sensores[2].lectura = Some(lectura);
    }
    let mut d = con_lo_que_viene([antes, despues]);
    apretar(&mut d, [Char('4'), Enter, Char('s'), End, Enter, Esc]);
    avanzar(&mut d, 2);
    let filas = pantalla(&mut d, 120, 34).join("\n");
    let tarjeta = filas.lines().rfind(|f| f.contains("1300.5 MB/s")).unwrap();
    assert!(tarjeta.contains("* 1300.5 MB/s"), "{filas}");
}
