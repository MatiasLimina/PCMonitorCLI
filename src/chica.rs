//! El Tablero en una ventana chica: un Componente arriba y los demás en tiras. Si no entra ni
//! un panel, todos en una lista de un renglón.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Paragraph, Widget, Wrap};

use crate::colores::{CHAPA, CIEGO, FILA_ACTIVA, GRAFITO, TINTA_APOYO, TINTA_FRIA, familia};
use crate::lienzo::{aclarar_borde, ancho, pon, vigas};
use crate::lista;
use crate::marco::{self, Ayuda, titulo};
use crate::minimo::Minimo;
use crate::principales::{Contexto, Principales, Renglon};
use crate::tablero::Interior;
use crate::tarjetas::nombre_corto;
use crate::ventilador::Rotor;

/// Con este alto para la vista, el panel lleva aire.
const ALTO_COMODO: u16 = 22;
const PANEL_COMODO: u16 = 12;
const PANEL: u16 = 9;
/// El rótulo, la cifra más chica y los bordes.
const PANEL_MINIMO: u16 = 6;
/// Desde este alto para la vista, el panel no le cede renglones a las tiras.
const ALTO_NORMAL: u16 = 15;
/// Con menos ancho, la cifra y las filas no entran una al lado de la otra.
const ANCHO_APAISADO: u16 = 70;
/// Con menos, una tira es un nombre y una Lectura.
const ANCHO_CON_DATOS: u16 = 66;
/// Lo que ocupa el nombre de un Componente en su tira, en 80 columnas.
const NOMBRE: u16 = 20;
/// Lo menos que ocupa la columna de los rótulos, para que no baile al cambiar los datos.
const ROTULO: u16 = 23;
/// Lo que siguen al rótulo de un dato la Lectura, el cambio y la regla más corta.
const DESPUES_DEL_ROTULO: u16 = 23;
/// Lo que necesitan un número, un nombre corto y una Lectura.
const ANCHO_DE_LA_LECTURA: u16 = 16;

/// `arriba` es la posición de la tarjeta del panel, con lo que muestra. `None` si no hay
/// ninguna.
pub fn dibujar(
    buffer: &mut Buffer,
    zona: Rect,
    arriba: Option<(usize, Interior)>,
    contexto: Contexto,
    rotor: &mut Rotor,
) {
    let fria = Style::new().fg(TINTA_FRIA);
    let Some((tarjeta, interior)) = arriba else {
        let aviso = "No hay Componentes para el tablero. / muestra todos los Sensores";
        if zona.width > ancho(aviso) && zona.height > 1 {
            pon(buffer, zona.x + 1, zona.y + 1, aviso, fria);
        } else {
            let aviso = Paragraph::new(aviso).style(fria);
            aviso.wrap(Wrap { trim: true }).render(zona, buffer);
        }
        return;
    };
    // Al panel le tiene que quedar al menos una tira abajo.
    if zona.width < marco::ANCHO_DE_UN_PANEL || zona.height <= PANEL_MINIMO {
        tiras(buffer, zona, tarjeta, true, contexto);
        return;
    }
    let apaisado = zona.width >= ANCHO_APAISADO;
    let otros = contexto.tarjetas.cantidad() as u16 - 1;
    let alto = if !apaisado {
        // Con un renglón de aire entre el panel y las tiras.
        let libre = zona.height.saturating_sub(otros + 1);
        libre.clamp(PANEL_MINIMO, interior.alto_angosto())
    } else if zona.height >= ALTO_COMODO {
        PANEL_COMODO
    } else if zona.height >= ALTO_NORMAL {
        PANEL
    } else {
        let libre = zona.height.saturating_sub(otros);
        libre.clamp(PANEL_MINIMO, PANEL)
    };
    let panel = Rect {
        height: alto,
        ..zona
    };
    vigas(buffer, &[panel]);
    aclarar_borde(buffer, panel, TINTA_APOYO);
    let ficha = interior.principales.tarjeta;
    let numero = (tarjeta + 1).to_string();
    let nombre = nombre_corto(&ficha.nombre, panel.width - 7 - ancho(&numero));
    let texto = format!("{numero} {nombre}");
    titulo(buffer, panel, &texto, &[ficha.clase.nombre()], true);
    if apaisado {
        let adentro = Rect {
            x: panel.x + 3,
            y: panel.y + 1,
            width: panel.width - 6,
            height: panel.height - 2,
        };
        interior.dibujar_apaisado(buffer, adentro, rotor);
    } else {
        interior.dibujar_angosto(buffer, panel, rotor);
    }

    let abajo = Rect {
        y: panel.bottom(),
        height: zona.height - alto,
        ..zona
    };
    tiras(buffer, abajo, tarjeta, false, contexto);
}

/// Las de todos menos el de arriba, con uno o dos datos según el lugar. Si no entran, las más
/// cercanas a él y cuántas faltan a cada lado. Con `con_todos`, el de arriba no tiene panel y
/// va también, marcado.
fn tiras(buffer: &mut Buffer, mut area: Rect, arriba: usize, con_todos: bool, contexto: Contexto) {
    let otros: Vec<_> = (0..contexto.tarjetas.cantidad())
        .filter(|tarjeta| con_todos || *tarjeta != arriba)
        .collect();
    let (total, alto) = (otros.len(), usize::from(area.height));
    if alto == 0 {
        return;
    }
    // Sin panel es una lista de un renglón por Componente, salvo que sobre mucho alto.
    let alto_por_tira = if con_todos { 3 } else { 2 };
    let renglones = if total * alto_por_tira <= alto { 2 } else { 1 };
    // Con un solo renglón, es para el elegido.
    let solo_el_elegido = con_todos && alto == 1 && total > 1;
    let entran = match total <= alto {
        true => total,
        false if solo_el_elegido => 1,
        false => alto - 1,
    };
    // Un renglón de aire debajo del panel, si sobra.
    if entran == total && total * renglones < alto && !con_todos {
        area.y += 1;
    }
    // Antes que el de arriba hay tantos como su posición.
    let desde = lista::desde(Some(arriba), total, entran as u16);
    let visibles = &otros[desde..desde + entran];
    let lados = [("↑", desde), ("↓", total - desde - entran)];
    let faltan = |separacion: &str, despues: &str| {
        let lados = lados.iter().filter(|(_, cuantos)| *cuantos > 0);
        let textos: Vec<_> = lados
            .map(|(marca, cuantos)| format!("{marca}{separacion}{cuantos}{despues}"))
            .collect();
        textos.join(if despues.is_empty() { " " } else { "   " })
    };
    let apoyo = Style::new().fg(TINTA_APOYO);
    if solo_el_elegido {
        let nota = faltan("", "");
        if area.width > ANCHO_DE_LA_LECTURA + ancho(&nota) {
            let x = area.right() - ancho(&nota);
            pon(buffer, x, area.y, &nota, apoyo);
            area.width -= ancho(&nota) + 1;
        }
    }
    if area.width < ANCHO_CON_DATOS {
        minimas(buffer, area, visibles, arriba, renglones, contexto);
        if entran < total && !solo_el_elegido {
            let textos = [faltan(" ", " más"), faltan("", "")];
            let texto = textos.iter().find(|texto| ancho(texto) <= area.width);
            let y = area.y + entran as u16;
            pon(buffer, area.x, y, texto.map_or("…", |t| t), apoyo);
        }
        return;
    }

    let datos: Vec<_> = visibles
        .iter()
        .map(|tarjeta| {
            let principales = contexto.principales(*tarjeta);
            (*tarjeta, principales, datos(&principales, renglones))
        })
        .collect();
    // El número, como en las tarjetas, y el nombre.
    let digitos = contexto.tarjetas.cantidad().to_string().len();
    let x_del_nombre = area.x + 4 + digitos as u16;
    let x = x_del_nombre + NOMBRE + area.width.saturating_sub(marco::ANCHO_MINIMO) / 2;
    // Con poco ancho, el que cede es el nombre.
    let x = x.min(area.right() - 2 - ROTULO - DESPUES_DEL_ROTULO);
    let ancho_de_los_datos = area.right() - 2 - x;
    let rotulos = datos.iter().flat_map(|(_, _, renglones)| renglones);
    let rotulo = rotulos.map(|r| ancho(&r.rotulo) + 1).max().unwrap_or(0);
    let columna = rotulo.clamp(ROTULO, ancho_de_los_datos - DESPUES_DEL_ROTULO);

    let mut y = area.y;
    for (tarjeta, principales, datos) in &datos {
        let tira = Rect {
            x: area.x + 1,
            y,
            width: area.width - 2,
            height: 1,
        };
        buffer.set_style(tira, Style::new().bg(CHAPA));
        let fuerte = Style::new().fg(TINTA_FRIA).bold();
        let (marca, estilo) = marca(con_todos && *tarjeta == arriba);
        let numero = format!("{marca}{:<digitos$} ", tarjeta + 1);
        pon(buffer, tira.x, y, &numero, estilo);
        let nombre = nombre_corto(&principales.tarjeta.nombre, x - x_del_nombre - 1);
        pon(buffer, x_del_nombre, y, &nombre, fuerte);
        for (dato, y) in datos.iter().zip(y..) {
            let lugar = Rect::new(x, y, ancho_de_los_datos, 1);
            let color = dato.sensor.map_or(CIEGO, |s| familia(s.tipo).vivo);
            principales.fila(buffer, lugar, dato, columna, color);
        }
        y += renglones as u16;
    }
    if entran < total && !solo_el_elegido {
        pon(buffer, area.x + 2, y, &faltan(" ", " más"), apoyo);
    }
}

/// El nombre de cada Componente con su Lectura principal y, si van dos renglones, el dato que
/// sigue.
fn minimas(
    buffer: &mut Buffer,
    area: Rect,
    visibles: &[usize],
    arriba: usize,
    renglones: usize,
    contexto: Contexto,
) {
    let digitos = contexto.tarjetas.cantidad().to_string().len();
    for (tarjeta, fila) in visibles.iter().zip(area.rows().step_by(renglones)) {
        let principales = contexto.principales(*tarjeta);
        let elegido = *tarjeta == arriba;
        let fondo = if elegido { FILA_ACTIVA } else { CHAPA };
        buffer.set_style(fila, Style::new().bg(fondo));
        let (marca, estilo_de_la_marca) = marca(elegido);
        let datos = datos(&principales, renglones);
        let dato = datos.first();
        let minimo = Minimo {
            marca: format!("{marca}{:<digitos$} ", tarjeta + 1),
            estilo_de_la_marca,
            nombre: &principales.tarjeta.nombre,
            acortar: nombre_corto,
            corto: principales.tarjeta.clase.nombre(),
            estilo: Style::new().fg(TINTA_FRIA).bold(),
            sensor: dato.and_then(|dato| dato.sensor),
            motivo: dato.map_or("sin Lectura", |dato| dato.motivo),
        };
        minimo.dibujar(buffer, fila, contexto.acumulado);
        if let Some(dato) = datos.get(1) {
            let fila = Rect {
                y: fila.y + 1,
                ..fila
            };
            let segundo = Minimo {
                marca: " ".repeat(ancho(&minimo.marca).into()),
                estilo_de_la_marca: Style::new(),
                nombre: &dato.rotulo,
                corto: "",
                estilo: Style::new().fg(TINTA_APOYO),
                sensor: dato.sensor,
                motivo: dato.motivo,
                ..minimo
            };
            segundo.dibujar(buffer, fila, contexto.acumulado);
        }
    }
}

/// Lo que va antes del número, y con qué estilo.
fn marca(elegido: bool) -> (&'static str, Style) {
    if elegido {
        ("►", Style::new().fg(GRAFITO).bg(TINTA_APOYO).bold())
    } else {
        (" ", Style::new().fg(TINTA_FRIA).bg(GRAFITO).bold())
    }
}

/// Los primeros. Si va uno solo y no tiene Lectura, la Carga.
fn datos<'a>(principales: &Principales<'a>, cuantos: usize) -> Vec<Renglon<'a>> {
    let mut datos = principales.datos();
    if cuantos == 1 {
        datos = Vec::from_iter(principales.principal_o_carga());
    }
    let datos = datos.into_iter().take(cuantos);
    let renglones = datos.map(|dato| {
        let rotulo = dato.rotulo(principales.tarjeta.clase);
        dato.renglon(principales, rotulo)
    });
    renglones.collect()
}

/// Las teclas que ahora hacen algo.
pub fn ayudas(tarjetas: usize) -> Vec<Ayuda> {
    let numeros = marco::numeros(tarjetas);
    let (hay, varios) = (tarjetas > 0, tarjetas > 1);
    marco::ayudas(&[
        (varios, &numeros, "subir", 0),
        (varios, "↑↓", "otro", 0),
        (hay, "Enter", "agrandar", 0),
        (true, "/", "Sensores", 0),
        (true, "r", "Mín/Máx", 2),
        (true, "g", "caracteres", 3),
        (true, "q", "salir", 1),
        marco::AYUDA,
    ])
}
