//! Los instrumentos que acompañan a la cifra En grande, según la clase del Componente.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::caracteres::Nivel;
use crate::colores::{CIEGO, TINTA_APOYO, TINTA_FRIA, familia};
use crate::fuente::{ClaseDeComponente, Papel, Sensor};
use crate::grafico;
use crate::lienzo::{SIN_VALOR, Talla, acortar, ancho, cifras, pon, pon_a_la_derecha};
use crate::principales::{self, Dato, Principales, papeles, primero_vivo};
use crate::tarjetas::nombre_corto;
use crate::ventilador::{self, Rotor};

/// Con menos alto no entran dos: los seis renglones del ventilador más chico, cinco del
/// otro y los tres bordes.
pub const ALTO_MINIMO: u16 = 14;
/// Lo que mide el más grande de los ventiladores dibujados.
const DIAMETRO_MAXIMO: u16 = 22;
/// Más chico no parece un ventilador.
const DIAMETRO_MINIMO: u16 = 8;
/// Los datos del ventilador, al lado de las aspas: cuatro cifras y los extremos.
const DATOS_DEL_VENTILADOR: u16 = 19;
const BLOQUES_POR_FILA: u16 = 8;

pub struct Instrumento<'a> {
    titulo: String,
    /// La versión corta del título, para cuando no entra.
    titulo_corto: String,
    /// Por qué falta la Lectura, si falta.
    motivo: &'static str,
    dibujo: Dibujo<'a>,
    /// El dato que muestra, también si falta su Sensor.
    pub papel: Papel,
    /// Los Sensores que muestra.
    pub sensores: Vec<&'a Sensor>,
}

enum Dibujo<'a> {
    /// No hay nada para dibujar: queda el motivo.
    Hueco,
    Ventilador {
        sensor: &'a Sensor,
        lectura: f64,
        control: Option<&'a Sensor>,
    },
    Grafico(&'a Sensor),
    Memoria {
        usada: (&'a Sensor, f64),
        libre: (&'a Sensor, f64),
    },
    /// Los ventiladores de la placa: se dibuja uno.
    Ventiladores(Vec<Dato<'a>>),
    Filas(Vec<Dato<'a>>),
}

/// Los que van en ese orden, según la spec.
fn por_defecto(clase: ClaseDeComponente) -> &'static [Papel] {
    match clase {
        ClaseDeComponente::Gpu => &[Papel::Ventilador, Papel::Uso],
        ClaseDeComponente::Cpu => &[Papel::VentiladorDeCpu, Papel::Uso],
        ClaseDeComponente::PlacaMadre => &[Papel::Ventilador, Papel::Temperatura],
        ClaseDeComponente::Ram => &[Papel::MemoriaUsada],
        ClaseDeComponente::Disco => &[Papel::LecturaDeDisco, Papel::EscrituraDeDisco],
        ClaseDeComponente::Otro => &[],
    }
}

/// Los de un Componente. Si esta PC no tiene un dato, su lugar lo toma el siguiente con
/// papel. El que ya está en la cifra cede el suyo al principal, para no repetirlo.
pub fn elegir<'a>(
    principales: &Principales<'a>,
    en_la_cifra: Option<&Sensor>,
) -> Vec<Instrumento<'a>> {
    let clase = principales.tarjeta.clase;
    let propios = por_defecto(clase);
    let Some((principal, otros)) = papeles(clase).split_first() else {
        return vec![];
    };
    let resto = otros.iter().filter(|papel| !propios.contains(papel));
    let candidatos = propios.iter().chain(resto);
    let instrumentos = candidatos.filter_map(|papel| {
        if clase == ClaseDeComponente::PlacaMadre && propios.contains(papel) {
            return de_la_placa(principales, en_la_cifra, *papel);
        }
        let dato = principales.dato_o_visto(*papel);
        let dato = if dato.es(en_la_cifra) {
            principales.dato_o_visto(*principal)
        } else {
            dato
        };
        de_un_dato(principales, dato)
    });
    instrumentos.take(propios.len()).collect()
}

/// Los que se ven al entrar a un Componente, si ahora están. No dependen de lo elegido
/// para la cifra ni de que falte una Lectura, así no cambian de orden.
pub fn sensores_por_defecto<'a>(principales: &Principales<'a>) -> Vec<&'a Sensor> {
    let principal = principales.datos().first().and_then(|dato| dato.sensor);
    let instrumentos = elegir(principales, principal).into_iter();
    let en_los_instrumentos = instrumentos.flat_map(|i| i.sensores).filter(|sensor| {
        // Acompaña al ventilador: no es un dato aparte.
        !matches!(
            sensor.papel,
            Some(Papel::ControlDeVentilador | Papel::ControlDeVentiladorDeCpu)
        )
    });
    // En una PC sin el principal, el que está en su lugar.
    let en_la_cifra = principales.en_grande().and_then(|dato| dato.sensor);
    let todos = principal.into_iter().chain(en_los_instrumentos);
    let mut sensores: Vec<&Sensor> = vec![];
    for sensor in todos.chain(en_la_cifra) {
        if let Some(sensor) = principales.sensor(&sensor.id)
            && sensores.iter().all(|otro| otro.id != sensor.id)
        {
            sensores.push(sensor);
        }
    }
    sensores
}

/// El de un dato, o `None` si esta PC no lo tiene.
fn de_un_dato<'a>(principales: &Principales<'a>, dato: Dato<'a>) -> Option<Instrumento<'a>> {
    if !principales.existe(dato) {
        return None;
    }
    let corto = dato.rotulo(principales.tarjeta.clase);
    let mut sensores = Vec::from_iter(dato.sensor);
    let (titulo, dibujo) = match (dato.papel, dato.vivo()) {
        (papel @ (Papel::Ventilador | Papel::VentiladorDeCpu), vivo) => {
            let (titulo, control) = if papel == Papel::VentiladorDeCpu {
                let titulo = format!("{}, lo mide el Super I/O", dato.nombre());
                (titulo, Papel::ControlDeVentiladorDeCpu)
            } else {
                (corto.clone(), Papel::ControlDeVentilador)
            };
            let dibujo = vivo.map(|(sensor, lectura)| {
                let control = principales.dato(control).sensor;
                sensores.extend(control);
                Dibujo::Ventilador {
                    sensor,
                    lectura,
                    control,
                }
            });
            (titulo, dibujo)
        }
        (Papel::MemoriaUsada, vivo) if principales.tarjeta.clase == ClaseDeComponente::Ram => {
            let libre = principales.dato(Papel::MemoriaDisponible);
            sensores.extend(libre.sensor);
            let libre = libre.vivo();
            let dibujo = vivo
                .zip(libre)
                .map(|(usada, libre)| Dibujo::Memoria { usada, libre });
            ("Memoria ocupada y libre".into(), dibujo)
        }
        // Si perdió la Lectura, las anteriores siguen en el gráfico.
        _ => {
            let extremos = |s: &&Sensor| principales.acumulado.min_max(&s.id).is_some();
            let con_alguna = dato.sensor.filter(extremos);
            (corto.clone(), con_alguna.map(Dibujo::Grafico))
        }
    };
    Some(Instrumento {
        titulo,
        titulo_corto: corto,
        motivo: principales.motivo(dato.papel),
        papel: dato.papel,
        dibujo: dibujo.unwrap_or(Dibujo::Hueco),
        sensores,
    })
}

/// El que reúne todos los Sensores de la placa con ese papel. Si uno está en la cifra y es
/// un ventilador, su lugar lo toma el del CPU.
fn de_la_placa<'a>(
    principales: &Principales<'a>,
    en_la_cifra: Option<&Sensor>,
    papel: Papel,
) -> Option<Instrumento<'a>> {
    let datos = principales.datos_con(papel);
    let cambia = papel == Papel::Ventilador && datos.iter().any(|dato| dato.es(en_la_cifra));
    let del_cpu = principales.dato(Papel::VentiladorDeCpu);
    let datos: Vec<_> = Some(del_cpu)
        .filter(|dato| cambia && dato.sensor.is_some())
        .into_iter()
        .chain(datos.into_iter().filter(|dato| !dato.es(en_la_cifra)))
        .collect();
    let visto = principales.dato_o_visto(papel);
    let falta = principales.existe(visto) && !visto.es(en_la_cifra);
    if datos.is_empty() && !falta {
        return None;
    }
    let (titulo, dibujo) = if papel == Papel::Ventilador {
        ("Ventiladores", Dibujo::Ventiladores as fn(_) -> _)
    } else {
        ("Temperaturas", Dibujo::Filas as fn(_) -> _)
    };
    let hay = datos.iter().any(|dato| dato.vivo().is_some());
    let sensores = datos.iter().filter_map(|dato| dato.sensor).collect();
    Some(Instrumento {
        sensores,
        titulo: titulo.into(),
        titulo_corto: titulo.into(),
        motivo: principales.motivo(papel),
        papel,
        dibujo: if hay { dibujo(datos) } else { Dibujo::Hueco },
    })
}

/// Reparte la columna de los instrumentos, de al menos `ALTO_MINIMO`. Los vecinos comparten el borde.
pub fn lugares(columna: Rect, cuantos: usize) -> Vec<Rect> {
    if cuantos < 2 {
        return vec![columna; cuantos.min(1)];
    }
    // Sin los tres bordes.
    let total = columna.height - 3;
    let primero = redondear(f64::from(total) * 0.45).clamp(6, 13) + 2;
    let arriba = Rect {
        height: primero,
        ..columna
    };
    let abajo = Rect {
        y: columna.y + primero - 1,
        height: columna.height - primero + 1,
        ..columna
    };
    vec![arriba, abajo]
}

fn redondear(valor: f64) -> u16 {
    valor.round() as u16
}

impl Instrumento<'_> {
    /// El título que entra en la viga.
    pub fn titulo(&self, columnas: u16) -> &str {
        if ancho(&self.titulo) <= columnas {
            &self.titulo
        } else {
            &self.titulo_corto
        }
    }

    /// `lugar` incluye los bordes.
    pub fn dibujar(
        &self,
        buffer: &mut Buffer,
        lugar: Rect,
        principales: &Principales,
        rotor: &mut Rotor,
    ) {
        let margen = if lugar.width >= 45 { 2 } else { 1 };
        let area = Rect {
            x: lugar.x + 1 + margen,
            y: lugar.y + 1,
            width: lugar.width.saturating_sub(2 + 2 * margen),
            height: lugar.height.saturating_sub(2),
        };
        match &self.dibujo {
            Dibujo::Hueco => {
                let y = area.y + area.height / 2;
                let raya = Style::new().fg(TINTA_FRIA).bold();
                let x = pon(buffer, area.x, y, SIN_VALOR, raya) + 2;
                pon(buffer, x, y, self.motivo, Style::new().fg(CIEGO));
            }
            Dibujo::Ventilador {
                sensor,
                lectura,
                control,
            } => {
                un_ventilador(
                    buffer,
                    area,
                    principales,
                    (sensor, *lectura),
                    *control,
                    rotor,
                );
            }
            Dibujo::Grafico(sensor) => {
                grafico::dibujar(buffer, area, sensor, principales, self.motivo);
            }
            Dibujo::Memoria { usada, libre } => {
                memoria(buffer, area, principales, *usada, *libre);
            }
            Dibujo::Ventiladores(datos) => ventiladores(buffer, area, principales, datos, rotor),
            Dibujo::Filas(datos) => filas(buffer, area, principales, datos),
        }
    }
}

/// El diámetro más grande que deja `al_lado` columnas para los textos.
fn diametro(area: Rect, al_lado: u16) -> u16 {
    let entra = area.width.saturating_sub(al_lado + 2).min(area.height * 2);
    entra.min(DIAMETRO_MAXIMO) / 2 * 2
}

/// Las aspas, contra la izquierda. Devuelve el lugar que queda al lado.
fn aspas(
    buffer: &mut Buffer,
    area: Rect,
    diametro: u16,
    medido: (&Sensor, f64),
    rotor: &mut Rotor,
    nivel: Nivel,
) -> Rect {
    let y = area.y + (area.height - diametro / 2) / 2;
    rotor.dibujar(buffer, (area.x, y), diametro, medido, nivel);
    Rect {
        x: area.x + diametro + 2,
        width: area.width - diametro - 2,
        ..area
    }
}

/// Las aspas y, al lado, las RPM, el control y la regla con sus extremos.
fn un_ventilador(
    buffer: &mut Buffer,
    area: Rect,
    principales: &Principales,
    (sensor, lectura): (&Sensor, f64),
    control: Option<&Sensor>,
    rotor: &mut Rotor,
) {
    let diametro = diametro(area, DATOS_DEL_VENTILADOR);
    let al_lado = aspas(
        buffer,
        area,
        diametro,
        (sensor, lectura),
        rotor,
        principales.nivel,
    );
    let (x, columnas) = (al_lado.x, al_lado.width);
    // Con alto de sobra, un renglón de aire entre cada dato.
    let aire = u16::from(area.height >= 10);
    let alto = Talla::CHICA.alto() + 2 + 2 * aire + if control.is_some() { 1 + aire } else { 0 };
    let mut y = area.y + (area.height.saturating_sub(alto + aire)).div_ceil(2);

    let vivo = familia(sensor.tipo).vivo;
    let apoyo = Style::new().fg(TINTA_APOYO);
    let fuerte = Style::new().fg(TINTA_FRIA).bold();
    let numero = sensor.tipo.numero(lectura);
    if Talla::CHICA.ancho_de(&numero) <= columnas {
        cifras(buffer, x, y, &numero, Talla::CHICA, vivo, principales.nivel);
    } else {
        let valor = Style::new().fg(vivo).bold();
        pon(buffer, x, y + 1, &acortar(&numero, columnas), valor);
    }
    y += Talla::CHICA.alto() + aire;

    let unidad = pon(buffer, x, y, sensor.tipo.unidad(), apoyo) + 2;
    let (marca, cuanto) = principales.acumulado.cambio(sensor).unwrap_or_default();
    let estado = if ventilador::detenido(sensor, lectura) {
        "detenido".into()
    } else {
        format!("{marca} {cuanto}")
    };
    let lugar = al_lado.right().saturating_sub(unidad);
    pon(buffer, unidad, y, &acortar(&estado, lugar), fuerte);
    y += 1 + aire;

    if let Some(control) = control {
        let x = pon(buffer, x, y, "Control", apoyo) + 1;
        let valor = control.lectura.map_or(SIN_VALOR.into(), |lectura| {
            format!("{} {}", control.tipo.numero(lectura), control.tipo.unidad())
        });
        let lugar = al_lado.right().saturating_sub(x);
        let estilo = Style::new().fg(vivo).bold();
        pon(buffer, x, y, &acortar(&valor, lugar), estilo);
        y += 1 + aire;
    }

    let regla = Rect {
        y,
        height: 1,
        ..al_lado
    };
    principales::regla(
        buffer,
        regla,
        principales.acumulado,
        sensor,
        Some(lectura),
        vivo,
    );
    let Some(extremos) = principales.acumulado.min_max(&sensor.id) else {
        return;
    };
    let [min, max] = [extremos.min, extremos.max].map(|valor| sensor.tipo.numero(valor));
    let (min, max) = (format!("Mín {min}"), format!("Máx {max}"));
    if aire > 0 && ancho(&min) + ancho(&max) < columnas {
        let ciego = Style::new().fg(CIEGO);
        pon(buffer, x, y + 1, &min, ciego);
        pon_a_la_derecha(buffer, al_lado.right(), y + 1, &max, ciego);
        // Para que las aspas no digan que está detenido.
        if rotor.quieto() && !ventilador::detenido(sensor, lectura) && y + 2 < area.bottom() {
            pon(buffer, x, y + 2, &acortar("dibujo quieto", columnas), ciego);
        }
    }
}

/// Las aspas del primero que tiene Lectura y, al lado, todos.
fn ventiladores(
    buffer: &mut Buffer,
    area: Rect,
    principales: &Principales,
    datos: &[Dato],
    rotor: &mut Rotor,
) {
    let Some((_, sensor, lectura)) = primero_vivo(datos) else {
        return;
    };
    // El nombre y, al lado, cuatro cifras, "RPM" y el cambio, o por qué falta.
    let anchos = datos.iter().map(|dato| {
        let motivo = match dato.vivo() {
            Some(_) => 0,
            None => ancho(principales.motivo(dato.papel)) + 3,
        };
        ancho(dato.nombre()) + motivo.max(11)
    });
    let al_lado = anchos.max().unwrap_or(0);
    let diametro = diametro(area, al_lado.min(area.width - DIAMETRO_MINIMO - 2));
    let al_lado = aspas(
        buffer,
        area,
        diametro,
        (sensor, lectura),
        rotor,
        principales.nivel,
    );
    filas(buffer, al_lado, principales, datos);
}

/// Un renglón por Sensor. Si no entran todos, el último dice cuántos faltan.
fn filas(buffer: &mut Buffer, area: Rect, principales: &Principales, datos: &[Dato]) {
    let alto = usize::from(area.height);
    let entran = if datos.len() > alto {
        alto.saturating_sub(1)
    } else {
        datos.len()
    };
    // Con lugar de sobra, un renglón de por medio.
    let paso = if datos.len() * 2 < alto { 2 } else { 1 };
    let columna = datos.iter().map(|dato| ancho(dato.nombre())).max();
    let columna = columna.unwrap_or(0) + 1;
    let ocupan = if entran < datos.len() {
        alto
    } else {
        entran * paso
    };
    let mut y = area.y + ((alto - ocupan) / 2) as u16;
    let ciego = Style::new().fg(CIEGO);
    for dato in &datos[..entran] {
        let renglon = Rect {
            y,
            height: 1,
            ..area
        };
        let estado = match dato.vivo() {
            _ if !matches!(dato.papel, Papel::Ventilador | Papel::VentiladorDeCpu) => None,
            None => Some(format!("{SIN_VALOR} {}", principales.motivo(dato.papel))),
            Some((sensor, lectura)) => {
                ventilador::detenido(sensor, lectura).then(|| "detenido".into())
            }
        };
        if let Some(estado) = estado {
            // Un nombre muy largo deja lugar para el estado.
            let columna = columna.min(area.width.saturating_sub(8));
            let nombre = nombre_corto(dato.nombre(), columna.saturating_sub(1));
            pon(buffer, area.x, y, &nombre, Style::new().fg(TINTA_APOYO));
            let estado = acortar(&estado, area.width - columna);
            pon(buffer, area.x + columna, y, &estado, ciego);
        } else {
            let color = dato.sensor.map_or(CIEGO, |s| familia(s.tipo).vivo);
            // El número de cada ventilador está al final. La Lectura ocupa las otras once.
            let nombre = nombre_corto(dato.nombre(), area.width.saturating_sub(11));
            let fila = dato.renglon(principales, nombre);
            principales.fila(buffer, renglon, &fila, columna, color);
        }
        y += paso as u16;
    }
    if entran < datos.len() {
        let faltan = format!("y {} más", datos.len() - entran);
        pon(buffer, area.x, y, &faltan, ciego);
    }
}

/// Los GB ocupados y libres, en cifras y en bloques.
fn memoria(
    buffer: &mut Buffer,
    area: Rect,
    principales: &Principales,
    usada: (&Sensor, f64),
    libre: (&Sensor, f64),
) {
    let aire = u16::from(area.height >= 14);
    let y = area.y + aire;
    cifras_de_memoria(buffer, Rect { y, ..area }, principales, usada, libre);

    // Debajo de las cifras, y con un renglón al pie para la escala.
    let arriba = y + Talla::CHICA.alto() + 1 + aire;
    let alto = area.bottom().saturating_sub(arriba + 1);
    let ancho_de_bloque = (area.width + 1) / BLOQUES_POR_FILA - 1;
    let total = (usada.1 + libre.1).round().max(0.0) as u64;
    if alto == 0 || ancho_de_bloque == 0 || total == 0 {
        return;
    }
    let entran = u64::from(alto) * u64::from(BLOQUES_POR_FILA);
    let mut cada_uno = 1;
    while total.div_ceil(cada_uno) > entran {
        cada_uno *= 2;
    }
    let bloques = total.div_ceil(cada_uno) as u16;
    let filas = bloques.div_ceil(BLOQUES_POR_FILA);
    // Primero se separan; después, crecen.
    let separacion = u16::from(alto >= 2 * filas);
    let alto_de_bloque = ((alto - (filas - 1) * separacion) / filas).clamp(1, 4);
    let tonos = familia(usada.0.tipo);
    let ocupado = Style::new().fg(tonos.medio).bg(tonos.apagado);
    let vacio = Style::new().fg(tonos.riel).bg(tonos.pista);
    for bloque in 0..bloques {
        let x = area.x + bloque % BLOQUES_POR_FILA * (ancho_de_bloque + 1);
        let y = arriba + bloque / BLOQUES_POR_FILA * (alto_de_bloque + separacion);
        // Cuántas de sus columnas cubren esos GB. El último puede no estar entero.
        let cubren = |gigas: f64| {
            let parte = (gigas / cada_uno as f64 - f64::from(bloque)).clamp(0.0, 1.0);
            redondear(parte * f64::from(ancho_de_bloque))
        };
        let lleno = cubren(usada.1);
        let libre = usize::from(cubren(total as f64).saturating_sub(lleno));
        for y in y..y + alto_de_bloque {
            let x = pon(buffer, x, y, &"▓".repeat(lleno.into()), ocupado);
            pon(buffer, x, y, &"░".repeat(libre), vacio);
        }
    }
    let y = (arriba + filas * (alto_de_bloque + separacion)).min(area.bottom() - 1);
    let escala = format!("Cada bloque es {cada_uno} GB de {total}");
    let escala = acortar(&escala, area.width);
    pon(buffer, area.x, y, &escala, Style::new().fg(CIEGO));
}

/// Lo ocupado y lo libre, en cifras. Si no entran las dos, lo libre va en texto.
fn cifras_de_memoria(
    buffer: &mut Buffer,
    area: Rect,
    principales: &Principales,
    usada: (&Sensor, f64),
    libre: (&Sensor, f64),
) {
    let talla = Talla::CHICA;
    let tonos = familia(usada.0.tipo);
    let apoyo = Style::new().fg(TINTA_APOYO);
    let ciego = Style::new().fg(CIEGO);
    let fuerte = Style::new().fg(TINTA_FRIA).bold();
    let reservado = |(sensor, lectura): (&Sensor, f64)| {
        // El número, el cambio y lo que lo separa del siguiente.
        principales.ancho_reservado(sensor, lectura, talla) + 3
    };
    let numero = |(sensor, lectura): (&Sensor, f64)| sensor.tipo.numero(lectura);
    let marca =
        |(sensor, _): (&Sensor, f64)| principales.acumulado.cambio(sensor).map_or("", |c| c.0);
    let columna = |ancho: u16| area.x + ancho;
    let mitad = area.width.div_ceil(2);
    let en_cifras = |buffer: &mut Buffer, x, rotulo, dato, color| {
        let fin = pon(buffer, x, area.y, rotulo, apoyo);
        pon(buffer, fin + 1, area.y, "GB", ciego);
        let fin = cifras(
            buffer,
            x,
            area.y + 1,
            &numero(dato),
            talla,
            color,
            principales.nivel,
        );
        pon(buffer, fin + 1, area.y + 3, marca(dato), fuerte);
    };
    if reservado(usada) <= mitad && reservado(libre) <= area.width - mitad + 1 {
        en_cifras(buffer, area.x, "Ocupados", usada, tonos.vivo);
        en_cifras(buffer, columna(mitad), "Libres", libre, tonos.medio);
        return;
    }
    let texto = format!("{} GB", numero(libre));
    if reservado(usada) + ancho(&texto) <= area.width {
        en_cifras(buffer, area.x, "Ocupados", usada, tonos.vivo);
        let x = columna(reservado(usada));
        pon(buffer, x, area.y, "Libres", apoyo);
        let estilo = Style::new().fg(tonos.medio).bold();
        pon(buffer, x, area.y + 2, &texto, estilo);
        return;
    }
    for (y, rotulo, dato) in [(area.y, "Ocupados", usada), (area.y + 1, "Libres", libre)] {
        let texto = acortar(&format!("{rotulo} {} GB", numero(dato)), area.width);
        pon(buffer, area.x, y, &texto, apoyo);
    }
}
