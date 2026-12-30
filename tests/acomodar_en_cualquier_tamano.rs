//! Los paneles se acomodan en cualquier tamaño de ventana: si no entran, el tablero se desplaza
//! y los dibuja más anchos, sin cambiar lo que eligió el usuario.

mod comun;

use pcmonitor::dashboard::Dashboard;
use pcmonitor::fuente::{Componente, TipoDeSensor};
use ratatui::crossterm::event::KeyCode::{self, *};

use comun::{NORMAL, abrir, apretar, con_muchos, disco, paneles, pantalla, pc, ram};

type Tamano = (u16, u16);

/// Las tarjetas quedan: 1 GPU, 2 CPU, 3 placa, 4 RAM y 5 disco.
fn cinco() -> Vec<Componente> {
    let mut componentes = pc(NORMAL, NORMAL);
    componentes.extend(ram(54.0));
    componentes.push(disco("NVMe 1 TB", 37.0));
    componentes
}

fn texto(d: &mut Dashboard, (ancho, alto): Tamano) -> String {
    pantalla(d, ancho, alto).join("\n")
}

fn aviso(d: &mut Dashboard, (ancho, alto): Tamano) -> String {
    pantalla(d, ancho, alto)[0].trim().into()
}

/// Los números de los paneles a la vista, en orden, con `►` en el enfocado.
fn a_la_vista(d: &mut Dashboard, (ancho, alto): Tamano) -> Vec<String> {
    let filas = pantalla(d, ancho, alto);
    let vigas = filas.iter().filter(|fila| fila.contains('━'));
    let pedazos = vigas.flat_map(|fila| fila.split(['━', '┏', '┳', '┓', '┣', '┻', '┫', '┃', '╋']));
    let numeros = pedazos.filter_map(|pedazo| {
        let numero = pedazo.trim().split(' ').next()?;
        let solo = numero.trim_start_matches('►');
        // "3 más: Enter" no es un título.
        let es_titulo = solo.parse::<usize>().is_ok() && !pedazo.contains("más");
        es_titulo.then(|| numero.to_string())
    });
    numeros.collect()
}

/// Cuántos dice que quedan arriba y abajo.
fn fuera(d: &mut Dashboard, tamano: Tamano) -> (usize, usize) {
    let filas = pantalla(d, tamano.0, tamano.1);
    let cuantos = |marca: char| {
        let filas = filas.iter().filter(|fila| fila.contains('━'));
        let mut despues = filas.filter_map(|fila| Some(fila.split_once(marca)?.1));
        despues.next().map_or(0, |resto| {
            let numero: String = resto
                .trim_start()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            numero.parse().unwrap()
        })
    };
    (cuantos('↑'), cuantos('↓'))
}

const CHICAS: [Tamano; 2] = [(80, 24), (71, 34)];

#[test]
fn todas_las_teclas_que_acomodan_andan_en_una_ventana_chica() {
    for tamano in CHICAS {
        let mut d = abrir([cinco()]);
        pantalla(&mut d, tamano.0, tamano.1);
        for (teclas, esperado, dice) in [
            (
                &[Char('5')][..],
                &["1", "2", "►5"][..],
                "NVMe 1 TB entró al tablero. u deshace",
            ),
            (
                &[Char('<')],
                &["1", "►5", "2"],
                "NVMe 1 TB: lugar 2 de 3. u deshace",
            ),
            (
                &[Char('+'), Char('+')],
                &["1", "►5", "2"],
                "NVMe 1 TB ocupa dos tercios. u deshace",
            ),
            (
                &[Char('d')],
                &["1", "►2"],
                "NVMe 1 TB salió del tablero. u deshace",
            ),
            (&[Char('u')], &["1", "►5", "2"], "Último cambio deshecho"),
            (
                &[Char('n'), Enter],
                &["1", "5", "2", "►3"],
                "Placa madre B550 entró al tablero. u deshace",
            ),
            (&[Char('R')], &["1", "►2"], "Acomodo inicial. u deshace"),
        ] {
            apretar(&mut d, teclas.iter().copied());
            assert!(aviso(&mut d, tamano).ends_with(dice), "{tamano:?} {dice}");
            let en_orden = paneles(&mut d);
            let en_orden = en_orden.iter().map(|p| p.split(' ').next().unwrap());
            assert_eq!(en_orden.collect::<Vec<_>>(), esperado, "{tamano:?}");
            pantalla(&mut d, tamano.0, tamano.1);
        }

        // `p` fija y suelta igual que en una ventana grande.
        apretar(&mut d, [Char('/')]);
        apretar(&mut d, "caliente".chars().map(Char));
        apretar(&mut d, [Enter, Char('p'), Esc, Char('1')]);
        assert!(texto(&mut d, tamano).contains("Punto caliente"));
    }
}

#[test]
fn si_no_entran_se_desplaza_hasta_el_elegido_y_dice_cuantos_quedan() {
    for tamano in [(80, 24), (71, 34), (50, 30), (40, 10), (120, 34), (200, 20)] {
        let mut d = abrir([con_muchos(30)]);
        pantalla(&mut d, tamano.0, tamano.1);
        apretar(&mut d, ('3'..='9').map(Char));
        for _ in 10..=30 {
            apretar(&mut d, [Char('n'), Enter]);
            assert!(!aviso(&mut d, tamano).contains("agrandá"));
        }
        for elegido in (1..=30).chain([30, 29, 1]) {
            while !a_la_vista(&mut d, tamano).contains(&format!("►{elegido}")) {
                let antes = a_la_vista(&mut d, tamano);
                let hay_uno = antes.iter().filter(|n| n.starts_with('►')).count();
                assert_eq!(hay_uno, 1, "{tamano:?}: {antes:?}");
                apretar(&mut d, [Tab]);
            }
            let vista = a_la_vista(&mut d, tamano);
            let numero = |n: &String| n.trim_start_matches('►').parse::<usize>().unwrap();
            let vista: Vec<_> = vista.iter().map(numero).collect();
            assert!(vista.windows(2).all(|par| par[0] + 1 == par[1]));
            let esperado = (vista[0] - 1, 30 - vista.last().unwrap());
            assert_eq!(fuera(&mut d, tamano), esperado, "{tamano:?}, {elegido}");
        }
    }
}

#[test]
fn el_elegido_se_ve_entero_con_sus_fijados() {
    for tamano in [(80, 24), (71, 34), (120, 34)] {
        let mut componentes = con_muchos(12);
        for i in 0..4 {
            let extra = comun::sensor(&format!("Extra {i}"), TipoDeSensor::Otro, Some(1.0));
            componentes[2].sensores.push(extra);
        }
        let mut d = abrir([componentes]);
        pantalla(&mut d, tamano.0, tamano.1);
        apretar(&mut d, ('3'..='9').map(Char));
        apretar(&mut d, [Char('/')]);
        apretar(&mut d, "Extra".chars().map(Char));
        apretar(&mut d, [Enter]);
        apretar(&mut d, [Char('p'), Down].repeat(4));
        apretar(&mut d, [Esc, Char('1')]);
        let filas = texto(&mut d, tamano);
        for dato in [
            "Ventilador #1",
            "VRAM usada",
            "Extra 0",
            "Extra 1",
            "Extra 2",
            "Extra 3",
        ] {
            assert!(filas.contains(dato), "{tamano:?}, falta {dato}: {filas}");
        }
        assert!(!filas.contains("más: Enter"), "{filas}");
    }
}

/// Dónde empieza y termina cada panel de la fila del enfocado.
fn cortes(d: &mut Dashboard, tamano: Tamano) -> Vec<usize> {
    let filas = pantalla(d, tamano.0, tamano.1);
    let titulo = filas.iter().position(|fila| fila.contains("━►")).unwrap();
    let celdas = filas[titulo + 1].chars().enumerate();
    celdas.filter(|(_, c)| *c == '┃').map(|(x, _)| x).collect()
}

#[test]
fn el_que_no_entra_con_su_ancho_se_dibuja_mas_ancho_y_lo_recupera() {
    let mut d = abrir([cinco()]);
    // La GPU abre en un tercio y el CPU, en la mitad.
    let grande = pantalla(&mut d, 150, 40);
    assert_eq!(cortes(&mut d, (120, 40)), [0, 40, 99, 119]);
    assert_eq!(cortes(&mut d, (100, 40)), [0, 50, 99]);
    assert_eq!(cortes(&mut d, (71, 34)), [0, 35, 70]);
    assert_eq!(cortes(&mut d, (60, 34)), [0, 59]);
    assert_eq!(pantalla(&mut d, 150, 40), grande);
}

#[test]
fn si_no_se_ve_el_cambio_de_ancho_el_aviso_dice_igual_cual_quedo() {
    let mut d = abrir([cinco()]);
    for (tamano, teclas, dice) in [
        ((80, 24), '-', "queda en un tercio"),
        ((80, 24), '+', "ocupa la mitad"),
        (
            (60, 34),
            '+',
            "Queda en dos tercios, pero acá se ve más ancho",
        ),
        ((40, 12), '-', "la mitad"),
        ((26, 6), '-', "Queda en un tercio"),
    ] {
        pantalla(&mut d, tamano.0, tamano.1);
        let antes = pantalla(&mut d, tamano.0, tamano.1);
        apretar(&mut d, [Char(teclas)]);
        let despues = pantalla(&mut d, tamano.0, tamano.1);
        assert!(despues[0].contains(dice), "{tamano:?}: {}", despues[0]);
        assert!(!despues[0].contains('…'), "{}", despues[0]);
        assert_eq!(antes[1..], despues[1..], "{tamano:?}");
    }
    // Un tercio, como dijo el último.
    assert_eq!(cortes(&mut d, (150, 40)), [0, 50, 99, 149]);
}

#[test]
fn las_flechas_siguen_lo_que_se_ve_aunque_los_anchos_cambien() {
    let mut d = abrir([con_muchos(5)]);
    // En 71 columnas quedan 1 2 / 3 4 / 5; en 150, 1 2 / 3 4 5.
    apretar(&mut d, ('3'..='5').map(Char));
    let ventana = (71, 40);
    pantalla(&mut d, ventana.0, ventana.1);
    for (codigo, esperado) in [(Up, "►3"), (Right, "►4"), (Up, "►2"), (Left, "►1")] {
        apretar(&mut d, [codigo]);
        let vista = a_la_vista(&mut d, ventana);
        assert!(vista.contains(&esperado.to_string()), "{vista:?}");
    }
}

#[test]
fn el_menu_se_usa_en_cualquier_tamano() {
    for tamano in [(80, 24), (56, 12), (40, 12), (24, 8), (20, 5), (12, 3)] {
        let mut d = abrir([con_muchos(30)]);
        pantalla(&mut d, tamano.0, tamano.1);
        apretar(&mut d, [Char('n')]);
        for elegido in 3..=30 {
            let filas = texto(&mut d, tamano);
            let marca = format!("► {elegido:>2} ");
            assert!(filas.contains(&marca), "{tamano:?}, {marca}: {filas}");
            apretar(&mut d, [Down]);
        }
        apretar(&mut d, [Up, Enter]);
        assert!(paneles(&mut d).contains(&"►30 Disco 30".to_string()));
    }
}

#[test]
fn un_tablero_vacio_dice_como_llenarlo_en_cualquier_tamano() {
    for tamano in [(80, 24), (71, 34), (40, 12), (30, 8), (20, 6)] {
        let mut d = abrir([cinco()]);
        pantalla(&mut d, tamano.0, tamano.1);
        apretar(&mut d, [Char('d'), Char('d'), Null]);
        let filas = texto(&mut d, tamano);
        let palabras: Vec<_> = filas.split_whitespace().collect();
        let filas = palabras.join(" ");
        assert!(
            filas.contains("El tablero está vacío"),
            "{tamano:?}: {filas}"
        );
        assert!(filas.contains("n "), "{tamano:?}: {filas}");
    }
}

/// Cualquier tecla en cualquier tamaño: no se rompe, y el elegido se ve.
#[test]
fn en_ningun_tamano_se_pierde_el_elegido() {
    let teclas = "34567+-<>dun".chars().map(Char);
    let teclas: Vec<KeyCode> = teclas.chain([Enter, Down, Tab, Up, Char('R')]).collect();
    let mut d = abrir([con_muchos(9)]);
    let mut i = 0;
    let anchos = (1..=80).chain((81..=125).step_by(4));
    let tamanos = anchos.flat_map(|ancho| {
        (1 + ancho % 2..=36)
            .step_by(2)
            .map(move |alto| (ancho, alto))
    });
    for (ancho, alto) in tamanos {
        pantalla(&mut d, ancho, alto);
        apretar(&mut d, [teclas[i % teclas.len()]]);
        i += 7;
        let filas = texto(&mut d, (ancho, alto));
        assert!(!filas.contains("agrandá"), "{ancho}x{alto}: {filas}");
        if filas.contains("►En grande") {
            apretar(&mut d, [Esc]);
        }
        let filas = texto(&mut d, (ancho, alto));
        if ancho >= 30 && alto >= 4 {
            let elegido = filas.lines().skip(1).any(|fila| fila.contains('►'));
            assert!(
                elegido || filas.contains("vacío"),
                "{ancho}x{alto}: {filas}"
            );
        }
    }
}

/// Sin recuadros se ven uno debajo del otro, aunque a lo ancho entrarían dos.
#[test]
fn en_la_lista_de_tiras_las_flechas_van_al_de_arriba_y_al_de_abajo() {
    let mut d = abrir([con_muchos(5)]);
    pantalla(&mut d, 80, 7);
    apretar(&mut d, ('3'..='5').map(Char));
    for (codigo, esperado) in [(Up, '4'), (Up, '3'), (Up, '2'), (Down, '3'), (Down, '4')] {
        apretar(&mut d, [codigo]);
        let filas = texto(&mut d, (80, 7));
        assert!(filas.contains(&format!("►{esperado} ")), "{filas}");
    }
}

#[test]
fn con_un_solo_renglon_tambien_dice_cuantos_quedan() {
    let mut d = abrir([con_muchos(5)]);
    pantalla(&mut d, 20, 2);
    apretar(&mut d, ('3'..='5').map(Char));
    apretar(&mut d, [Tab, Tab]);
    let fila = pantalla(&mut d, 20, 2)[1].clone();
    assert!(
        fila.contains("CPU 50.0 °C") && fila.ends_with("↑1 ↓3"),
        "{fila}"
    );
}
