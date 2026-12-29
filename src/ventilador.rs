//! El dibujo de un ventilador, con aspas en medias celdas, y su giro.

use std::f64::consts::TAU;
use std::time::{Duration, Instant};

use ratatui::buffer::Buffer;
use ratatui::style::Color;

use crate::caracteres::Nivel;
use crate::colores::{CHAPA, CIAN_FOCO, CIAN_MARCO, CIAN_RIEL, CIAN_VIGA, CIAN_VIVO};
use crate::fuente::Sensor;
use crate::lienzo::medias_celdas;

/// El ángulo de las aspas quietas, en radianes.
const EN_REPOSO: f64 = 0.35;
/// Cada cuánto se redibuja uno que gira.
const CUADRO: Duration = Duration::from_millis(100);
/// En radianes por segundo, por cada RPM. A la velocidad real no se distinguirían las
/// aspas.
const GIRO: f64 = 2.4 / 1900.0;
/// Desde este diámetro lleva marco y cinco aspas.
const GRANDE: u16 = 16;

/// Si a 0 RPM, con la precisión que se muestra.
pub fn detenido(sensor: &Sensor, lectura: f64) -> bool {
    sensor.tipo.numero(lectura) == "0"
}

/// El ventilador que gira en la pantalla. Es uno solo: el primero de cada dibujo.
pub struct Rotor {
    /// Si Windows permite animar.
    con_animaciones: bool,
    /// Lo frenó el usuario.
    frenado: bool,
    angulo: f64,
    /// Las RPM del que se ve, o `None` si en el último dibujo no hubo ninguno.
    rpm: Option<f64>,
    /// Hasta qué instante está contado el giro.
    hasta: Option<Instant>,
}

impl Rotor {
    pub fn new(con_animaciones: bool) -> Self {
        Self {
            con_animaciones,
            frenado: false,
            angulo: EN_REPOSO,
            rpm: None,
            hasta: None,
        }
    }

    /// Ya no hay ninguno a la vista. Va antes de dibujar cada pantalla.
    pub fn olvidar(&mut self) {
        self.rpm = None;
    }

    /// El de ese Sensor. Ocupa `diametro` columnas por la mitad de filas; tiene que ser
    /// par.
    pub fn dibujar(
        &mut self,
        buffer: &mut Buffer,
        (x, y): (u16, u16),
        diametro: u16,
        (sensor, lectura): (&Sensor, f64),
        nivel: Nivel,
    ) {
        // Ya hay uno en esta pantalla: los demás quedan quietos.
        if self.rpm.is_some() {
            dibujar(buffer, x, y, diametro, EN_REPOSO, nivel);
            return;
        }
        let rpm = if detenido(sensor, lectura) {
            0.0
        } else {
            lectura
        };
        self.rpm = Some(rpm);
        dibujar(buffer, x, y, diametro, self.angulo, nivel);
    }

    /// Lo frena o lo suelta, salvo que Windows no lo permita. Devuelve qué pasó.
    pub fn alternar(&mut self) -> &'static str {
        if !self.con_animaciones {
            return "Windows pide menos movimiento: el ventilador queda quieto";
        }
        self.frenado = !self.frenado;
        // El rato que estuvo quieto no cuenta.
        self.hasta = None;
        if self.frenado {
            "Ventilador quieto. v lo suelta"
        } else {
            "Ventilador suelto: gira según sus RPM"
        }
    }

    /// Si las aspas no se mueven aunque el ventilador gire.
    pub fn quieto(&self) -> bool {
        self.frenado || !self.con_animaciones
    }

    /// Si hay uno a la vista que se puede frenar o soltar.
    pub fn se_puede_alternar(&self) -> bool {
        self.con_animaciones && self.con_vueltas()
    }

    /// Si el que se ve no está en 0 RPM.
    fn con_vueltas(&self) -> bool {
        self.rpm.is_some_and(|rpm| rpm > 0.0)
    }

    fn gira(&self) -> bool {
        self.con_vueltas() && !self.quieto()
    }

    /// Suma lo que giró desde la última vez, en cuadros enteros.
    pub fn avanzar(&mut self, ahora: Instant) {
        let desde = self.hasta.filter(|_| self.gira()).unwrap_or(ahora);
        let cuadros = ahora.saturating_duration_since(desde).as_millis() / CUADRO.as_millis();
        let paso = CUADRO * cuadros as u32;
        let rpm = self.rpm.unwrap_or(0.0);
        self.angulo = (self.angulo + rpm * GIRO * paso.as_secs_f64()) % TAU;
        self.hasta = Some(desde + paso);
    }

    /// Cuánto falta para el próximo cuadro, si hay uno girando a la vista.
    pub fn espera(&self, ahora: Instant) -> Option<Duration> {
        let hasta = self.hasta.filter(|_| self.gira())?;
        Some((hasta + CUADRO).saturating_duration_since(ahora))
    }
}

/// Ocupa `diametro` columnas por la mitad de filas.
fn dibujar(buffer: &mut Buffer, x: u16, y: u16, diametro: u16, angulo: f64, nivel: Nivel) {
    for fila in 0..diametro / 2 {
        for columna in 0..diametro {
            let [arriba, abajo] =
                [0, 1].map(|media| color(columna, fila * 2 + media, diametro, angulo));
            medias_celdas(buffer, x + columna, y + fila, arriba, abajo, nivel);
        }
    }
}

/// El de una media celda, o `None` si se ve el fondo.
fn color(columna: u16, media: u16, diametro: u16, angulo: f64) -> Option<Color> {
    let grande = diametro >= GRANDE;
    let radio = f64::from(diametro) / 2.0 - 0.5;
    let (dx, dy) = (f64::from(columna) - radio, f64::from(media) - radio);
    let distancia = dx.hypot(dy);
    if distancia > radio + 0.4 {
        let en_la_punta = |lugar| lugar < 2 || lugar + 2 >= diametro;
        let tornillo = en_la_punta(columna) && en_la_punta(media);
        return grande.then_some(if tornillo { CIAN_MARCO } else { CHAPA });
    }
    if distancia > radio - 0.7 {
        return Some(if grande { CIAN_VIGA } else { CIAN_RIEL });
    }
    if grande && distancia > radio - 1.6 {
        return None;
    }
    if distancia < if grande { 1.8 } else { 0.9 } {
        return Some(CIAN_VIVO);
    }
    if grande && distancia < 3.0 {
        return Some(CIAN_RIEL);
    }
    // Curvadas: cuanto más lejos del centro, más giradas.
    let aspas = if grande { 5.0 } else { 4.0 };
    let vueltas = (dy.atan2(dx) - angulo - distancia * 0.13) / TAU;
    let parte = (vueltas * aspas).rem_euclid(1.0);
    match parte {
        _ if parte < if grande { 0.3 } else { 0.45 } => Some(CIAN_FOCO),
        _ if grande && parte < 0.52 => Some(CIAN_MARCO),
        _ => None,
    }
}
