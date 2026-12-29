//! Los colores de `docs/design/tablero-nave/tokens.css`, con los mismos nombres. Dicen
//! de qué Tipo es un Sensor, nunca que haya peligro.

use ratatui::style::Color;

use crate::fuente::TipoDeSensor;

pub const GRAFITO: Color = Color::from_u32(0x080c0e);
pub const CHAPA: Color = Color::from_u32(0x28261c);
pub const FILA_ACTIVA: Color = Color::from_u32(0x142326);
pub const PISTA_CALOR: Color = Color::from_u32(0x2b1a0d);

/// El aro del ventilador chico.
pub const CIAN_RIEL: Color = Color::from_u32(0x1d6b6e);
pub const CIAN_MARCO: Color = Color::from_u32(0x197679);
pub const CIAN_VIGA: Color = Color::from_u32(0x20878a);
pub const CIAN_FOCO: Color = Color::from_u32(0x269ea1);
pub const CIAN_VIVO: Color = Color::from_u32(0x1bdcdf);

/// De la línea del historial, decorativas.
const SOMBRA_CALOR: Color = Color::from_u32(0x4a270f);
const SOMBRA_FRIO: Color = Color::from_u32(0x143f42);

const AMBAR_TRAZO: Color = Color::from_u32(0x9c4d15);
const AMBAR_RIEL: Color = Color::from_u32(0xb35d1b);
const AMBAR_CALOR: Color = Color::from_u32(0xd9822b);

/// Solo la cifra protagonista, su cursor y la Limitación.
pub const FOSFORO_VIVO: Color = Color::from_u32(0xf0b445);

pub const TINTA_FRIA: Color = Color::from_u32(0x8fe3e4);
pub const TINTA_APOYO: Color = Color::from_u32(0x5ebdc0);
pub const CIEGO: Color = Color::from_u32(0x7b9c9e);
pub const TINTA_MANDO: Color = Color::from_u32(0xe4d4b7);

/// Si es de los tonos claros de los dibujos. En ASCII, los oscuros van con otro carácter.
pub fn es_claro(color: Color) -> bool {
    [FOSFORO_VIVO, AMBAR_CALOR, CIAN_VIVO, CIAN_FOCO].contains(&color)
}

/// Los tonos con los que se dibuja un Sensor.
pub struct Familia {
    /// La Lectura actual.
    pub vivo: Color,
    /// Las Lecturas anteriores.
    pub medio: Color,
    /// La cifra de un panel sin foco.
    pub apagado: Color,
    pub riel: Color,
    pub pista: Color,
    /// Debajo de la línea del historial.
    pub sombra: Color,
}

const CALOR: Familia = Familia {
    vivo: AMBAR_CALOR,
    medio: AMBAR_RIEL,
    apagado: AMBAR_TRAZO,
    riel: AMBAR_RIEL,
    pista: PISTA_CALOR,
    sombra: SOMBRA_CALOR,
};

const FRIO: Familia = Familia {
    vivo: CIAN_VIVO,
    medio: CIAN_FOCO,
    apagado: CIAN_MARCO,
    riel: CIAN_VIGA,
    pista: FILA_ACTIVA,
    sombra: SOMBRA_FRIO,
};

pub fn familia(tipo: TipoDeSensor) -> &'static Familia {
    match tipo {
        TipoDeSensor::Temperatura | TipoDeSensor::Carga | TipoDeSensor::Consumo => &CALOR,
        _ => &FRIO,
    }
}
