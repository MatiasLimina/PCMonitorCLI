//! El guardado en el registro de Windows, con claves de prueba que se borran al terminar.

use std::ptr::{null, null_mut};

use pcmonitor::guardado::{ErrorAlGuardar, ErrorAlLeer, Guardado};
use pcmonitor::registro::RegistroDeWindows;
use windows_registry::{CURRENT_USER, Key, Type, USERS};
use windows_sys::Win32::System::Registry::{
    HKEY, KEY_ALL_ACCESS, REG_LINK, REG_OPTION_CREATE_LINK, REG_OPTION_OPEN_LINK, RegCloseKey,
    RegCreateKeyExW, RegOpenKeyExW,
};

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtDeleteKey(clave: HKEY) -> i32;
}

/// El permiso para borrar una clave. `windows-sys` lo trae con otra parte que no hace falta.
const DELETE: u32 = 0x0001_0000;

/// Una clave que no existe todavía. Se borra también si el test falla.
struct ClaveDePrueba(String);

impl ClaveDePrueba {
    fn new(nombre: &str) -> Self {
        let proceso = std::process::id();
        Self(format!(r"Software\PCMonitorCLI-prueba-{proceso}-{nombre}"))
    }

    fn guardado(&self) -> RegistroDeWindows {
        RegistroDeWindows::con_clave(&self.0)
    }

    fn crear(&self) -> Key {
        CURRENT_USER.create(&self.0).unwrap()
    }
}

impl Drop for ClaveDePrueba {
    fn drop(&mut self) {
        let mut clave = null_mut();
        // `RegDeleteKeyW` sigue los enlaces. Así se borra la clave y no su destino.
        // SAFETY: el texto termina en nulo, y `clave` se abre y se cierra acá.
        unsafe {
            let abierta = RegOpenKeyExW(
                CURRENT_USER.as_raw(),
                con_nulo(&self.0).as_ptr(),
                REG_OPTION_OPEN_LINK,
                DELETE,
                &raw mut clave,
            );
            if abierta == 0 {
                NtDeleteKey(clave);
                RegCloseKey(clave);
            }
        }
    }
}

fn con_nulo(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain([0]).collect()
}

#[test]
fn ida_y_vuelta() {
    let clave = ClaveDePrueba::new("ida-y-vuelta");
    assert_eq!(clave.guardado().leer(), Ok(None));
    for texto in [r#"{"sensor":"Núcleo → 日本 🌡"}"#, "", "más corto"] {
        clave.guardado().guardar(texto).unwrap();
        assert_eq!(clave.guardado().leer(), Ok(Some(texto.into())));
    }
    let ruta = clave.0.clone();
    drop(clave);
    assert!(CURRENT_USER.open(ruta).is_err(), "la clave quedó");
}

#[test]
fn una_clave_sin_el_valor_es_como_si_no_hubiera_nada() {
    let clave = ClaveDePrueba::new("sin-valor");
    clave.crear();
    assert_eq!(clave.guardado().leer(), Ok(None));
}

#[test]
fn lo_que_no_es_texto_o_es_muy_grande_esta_danado() {
    let clave = ClaveDePrueba::new("danado");
    let abierta = clave.crear();
    let leer = || clave.guardado().leer();

    let justo = "x".repeat(32 * 1024);
    abierta.set_string("Acomodo", &justo).unwrap();
    assert_eq!(leer(), Ok(Some(justo.clone())));
    abierta.set_string("Acomodo", justo + "x").unwrap();
    assert_eq!(leer(), Err(ErrorAlLeer::Danado));

    abierta.set_u32("Acomodo", 1).unwrap();
    assert_eq!(leer(), Err(ErrorAlLeer::Danado));
    abierta.set_expand_string("Acomodo", "%PATH%").unwrap();
    assert_eq!(leer(), Err(ErrorAlLeer::Danado));
    // Medio par sustituto: no es UTF-16 válido.
    let medio = [0x00, 0xd8, 0, 0];
    abierta.set_bytes("Acomodo", Type::String, &medio).unwrap();
    assert_eq!(leer(), Err(ErrorAlLeer::Danado));
}

/// Convierte la clave en un enlace a otra del mismo usuario.
fn enlazar(clave: &ClaveDePrueba, destino: &ClaveDePrueba) {
    let mut enlace = null_mut();
    // SAFETY: el texto termina en nulo y todo vive durante la llamada.
    let resultado = unsafe {
        RegCreateKeyExW(
            CURRENT_USER.as_raw(),
            con_nulo(&clave.0).as_ptr(),
            0,
            null(),
            REG_OPTION_CREATE_LINK,
            KEY_ALL_ACCESS,
            null(),
            &raw mut enlace,
            null_mut(),
        )
    };
    assert_eq!(resultado, 0);
    // SAFETY: se acaba de abrir y nadie más la cierra.
    let enlace = unsafe { Key::from_raw(enlace) };
    // La única clave de usuario que tiene la de destino es la del actual.
    let mut usuarios = USERS.keys().unwrap();
    let usuario = usuarios
        .find(|usuario| USERS.open(format!(r"{usuario}\{}", destino.0)).is_ok())
        .unwrap();
    let ruta = format!(r"\REGISTRY\USER\{usuario}\{}", destino.0);
    let ruta: Vec<u8> = ruta.encode_utf16().flat_map(u16::to_le_bytes).collect();
    enlace
        .set_bytes("SymbolicLinkValue", Type::from(REG_LINK), &ruta)
        .unwrap();
}

#[test]
fn no_sigue_una_clave_que_es_un_enlace() {
    let destino = ClaveDePrueba::new("destino");
    destino.crear().set_string("Acomodo", "ajeno").unwrap();
    let clave = ClaveDePrueba::new("enlace");
    enlazar(&clave, &destino);
    // El enlace anda: siguiéndolo se llega al destino.
    let siguiendo = CURRENT_USER.open(&clave.0).unwrap();
    assert_eq!(siguiendo.get_string("Acomodo").unwrap(), "ajeno");

    let mut guardado = clave.guardado();
    assert_eq!(guardado.leer(), Err(ErrorAlLeer::Inaccesible));
    assert_eq!(guardado.guardar("propio"), Err(ErrorAlGuardar));
    assert_eq!(destino.guardado().leer(), Ok(Some("ajeno".into())));

    // Un enlace que quedara sin su destino tampoco se abriría siguiéndolo: se mira así.
    let nombre = clave.0.strip_prefix(r"Software\").unwrap().to_string();
    drop(clave);
    let software = CURRENT_USER.open("Software").unwrap();
    assert!(software.keys().unwrap().all(|otra| otra != nombre));
}
