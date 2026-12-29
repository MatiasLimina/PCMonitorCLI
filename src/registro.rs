//! El guardado de verdad: un texto en el registro de Windows del usuario actual. No es un
//! archivo porque la app corre como administrador, y otro programa podría redirigir esa
//! escritura a otra carpeta.

use std::ptr::{null, null_mut};

use windows_registry::{CURRENT_USER, Key};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows_sys::Win32::System::Registry::{
    KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_OPEN_LINK, REG_SZ, REG_VALUE_TYPE, RegCreateKeyExW,
    RegOpenKeyExW, RegQueryValueExW,
};

use crate::guardado::{ErrorAlGuardar, ErrorAlLeer, Guardado, TAMANO_MAXIMO};

const CLAVE: &str = r"Software\PCMonitorCLI";
const VALOR: &str = "Acomodo";
/// Lo tienen solo las claves que son un enlace a otra.
const DESTINO_DE_ENLACE: &str = "SymbolicLinkValue";
/// Cada carácter ocupa dos bytes, y el texto termina en uno nulo.
const NULO: usize = 2;

pub struct RegistroDeWindows {
    clave: String,
}

impl Default for RegistroDeWindows {
    fn default() -> Self {
        Self::con_clave(CLAVE)
    }
}

impl RegistroDeWindows {
    /// `clave` cuelga de la del usuario actual.
    pub fn con_clave(clave: impl Into<String>) -> Self {
        Self {
            clave: clave.into(),
        }
    }

    /// Abre la clave propia, sin seguirla si es un enlace: aunque la cambien justo después
    /// de revisarla, nada se lee ni se escribe en otra parte.
    fn abrir(&self, crear: bool) -> Result<Key, WIN32_ERROR> {
        let ruta = con_nulo(&self.clave);
        let raiz = CURRENT_USER.as_raw();
        let mut clave = null_mut();
        // SAFETY: `ruta` termina en nulo y, como `clave`, vive durante la llamada. Los
        // punteros nulos son opcionales.
        let resultado = unsafe {
            if crear {
                RegCreateKeyExW(
                    raiz,
                    ruta.as_ptr(),
                    0,
                    null(),
                    REG_OPTION_OPEN_LINK,
                    KEY_QUERY_VALUE | KEY_SET_VALUE,
                    null(),
                    &raw mut clave,
                    null_mut(),
                )
            } else {
                RegOpenKeyExW(
                    raiz,
                    ruta.as_ptr(),
                    REG_OPTION_OPEN_LINK,
                    KEY_QUERY_VALUE,
                    &raw mut clave,
                )
            }
        };
        if resultado != ERROR_SUCCESS {
            return Err(resultado);
        }
        // SAFETY: se acaba de abrir y nadie más la cierra.
        Ok(unsafe { Key::from_raw(clave) })
    }
}

fn con_nulo(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain([0]).collect()
}

/// Llena `datos` con ese valor. Si es `None`, solo dice el tipo y cuántos bytes ocupa.
fn consultar(
    clave: &Key,
    nombre: &str,
    datos: Option<&mut [u8]>,
) -> Result<(REG_VALUE_TYPE, usize), WIN32_ERROR> {
    let nombre = con_nulo(nombre);
    let mut tipo = 0;
    // Nunca pasa de `TAMANO_MAXIMO`, así que entra.
    let mut largo = datos.as_ref().map_or(0, |datos| datos.len()) as u32;
    // SAFETY: `nombre` termina en nulo, `largo` es lo que entra en `datos` y todo vive
    // durante la llamada.
    let resultado = unsafe {
        RegQueryValueExW(
            clave.as_raw(),
            nombre.as_ptr(),
            null(),
            &raw mut tipo,
            datos.map_or(null_mut(), <[u8]>::as_mut_ptr),
            &raw mut largo,
        )
    };
    match resultado {
        ERROR_SUCCESS => Ok((tipo, largo as usize)),
        error => Err(error),
    }
}

/// Si no se puede saber, que sí.
fn es_un_enlace(clave: &Key) -> bool {
    consultar(clave, DESTINO_DE_ENLACE, None) != Err(ERROR_FILE_NOT_FOUND)
}

/// `None` si no es UTF-16 válido.
fn texto(datos: &[u8]) -> Option<String> {
    let (pares, []) = datos.as_chunks::<2>() else {
        return None;
    };
    let caracteres: Vec<_> = pares.iter().map(|par| u16::from_le_bytes(*par)).collect();
    // El nulo del final es de Windows, no del texto.
    let texto = caracteres.strip_suffix(&[0]).unwrap_or(&caracteres);
    String::from_utf16(texto).ok()
}

impl Guardado for RegistroDeWindows {
    fn leer(&mut self) -> Result<Option<String>, ErrorAlLeer> {
        let clave = match self.abrir(false) {
            Ok(clave) => clave,
            Err(ERROR_FILE_NOT_FOUND) => return Ok(None),
            Err(_) => return Err(ErrorAlLeer::Inaccesible),
        };
        if es_un_enlace(&clave) {
            return Err(ErrorAlLeer::Inaccesible);
        }
        let (tipo, largo) = match consultar(&clave, VALOR, None) {
            Ok(encontrado) => encontrado,
            Err(ERROR_FILE_NOT_FOUND) => return Ok(None),
            Err(_) => return Err(ErrorAlLeer::Inaccesible),
        };
        if tipo != REG_SZ || largo > TAMANO_MAXIMO + NULO {
            return Err(ErrorAlLeer::Danado);
        }
        let mut datos = vec![0; largo];
        // Si justo creció, no entra y es un error.
        let (tipo, largo) =
            consultar(&clave, VALOR, Some(&mut datos)).map_err(|_| ErrorAlLeer::Inaccesible)?;
        datos.truncate(largo);
        if tipo != REG_SZ {
            return Err(ErrorAlLeer::Danado);
        }
        texto(&datos).map(Some).ok_or(ErrorAlLeer::Danado)
    }

    fn guardar(&mut self, texto: &str) -> Result<(), ErrorAlGuardar> {
        let clave = self.abrir(true).map_err(|_| ErrorAlGuardar)?;
        if es_un_enlace(&clave) {
            return Err(ErrorAlGuardar);
        }
        clave.set_string(VALOR, texto).map_err(|_| ErrorAlGuardar)
    }
}
