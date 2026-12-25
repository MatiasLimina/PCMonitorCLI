//! Contrato entre la Fuente de sensores y el dashboard. Ver `GLOSSARY.md`.

use std::fmt;

/// Lo que obtiene las Lecturas del sistema operativo y el hardware.
///
/// No tiene reloj propio: quien la usa marca el ritmo con cada pedido.
pub trait FuenteDeSensores {
    /// Devuelve todo lo que existe en este momento. Un error es definitivo:
    /// la Fuente ya hizo lo que podía para recuperarse.
    ///
    /// Nunca se queda esperando: `None` es que el pedido está hecho y la respuesta
    /// todavía no llegó. Hay que volver a llamarla para saber si ya está.
    fn instantanea(&mut self) -> Option<Result<Instantanea, ErrorFatal>>;
}

/// Lo que no está en la Instantánea no existe en ese momento.
#[derive(Debug, Clone, Default)]
pub struct Instantanea {
    /// En el orden de la Fuente, estable entre pedidos.
    pub componentes: Vec<Componente>,
    pub limitaciones: Vec<Limitacion>,
}

#[derive(Debug, Clone)]
pub struct Componente {
    pub id: Id,
    pub nombre: String,
    pub sensores: Vec<Sensor>,
    pub subcomponentes: Vec<Componente>,
}

#[derive(Debug, Clone)]
pub struct Sensor {
    pub id: Id,
    pub nombre: String,
    pub tipo: TipoDeSensor,
    /// `None` si el Sensor fue detectado pero no entrega valor.
    pub lectura: Option<f64>,
}

/// Identidad de un Componente o un Sensor: única dentro de la Instantánea y
/// estable entre pedidos. La asigna la Fuente y nadie más la interpreta.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Id(String);

impl Id {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

/// Lista cerrada de `GLOSSARY.md`, en el mismo orden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TipoDeSensor {
    Temperatura,
    Consumo,
    Ventilador,
    ControlDeVentilador,
    Carga,
    Reloj,
    Voltaje,
    Corriente,
    Datos,
    Throughput,
    Tiempo,
    Timing,
    Nivel,
    /// Lo que no encaja en ningún otro. No tiene unidad.
    Otro,
}

impl TipoDeSensor {
    pub const TODOS: [Self; 14] = [
        Self::Temperatura,
        Self::Consumo,
        Self::Ventilador,
        Self::ControlDeVentilador,
        Self::Carga,
        Self::Reloj,
        Self::Voltaje,
        Self::Corriente,
        Self::Datos,
        Self::Throughput,
        Self::Tiempo,
        Self::Timing,
        Self::Nivel,
        Self::Otro,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Temperatura => "Temperatura",
            Self::Consumo => "Consumo",
            Self::Ventilador => "Ventilador",
            Self::ControlDeVentilador => "Control de ventilador",
            Self::Carga => "Carga",
            Self::Reloj => "Reloj",
            Self::Voltaje => "Voltaje",
            Self::Corriente => "Corriente",
            Self::Datos => "Datos",
            Self::Throughput => "Throughput",
            Self::Tiempo => "Tiempo",
            Self::Timing => "Timing",
            Self::Nivel => "Nivel",
            Self::Otro => "Otro",
        }
    }

    /// La Lectura con la unidad que fija el Tipo.
    pub fn formatear(self, lectura: f64) -> String {
        match self {
            Self::Temperatura => format!("{lectura:.1} °C"),
            Self::Ventilador => format!("{lectura:.0} RPM"),
            Self::Consumo => format!("{lectura:.1} W"),
            Self::ControlDeVentilador | Self::Nivel => format!("{lectura:.0} %"),
            Self::Carga => format!("{lectura:.1} %"),
            Self::Reloj => format!("{lectura:.0} MHz"),
            Self::Voltaje => format!("{lectura:.3} V"),
            Self::Corriente => format!("{lectura:.1} A"),
            Self::Datos => format!("{lectura:.1} GB"),
            Self::Throughput => format!("{lectura:.1} MB/s"),
            Self::Tiempo => format!("{lectura:.0} h"),
            // El glosario no le fija unidad a los timings.
            Self::Timing => format!("{lectura:.0}"),
            Self::Otro => format!("{lectura:.2}"),
        }
    }
}

/// Una causa que impide leer todos los Sensores. Vale para toda la Instantánea.
#[derive(Debug, Clone)]
pub struct Limitacion {
    pub codigo: String,
    /// Texto para el usuario.
    pub texto: String,
}

impl Limitacion {
    /// Se lista antes que las demás.
    pub const SIN_ADMIN: &str = "sin_admin";

    pub fn sin_admin() -> Self {
        Self::new(
            Self::SIN_ADMIN,
            "Sin permisos de administrador: faltan Sensores. Volvé a abrir la app y aceptá el \
             permiso.",
        )
    }

    pub fn driver_no_instalado() -> Self {
        Self::new(
            "driver_no_instalado",
            "Falta el driver PawnIO (temperatura del CPU, ventiladores). Instalalo con \
             `winget install namazso.PawnIO` o desde pawnio.eu y volvé a abrir la app.",
        )
    }

    pub fn driver_no_responde() -> Self {
        Self::new(
            "driver_no_responde",
            "PawnIO está instalado pero no responde. Actualizalo o reiniciá Windows; si sigue \
             igual, puede estar bloqueándolo un anti-cheat.",
        )
    }

    fn new(codigo: &str, texto: &str) -> Self {
        Self {
            codigo: codigo.into(),
            texto: texto.into(),
        }
    }
}

/// La Fuente no puede seguir entregando Instantáneas. Lleva el texto para el usuario.
#[derive(Debug, Clone)]
pub struct ErrorFatal(pub String);

impl fmt::Display for ErrorFatal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ErrorFatal {}
