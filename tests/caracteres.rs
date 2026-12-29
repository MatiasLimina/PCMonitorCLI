//! Los tres niveles de caracteres de la tecla `g`, en todas las vistas.

mod comun;

use std::time::Instant;

use pcmonitor::dashboard::Dashboard;
use pcmonitor::fuente::{ClaseDeComponente, Componente, Instantanea, Limitacion, TipoDeSensor};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode::{self, *};

use comun::{
    NORMAL, abrir, apretar, componente, con_muchos, cpu, dashboard_con_demoras, de_clase, dibujar,
    disco, gpu, pantalla, pc, ram, recorrer, sensor,
};

const COMPLETO: usize = 0;
const BLOQUES: usize = 1;
const ASCII: usize = 2;

const TAMANOS: [(u16, u16); 4] = [(150, 40), (120, 34), (120, 30), (80, 24)];

/// La tabla del README del diseño, carácter por carácter. Lo que no nombra sale de la
/// maqueta.
const EN_BLOQUES: (&str, &str) = ("━┃┏┓┗┛┣┫┳┻╋▗▖▝▘▸▾", "▄▌▄▄████▄██▄▄▀▀►▼");
const EN_ASCII: (&str, &str) = (
    "━┃┏┓┗┛┣┫┳┻╋░▒▓·▸▾↑↓←→►■—═║╔╗╚╝├┤−…›▌▗▖▝▘",
    "-|+++++++++--=.>v^v<>>*-=#####||-~>|    ",
);

fn traducir(letra: &str, (de, a): (&str, &str)) -> String {
    let lugar = de.chars().position(|c| letra.starts_with(c));
    lugar.map_or(letra.into(), |i| a.chars().nth(i).unwrap().to_string())
}

/// Las tarjetas quedan: 1 GPU, 2 CPU, 3 placa, 4 RAM y 5 disco.
fn cinco(momento: comun::Momento) -> Vec<Componente> {
    let mut componentes = pc(momento, momento);
    componentes.extend(ram(54.0));
    componentes.push(disco("NVMe 1 TB", 37.0));
    componentes
}

/// Con historial, para que haya líneas y flechas.
fn con_historial() -> Vec<Vec<Componente>> {
    let lecturas = [50.0, 62.0, 58.0, 58.0, 71.0, 66.0, 40.0, 55.0, 80.0, 61.0];
    let momentos = lecturas.map(|t| [t, t / 2.0, 1000.0 + t * 4.0, t, 2.0]);
    momentos.into_iter().map(cinco).collect()
}

/// Lo que se ve en ese nivel después de esas teclas.
fn ver(
    mut d: Dashboard,
    nivel: usize,
    teclas: &[KeyCode],
    (ancho, alto): (u16, u16),
) -> (Buffer, Dashboard) {
    // Mide la ventana. Con menos de 80x24, las teclas no hacen nada.
    dibujar(&mut d, ancho.max(80), alto.max(24));
    apretar(&mut d, vec![Char('g'); nivel]);
    apretar(&mut d, teclas.iter().copied());
    (dibujar(&mut d, ancho, alto), d)
}

/// Las teclas que llevan a cada vista.
const VISTAS: [&[KeyCode]; 16] = [
    &[],
    &[Char('n')],
    &[Char('d'), Char('d')],
    &[Char('3'), Char('4')],
    &[Enter],
    &[Enter, Tab],
    &[Enter, Tab, Tab],
    &[Enter, Tab, Tab, Tab],
    &[Enter, Tab, Tab, Tab, Tab],
    &[Enter, Char('s'), Down, Down, Down],
    &[Char('/')],
    &[Char('/'), Char('t'), Enter, Down],
    &[Char('/'), Char('z'), Char('z')],
    &[Char('/'), Enter, Right, Char('p')],
    &[Char('?')],
    &[Enter, Char('?')],
];

fn todas_las_limitaciones(componentes: Vec<Componente>) -> Instantanea {
    Instantanea {
        componentes,
        limitaciones: vec![
            Limitacion::sin_admin(),
            Limitacion::driver_no_instalado(),
            Limitacion::driver_no_responde(),
        ],
    }
}

/// En todas las vistas y tamaños, compara lo que se ve en ese nivel con el completo, celda
/// por celda. La cabecera no, porque el aviso cambia.
fn comparar(nivel: usize, revisar: impl Fn(&str, &str) -> bool) {
    let guiones: [fn() -> Dashboard; 3] = [
        || abrir(con_historial()),
        || abrir([con_muchos(14)]),
        || recorrer(vec![todas_las_limitaciones(cinco(NORMAL))]),
    ];
    for guion in guiones {
        for tamano in TAMANOS {
            for teclas in VISTAS {
                let (completo, _) = ver(guion(), COMPLETO, teclas, tamano);
                let (otro, _) = ver(guion(), nivel, teclas, tamano);
                let ancho = usize::from(tamano.0);
                let celdas = completo.content.iter().zip(&otro.content);
                for (i, (completa, otra)) in celdas.enumerate().skip(ancho) {
                    let (completa, otra) = (completa.symbol(), otra.symbol());
                    assert!(
                        revisar(completa, otra),
                        "{completa:?} pasó a {otra:?} en {}x{} de {tamano:?}, con {teclas:?}",
                        i % ancho,
                        i / ancho,
                    );
                }
            }
        }
    }
}

#[test]
fn en_bloques_cambian_solo_los_caracteres_de_la_tabla() {
    comparar(BLOQUES, |completa, otra| {
        traducir(completa, EN_BLOQUES) == otra
    });
}

#[test]
fn en_ascii_los_textos_quedan_en_su_lugar_y_los_dibujos_siguen_la_tabla() {
    comparar(ASCII, |completa, otra| {
        // Las cifras y los dibujos cambian de forma, no solo de carácter.
        if " █▀▄".contains(completa) {
            " #+_|.".contains(otra)
        } else {
            traducir(completa, EN_ASCII) == otra
        }
    });
}

fn es_simple(letra: &str) -> bool {
    letra.is_ascii() || "áéíóúüñÁÉÍÓÚÜÑ¿¡°".contains(letra)
}

/// Un nombre de la Fuente puede traer cualquier cosa.
fn con_nombres_raros() -> Vec<Componente> {
    let nombre = "Núcleo ▸│█ niño™ 中 e\u{301} °C";
    let sensores = vec![
        sensor(nombre, TipoDeSensor::Temperatura, Some(41.0)),
        sensor("─╌⣿", TipoDeSensor::Carga, None),
    ];
    let mut componentes = cinco(NORMAL);
    componentes.push(de_clase(
        ClaseDeComponente::Disco,
        componente("Disco ▓▒░ ñandú", sensores.clone(), vec![]),
    ));
    componentes.push(componente("Red “─”", sensores, vec![]));
    componentes
}

#[test]
fn en_ascii_no_queda_ningun_otro_caracter_en_ninguna_vista() {
    let guiones: [fn() -> Dashboard; 4] = [
        || abrir(con_historial()),
        || abrir([con_nombres_raros()]),
        || recorrer(vec![todas_las_limitaciones(con_nombres_raros())]),
        || abrir([vec![]]),
    ];
    for guion in guiones {
        for tamano in TAMANOS.into_iter().chain([(79, 23), (40, 10)]) {
            for teclas in VISTAS {
                let (buffer, _) = ver(guion(), ASCII, teclas, tamano);
                let raras: String = buffer.content.iter().map(|c| c.symbol()).collect();
                let raras: String = raras
                    .chars()
                    .filter(|c| !es_simple(&c.to_string()))
                    .collect();
                assert_eq!(raras, "", "en {tamano:?} con {teclas:?}");
            }
        }
    }
}

#[test]
fn en_ascii_se_conservan_tildes_enie_y_grados() {
    let (_, mut d) = ver(
        abrir([con_nombres_raros()]),
        ASCII,
        &[Char('/'), Char('n'), Char('i'), Char('ñ')],
        (150, 40),
    );
    let filas = pantalla(&mut d, 150, 40).join("\n");
    // El de dos columnas sigue ocupando dos.
    assert!(filas.contains("Núcleo >|# niño? ?  e °C"), "{filas}");
    assert!(filas.contains("ñandú"), "{filas}");
    assert!(filas.contains("Mín"), "{filas}");
}

#[test]
fn en_ascii_las_cifras_se_dibujan_con_numerales_y_las_chicas_con_rayas() {
    let gigante = abrir([vec![gpu([72.4, 20.0, 1000.0, 40.0, 2.0])]]);
    let (_, mut d) = ver(gigante, ASCII, &[Enter], (150, 40));
    let filas = pantalla(&mut d, 150, 40);
    let recorte =
        |fila: &str, desde, cuantos| -> String { fila.chars().skip(desde).take(cuantos).collect() };
    let arriba = filas.iter().position(|f| f.contains("#########")).unwrap();
    let siete: Vec<_> = filas[arriba..arriba + 11]
        .iter()
        .map(|f| recorte(f, 5, 14))
        .collect();
    let techo = "##############";
    let asta = "          ####";
    let mut esperado = vec![techo; 2];
    esperado.extend([asta; 9]);
    assert_eq!(siete, esperado, "{}", filas.join("\n"));

    // Las del gráfico de uso: "20.0".
    let texto = filas.join("\n");
    for renglon in [" _    _      _", " _|  | |    | |", "|_   |_|  . |_|"] {
        assert!(texto.contains(renglon), "falta {renglon:?} en\n{texto}");
    }
}

#[test]
fn en_ascii_la_linea_del_historial_va_sin_sombra() {
    let quieta = || vec![gpu([72.4, 20.0, 1000.0, 40.0, 2.0])];
    let (_, mut d) = ver(abrir([quieta(), quieta()]), ASCII, &[Enter], (150, 40));
    // La mitad izquierda, debajo de la cifra: solo la línea y los puntos de la grilla.
    let filas = pantalla(&mut d, 150, 40);
    let historial = filas[17..33]
        .iter()
        .flat_map(|f| f.chars().take(97).skip(1));
    let dibujo: String = historial.filter(|c| "#+".contains(*c)).collect();
    assert!(!dibujo.is_empty() && !dibujo.contains('+'), "{dibujo}");
}

#[test]
fn en_ascii_las_tarjetas_van_sin_bisel() {
    let (_, mut d) = ver(abrir([pc(NORMAL, NORMAL)]), ASCII, &[], (150, 40));
    let filas = pantalla(&mut d, 150, 40);
    let tarjetas = filas.iter().rposition(|f| f.contains("GTX")).unwrap();
    assert_eq!(filas[tarjetas - 1], "");
    assert_eq!(filas[tarjetas + 3], "");
}

fn aviso(d: &mut Dashboard) -> String {
    pantalla(d, 150, 40)[0].clone()
}

#[test]
fn g_recorre_los_tres_niveles_y_avisa_cual_quedo() {
    let mut d = abrir([pc(NORMAL, NORMAL)]);
    for (texto, viga) in [
        ("Caracteres en bloques, para Windows 10", '▄'),
        ("Caracteres ASCII, los más simples", '-'),
        ("Caracteres completos", '━'),
    ] {
        apretar(&mut d, [Char('g')]);
        let filas = pantalla(&mut d, 150, 40);
        assert!(filas[0].ends_with(texto), "{}", filas[0]);
        assert!(filas[1].contains(viga), "{}", filas[1]);
    }
}

#[test]
fn g_anda_en_grande_en_la_lista_y_en_el_explorador() {
    for teclas in [&[Enter][..], &[Enter, Char('s')], &[Char('/'), Enter]] {
        let mut d = abrir([pc(NORMAL, NORMAL)]);
        apretar(&mut d, teclas.iter().copied().chain([Char('g')]));
        assert!(aviso(&mut d).contains("en bloques"), "{teclas:?}");
    }
}

#[test]
fn al_escribir_el_filtro_g_es_texto() {
    let mut d = abrir([pc(NORMAL, NORMAL)]);
    apretar(&mut d, [Char('/'), Char('g')]);
    let filas = pantalla(&mut d, 150, 40);
    assert!(filas[2].contains("/ g"), "{}", filas[2]);
    assert!(filas[1].contains('━'), "{}", filas[1]);
}

#[test]
fn con_la_ventana_tapada_o_el_menu_abierto_g_no_hace_nada() {
    let mut d = abrir([pc(NORMAL, NORMAL)]);
    dibujar(&mut d, 79, 23);
    apretar(&mut d, [Char('g')]);
    assert!(pantalla(&mut d, 150, 40)[1].contains('━'));

    apretar(&mut d, [Char('n'), Char('g'), Esc]);
    assert!(pantalla(&mut d, 150, 40)[1].contains('━'));
}

#[test]
fn g_anda_mientras_lee_los_sensores() {
    let mut d = dashboard_con_demoras([None]);
    d.avanzar(Instant::now()).unwrap();
    assert!(aviso(&mut d).contains('►'));
    apretar(&mut d, [Char('g'), Char('g')]);
    let cabecera = aviso(&mut d);
    assert!(cabecera.contains(">Tablero"), "{cabecera}");
    assert!(cabecera.contains("ASCII"), "{cabecera}");
}

#[test]
fn la_barra_nombra_a_g_si_hay_lugar() {
    let guion = || abrir([vec![gpu(NORMAL)].into_iter().chain(cpu(NORMAL)).collect()]);
    for (teclas, tamano) in [
        (&[][..], (190, 40)),
        // El tamaño con el que abre la consola de Windows 10.
        (&[], (120, 30)),
        (&[Enter], (180, 40)),
        (&[Char('/'), Enter], (180, 40)),
    ] {
        let (_, mut d) = ver(guion(), COMPLETO, teclas, tamano);
        let filas = pantalla(&mut d, tamano.0, tamano.1);
        let barra = filas.last().unwrap();
        assert!(barra.contains("g  caracteres"), "{tamano:?}: {barra}");
        assert!(barra.contains("q  salir"), "{tamano:?}: {barra}");
    }
}
