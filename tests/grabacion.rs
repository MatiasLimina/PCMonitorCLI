//! La grabación de `tests/grabaciones/` es pública: no puede tener datos personales.
//! Estos tests no usan la limpieza de `examples/grabar_lhm.rs`, para notar si falla.

use serde::Deserialize;

const GRABACION: &str = include_str!("grabaciones/pc-de-referencia.jsonl");

/// Los Componentes que el dev revisó antes de subir la grabación. Uno que no esté
/// acá puede llevar el nombre de una red o un número de serie.
const REVISADOS: [(&str, &str); 11] = [
    ("/motherboard", "Gigabyte B550M AORUS ELITE"),
    ("/lpc/it8688e/0", "ITE IT8688E"),
    ("/amdcpu/0", "AMD Ryzen 7 3700X"),
    ("/vram", "Virtual Memory"),
    ("/ram", "Total Memory"),
    ("/memory/dimm/2", "Corsair - CMW16GX4M2C3200C16 (#2)"),
    ("/memory/dimm/3", "Corsair - CMW16GX4M2C3200C16 (#3)"),
    ("/gpu-nvidia/0", "NVIDIA GeForce GTX 1660 SUPER"),
    ("/hdd/0", "ST1000DM010-2EP102"),
    ("/ssd/1", "GIGABYTE GP-GSTFS31120GNTD"),
    ("/ssd/2", "KINGSTON SA400S37960G "),
];

/// Los demás Sensores de un disco cuentan cuánto lo usó su dueño.
const DE_DISCO: [&str; 7] = [
    "Temperature",
    "Total Space",
    "Read Activity",
    "Write Activity",
    "Total Activity",
    "Read Rate",
    "Write Rate",
];

// Un campo que no esté acá, como un número de serie, tampoco se acepta.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Respuesta {
    componentes: Vec<Componente>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Componente {
    identificador: String,
    nombre: String,
    sensores: Vec<Sensor>,
    subcomponentes: Vec<Componente>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sensor {
    identificador: String,
    nombre: String,
    tipo: String,
    #[serde(rename = "valor")]
    _valor: Option<f64>,
}

/// Lo que no se puede publicar de una grabación. `maquina` es el nombre de esta PC:
/// el de la PC grabada no puede estar en el repo, así que en otra lo cuidan `REVISADOS`
/// y la grabadora, que no deja una limpia que lo tenga.
fn datos_personales(grabacion: &str, maquina: &str) -> Vec<String> {
    let mut hallazgos = Vec::new();
    if grabacion.to_lowercase().contains(&maquina.to_lowercase()) {
        hallazgos.push("el nombre de la máquina".into());
    }
    for linea in grabacion.lines() {
        match serde_json::from_str::<Respuesta>(linea) {
            Ok(respuesta) => revisar(&respuesta.componentes, &mut hallazgos),
            Err(error) => hallazgos.push(error.to_string()),
        }
    }
    hallazgos
}

fn revisar(componentes: &[Componente], hallazgos: &mut Vec<String>) {
    for componente in componentes {
        let propio = (
            componente.identificador.as_str(),
            componente.nombre.as_str(),
        );
        if !REVISADOS.contains(&propio) {
            hallazgos.push(format!("un Componente sin revisar: {propio:?}"));
        }
        let es_disco = ["/hdd/", "/ssd/", "/nvme/"]
            .iter()
            .any(|disco| componente.identificador.starts_with(disco));
        for sensor in &componente.sensores {
            if es_disco && !DE_DISCO.contains(&sensor.nombre.as_str()) {
                hallazgos.push(format!("el uso de un disco: {}", sensor.nombre));
            }
            let textos = [&sensor.identificador, &sensor.nombre, &sensor.tipo];
            // El identificador empieza con el del Componente, que ya se revisó.
            let resto = sensor
                .identificador
                .strip_prefix(&componente.identificador)
                .unwrap_or(&sensor.identificador);
            if [resto, &sensor.nombre, &sensor.tipo]
                .iter()
                .any(|texto| parece_un_numero_de_serie(texto))
            {
                hallazgos.push(format!("un Sensor con un dato que identifica: {textos:?}"));
            }
        }
        revisar(&componente.subcomponentes, hallazgos);
    }
}

/// También reconoce una MAC, una IP y un GUID: todos son palabras largas con números.
/// Las de los Sensores de LHM, como `tRFC1` o `(SVI2`, son más cortas.
fn parece_un_numero_de_serie(texto: &str) -> bool {
    texto
        .split([' ', '/'])
        .any(|palabra| palabra.len() >= 6 && palabra.contains(|c: char| c.is_ascii_digit()))
}

#[test]
fn la_grabacion_no_tiene_datos_personales() {
    let maquina = std::env::var("COMPUTERNAME").unwrap();

    assert_eq!(datos_personales(GRABACION, &maquina), [""; 0]);
}

#[test]
fn la_revision_encuentra_cada_dato_personal() {
    let sensor = r#""identificador":"/ram/data/0","nombre":"Memory Used","tipo":"Data","valor":1"#;
    let ram = format!(
        r#"{{"componentes":[{{"identificador":"/ram","nombre":"Total Memory","sensores":[{{{sensor}}}],"subcomponentes":[]}}]}}"#
    );
    assert_eq!(datos_personales(&ram, "MI-PC"), [""; 0]);

    let disco = ram
        .replace(
            r#""/ram","nombre":"Total Memory""#,
            r#""/hdd/0","nombre":"ST1000DM010-2EP102""#,
        )
        .replace("/ram/data/0", "/hdd/0/data/0");
    assert_eq!(
        datos_personales(&disco, "MI-PC"),
        ["el uso de un disco: Memory Used"]
    );

    let casos = [
        ("la máquina", "Memory Used", "Memory de mi-pc"),
        ("una serie", "Memory Used", "Memory 50026B7782A1"),
        ("una MAC", "Memory Used", "00:1A:2B:3C:4D:5E"),
        ("una IP", "Memory Used", "192.168.0.10"),
        ("un GUID", "/ram/data/0", "/ram/%7B0A1B2C3D-0000%7D/data/0"),
        ("una red", r#""/ram","#, r#""/nic/%7B0A%7D","#),
        ("otro Componente", "Total Memory", "Mi VPN"),
        ("otro campo", r#""valor":1"#, r#""valor":1,"serie":"X""#),
    ];
    for (caso, original, personal) in casos {
        let grabacion = ram.replacen(original, personal, 1);
        assert_ne!(grabacion, ram, "{caso}");
        assert!(!datos_personales(&grabacion, "MI-PC").is_empty(), "{caso}");
    }
}
