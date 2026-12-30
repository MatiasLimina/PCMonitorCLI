//! Lo que la app recuerda de una vez a la otra: el Acomodo y el nivel de caracteres. Cualquier
//! programa del usuario puede cambiarlo, así que al leerlo se valida entero.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::acomodo::ANCHOS;
use crate::caracteres::Nivel;

/// Una versión posterior la sube solo si esta no puede leer lo que guarda.
const VERSION: u32 = 1;
/// En bytes, contando dos por carácter, como lo guarda Windows.
pub const TAMANO_MAXIMO: usize = 64 * 1024;
const PANELES_MAXIMOS: usize = 64;
const FIJADOS_MAXIMOS: usize = 256;
const CIFRAS_MAXIMAS: usize = 64;
const LARGO_DE_ID: usize = 256;

/// Dónde se guarda. No interpreta el texto.
pub trait Guardado {
    /// `None` si todavía no se guardó nada.
    fn leer(&mut self) -> Result<Option<String>, ErrorAlLeer>;
    fn guardar(&mut self, texto: &str) -> Result<(), ErrorAlGuardar>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorAlLeer {
    /// Se pudo leer, pero no sirve: el próximo cambio lo reemplaza.
    Danado,
    /// Puede que sirva: no hay que pisarlo.
    Inaccesible,
    /// Lo escribió una versión posterior de la app: tampoco hay que pisarlo.
    MasNuevo,
}

impl ErrorAlLeer {
    fn aviso(self) -> &'static str {
        match self {
            Self::Danado => "El acomodo guardado está dañado: abre el inicial",
            Self::Inaccesible => "No se pudo leer el acomodo guardado: no se guardan cambios",
            Self::MasNuevo => "El acomodo es de una versión más nueva: no se guardan cambios",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ErrorAlGuardar;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct PanelGuardado {
    /// La clave de su tarjeta.
    pub componente: String,
    pub columnas: u16,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SensorGuardado {
    /// La clave de la tarjeta donde va.
    pub componente: String,
    pub sensor: String,
}

/// Un Acomodo que no depende de qué Componentes hay ahora. Al leer, los campos que no se
/// conocen se ignoran.
#[derive(Serialize, Deserialize)]
pub(crate) struct AcomodoGuardado {
    version: u32,
    pub paneles: Vec<PanelGuardado>,
    pub fijados: Vec<SensorGuardado>,
    /// El Sensor de la cifra de cada Componente, si no es el de por defecto. Los primeros
    /// guardados no lo tienen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cifras: Vec<SensorGuardado>,
    /// No es parte del Acomodo. Los primeros guardados no lo tienen.
    #[serde(default)]
    pub nivel: Nivel,
    /// Si es el inicial y el usuario nunca lo cambió: al abrir se arma de nuevo. Los paneles
    /// van igual, para las versiones que no conocen este campo.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inicial: bool,
}

#[derive(Deserialize)]
struct SoloLaVersion {
    version: u32,
}

impl AcomodoGuardado {
    pub fn new(
        paneles: Vec<PanelGuardado>,
        fijados: Vec<SensorGuardado>,
        cifras: Vec<SensorGuardado>,
        nivel: Nivel,
    ) -> Self {
        Self {
            version: VERSION,
            paneles,
            fijados,
            cifras,
            nivel,
            inicial: false,
        }
    }

    fn de_texto(texto: &str) -> Result<Self, ErrorAlLeer> {
        if !entra(texto) {
            return Err(ErrorAlLeer::Danado);
        }
        // Primero sola: el resto puede haber cambiado.
        let SoloLaVersion { version } =
            serde_json::from_str(texto).map_err(|_| ErrorAlLeer::Danado)?;
        if version > VERSION {
            return Err(ErrorAlLeer::MasNuevo);
        }
        let acomodo: Self = serde_json::from_str(texto).map_err(|_| ErrorAlLeer::Danado)?;
        if acomodo.es_valido() {
            Ok(acomodo)
        } else {
            Err(ErrorAlLeer::Danado)
        }
    }

    /// Con las mismas reglas que al leer: lo que no se va a poder abrir no se guarda.
    fn a_texto(&self) -> Result<String, ErrorAlGuardar> {
        if !self.es_valido() {
            return Err(ErrorAlGuardar);
        }
        let texto = serde_json::to_string(self).map_err(|_| ErrorAlGuardar)?;
        entra(&texto).then_some(texto).ok_or(ErrorAlGuardar)
    }

    fn es_valido(&self) -> bool {
        let Self {
            version,
            paneles,
            fijados,
            cifras,
            // Uno que no existe no se llega a leer.
            nivel: _,
            inicial: _,
        } = self;
        let mut componentes = HashSet::new();
        let mut sensores = HashSet::new();
        let mut con_cifra = HashSet::new();
        *version == VERSION
            && paneles.len() <= PANELES_MAXIMOS
            && fijados.len() <= FIJADOS_MAXIMOS
            && cifras.len() <= CIFRAS_MAXIMAS
            && paneles.iter().all(|panel| {
                es_id(&panel.componente)
                    && ANCHOS.contains(&panel.columnas)
                    && componentes.insert(&panel.componente)
            })
            && fijados.iter().all(|fijado| {
                es_id(&fijado.componente)
                    && es_id(&fijado.sensor)
                    && sensores.insert(&fijado.sensor)
            })
            && cifras.iter().all(|cifra| {
                es_id(&cifra.componente)
                    && es_id(&cifra.sensor)
                    && con_cifra.insert(&cifra.componente)
            })
    }
}

fn entra(texto: &str) -> bool {
    texto.encode_utf16().count() * 2 <= TAMANO_MAXIMO
}

fn es_id(texto: &str) -> bool {
    let largo = texto.chars().count();
    (1..=LARGO_DE_ID).contains(&largo) && !texto.contains(char::is_control)
}

/// Lee al abrir y escribe después de cada cambio.
pub(crate) struct Recuerdo {
    /// `None` si no hay que escribir nada.
    guardado: Option<Box<dyn Guardado>>,
}

/// Lo que se encontró al abrir.
pub(crate) struct Encontrado {
    pub recuerdo: Recuerdo,
    /// `None` si hay que usar el inicial.
    pub acomodo: Option<AcomodoGuardado>,
    /// Por qué no se usa lo guardado, si había algo.
    pub aviso: Option<&'static str>,
}

impl Recuerdo {
    pub fn abrir(guardado: Option<Box<dyn Guardado>>) -> Encontrado {
        let mut recuerdo = Self { guardado };
        let leido = match &mut recuerdo.guardado {
            Some(guardado) => guardado.leer(),
            None => Ok(None),
        };
        let acomodo = leido.and_then(|texto| {
            let acomodo = texto.as_deref().map(AcomodoGuardado::de_texto);
            acomodo.transpose()
        });
        let (acomodo, error) = match acomodo {
            Ok(acomodo) => (acomodo, None),
            Err(error) => (None, Some(error)),
        };
        if matches!(
            error,
            Some(ErrorAlLeer::Inaccesible | ErrorAlLeer::MasNuevo)
        ) {
            recuerdo.guardado = None;
        }
        Encontrado {
            recuerdo,
            acomodo,
            aviso: error.map(ErrorAlLeer::aviso),
        }
    }

    pub fn guardar(&mut self, acomodo: &AcomodoGuardado) -> Result<(), ErrorAlGuardar> {
        match &mut self.guardado {
            Some(guardado) => guardado.guardar(&acomodo.a_texto()?),
            None => Ok(()),
        }
    }
}
