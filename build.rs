//! Pone el ícono adentro de `pcmonitor.exe`. Arma el archivo de recursos que entiende
//! el enlazador de Windows, sin otra crate ni el compilador de recursos del SDK.

use std::path::Path;
use std::{env, fs};

const ICONO: &str = "icono/pcmonitor.ico";
/// Los tipos de recurso de Windows: cada imagen, y el índice que las junta.
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;

fn main() {
    println!("cargo:rerun-if-changed={ICONO}");
    let ico = fs::read(ICONO).expect("falta el ícono");
    let salida = Path::new(&env::var_os("OUT_DIR").unwrap()).join("icono.res");
    fs::write(&salida, recursos(&ico)).expect("no se pudo escribir el ícono");
    println!("cargo:rustc-link-arg-bins={}", salida.display());
}

fn recursos(ico: &[u8]) -> Vec<u8> {
    // Todo `.res` empieza con un recurso vacío.
    let mut res = Vec::new();
    agregar(&mut res, 0, 0, &[]);

    // El índice de un `.ico` y el de un ejecutable son iguales, salvo que en el
    // ejecutable cada entrada termina en el número de la imagen y no en su posición.
    let cantidad = u16::from_le_bytes([ico[4], ico[5]]);
    let mut indice = ico[..6].to_vec();
    for (numero, entrada) in (1..=cantidad).zip(ico[6..].as_chunks::<16>().0) {
        let campo = |desde| {
            let bytes: [u8; 4] = entrada[desde..desde + 4].try_into().unwrap();
            u32::from_le_bytes(bytes) as usize
        };
        let (largo, posicion) = (campo(8), campo(12));
        agregar(&mut res, RT_ICON, numero, &ico[posicion..posicion + largo]);
        indice.extend(&entrada[..12]);
        indice.extend(numero.to_le_bytes());
    }
    agregar(&mut res, RT_GROUP_ICON, 1, &indice);
    res
}

/// Un recurso con su encabezado (`RESOURCEHEADER`), sin idioma.
fn agregar(res: &mut Vec<u8>, tipo: u16, nombre: u16, datos: &[u8]) {
    const LARGO_DEL_ENCABEZADO: u32 = 32;
    res.extend((datos.len() as u32).to_le_bytes());
    res.extend(LARGO_DEL_ENCABEZADO.to_le_bytes());
    for id in [tipo, nombre] {
        // 0xFFFF avisa que sigue un número y no un texto.
        res.extend([0xFF, 0xFF]);
        res.extend(id.to_le_bytes());
    }
    // Versión, opciones, idioma y características.
    res.extend([0; 16]);
    res.extend(datos);
    res.resize(res.len().next_multiple_of(4), 0);
}
