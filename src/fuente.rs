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
    /// Solo la llevan los de primer nivel. La de un subcomponente es `Otro`.
    pub clase: ClaseDeComponente,
    pub sensores: Vec<Sensor>,
    pub subcomponentes: Vec<Componente>,
}

#[derive(Debug, Clone)]
pub struct Sensor {
    pub id: Id,
    pub nombre: String,
    pub tipo: TipoDeSensor,
    /// `None` si no es uno de los principales o si la Fuente no lo reconoce.
    pub papel: Option<Papel>,
    /// `None` si el Sensor fue detectado pero no entrega valor.
    pub lectura: Option<f64>,
}

/// Qué pieza de hardware es un Componente. La asigna la Fuente y nadie la deduce del
/// nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClaseDeComponente {
    Gpu,
    Cpu,
    PlacaMadre,
    /// La memoria física, la virtual y cada módulo son Componentes separados.
    Ram,
    Disco,
    Otro,
}

impl ClaseDeComponente {
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Gpu => "GPU",
            Self::Cpu => "CPU",
            Self::PlacaMadre => "Placa",
            Self::Ram => "RAM",
            Self::Disco => "Disco",
            Self::Otro => "Otro",
        }
    }
}

/// Por qué un Sensor es uno de los principales de su Componente. En una placa madre
/// pueden repetirse `Temperatura`, `Ventilador` y `ControlDeVentilador`; los demás
/// los lleva un solo Sensor por Componente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Papel {
    Temperatura,
    /// La Carga del Componente entero.
    Uso,
    Ventilador,
    ControlDeVentilador,
    /// Lo mide la placa madre, no el CPU.
    VentiladorDeCpu,
    ControlDeVentiladorDeCpu,
    Consumo,
    Reloj,
    /// La física en la RAM, y la propia en una GPU.
    MemoriaUsada,
    MemoriaDisponible,
    LecturaDeDisco,
    EscrituraDeDisco,
}

/// Identidad de un Componente o un Sensor: única dentro de la Instantánea y
/// estable entre pedidos. La asigna la Fuente y nadie más la interpreta.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Id(String);

impl Id {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Para guardarlo. `Id::new` con este texto da el mismo.
    pub fn como_texto(&self) -> &str {
        &self.0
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
        let numero = self.numero(lectura);
        match self.unidad() {
            "" => numero,
            unidad => format!("{numero} {unidad}"),
        }
    }

    /// La Lectura sin la unidad.
    pub fn numero(self, lectura: f64) -> String {
        format!("{lectura:.*}", self.decimales())
    }

    /// Vacía si el glosario no le fija una.
    pub fn unidad(self) -> &'static str {
        match self {
            Self::Temperatura => "°C",
            Self::Consumo => "W",
            Self::Ventilador => "RPM",
            Self::ControlDeVentilador | Self::Carga | Self::Nivel => "%",
            Self::Reloj => "MHz",
            Self::Voltaje => "V",
            Self::Corriente => "A",
            Self::Datos => "GB",
            Self::Throughput => "MB/s",
            Self::Tiempo => "h",
            Self::Timing | Self::Otro => "",
        }
    }

    fn decimales(self) -> usize {
        match self {
            Self::Voltaje => 3,
            Self::Otro => 2,
            Self::Temperatura
            | Self::Consumo
            | Self::Carga
            | Self::Corriente
            | Self::Datos
            | Self::Throughput => 1,
            Self::Ventilador
            | Self::ControlDeVentilador
            | Self::Reloj
            | Self::Tiempo
            | Self::Timing
            | Self::Nivel => 0,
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
    pub const DRIVER_NO_INSTALADO: &str = "driver_no_instalado";
    pub const DRIVER_NO_RESPONDE: &str = "driver_no_responde";

    pub fn sin_admin() -> Self {
        Self::new(
            Self::SIN_ADMIN,
            "Sin permisos de administrador: faltan Sensores. Volvé a abrir la app y aceptá el \
             permiso.",
        )
    }

    pub fn driver_no_instalado() -> Self {
        Self::new(
            Self::DRIVER_NO_INSTALADO,
            "Falta el driver PawnIO (temperatura del CPU, ventiladores). Instalalo con \
             `winget install namazso.PawnIO` o desde pawnio.eu y volvé a abrir la app.",
        )
    }

    pub fn driver_no_responde() -> Self {
        Self::new(
            Self::DRIVER_NO_RESPONDE,
            "PawnIO está instalado pero no responde. Actualizalo o reiniciá Windows; si sigue \
             igual, puede estar bloqueándolo un anti-cheat.",
        )
    }

    /// En pocas palabras, si la app conoce ese código.
    pub fn resumen_de(codigo: &str) -> Option<&'static str> {
        match codigo {
            Self::SIN_ADMIN => Some("sin permisos"),
            Self::DRIVER_NO_INSTALADO => Some("falta PawnIO"),
            Self::DRIVER_NO_RESPONDE => Some("PawnIO no responde"),
            _ => None,
        }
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
