//! Lo último que queda al achicar la ventana: un nombre y su Lectura, en un renglón.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::acumulado::Acumulado;
use crate::colores::{CHAPA, CIEGO, FILA_ACTIVA, TINTA_APOYO, TINTA_FRIA, familia};
use crate::fuente::Sensor;
use crate::lienzo::{SIN_VALOR, acortar, ancho, pon, pon_a_la_derecha};

/// Con menos, un nombre acortado no dice cuál es.
const NOMBRE: u16 = 8;
/// Desde este ancho va también el cambio, para que las Lecturas queden en columna.
const CON_CAMBIO: u16 = 30;

/// La Lectura con su unidad, entera y sin decimales.
fn formas(sensor: &Sensor, lectura: f64) -> [String; 2] {
    let redonda = format!("{lectura:.0} {}", sensor.tipo.unidad());
    [sensor.tipo.formatear(lectura), redonda.trim_end().into()]
}

/// La Lectura con su unidad, en la forma más larga que entra entera. `cambio` puede ser vacío.
pub fn lectura_en(sensor: &Sensor, lectura: f64, cambio: &str, columnas: u16) -> Option<String> {
    let [entera, redonda] = formas(sensor, lectura);
    let con_cambio = format!("{entera} {cambio}").trim_end().into();
    let formas = [con_cambio, entera, redonda];
    formas.into_iter().find(|forma| ancho(forma) <= columnas)
}

/// El nombre que entra en esas columnas, si entra.
type Nombrar<'a> = &'a dyn Fn(u16) -> Option<String>;

/// El de una lista sin marco: el texto y, a la derecha, por cuál va de cuántos.
pub fn encabezado(
    buffer: &mut Buffer,
    zona: Rect,
    texto: &str,
    elegido: Option<usize>,
    total: usize,
) {
    let estilo = Style::new().fg(TINTA_APOYO).bg(CHAPA);
    let renglon = Rect { height: 1, ..zona };
    buffer.set_style(renglon, estilo);
    let cual = elegido.map_or(0, |elegido| elegido + 1);
    let cuenta = format!("{cual}/{total}");
    // Si no entran los dos, el que cede es el texto.
    let lugar = zona.width.saturating_sub(ancho(&cuenta) + 1);
    if lugar > 0 {
        pon(buffer, zona.x, zona.y, &acortar(texto, lugar), estilo);
    }
    if ancho(&cuenta) <= zona.width {
        pon_a_la_derecha(buffer, zona.right(), zona.y, &cuenta, estilo);
    }
}

/// Un Componente o un Sensor en un renglón.
pub struct Minimo<'a> {
    /// Lo que va antes del nombre: el número o la marca de elegido.
    pub marca: String,
    pub estilo_de_la_marca: Style,
    pub nombre: &'a str,
    /// Cómo se acorta el nombre a esas columnas.
    pub acortar: fn(&str, u16) -> String,
    /// Lo que va en su lugar si no entra. Vacío si no hay.
    pub corto: &'a str,
    pub estilo: Style,
    pub sensor: Option<&'a Sensor>,
    /// Por qué no hay Lectura, si falta.
    pub motivo: &'a str,
}

impl<'a> Minimo<'a> {
    /// Un Sensor de una lista en la que se elige uno.
    pub fn de_una_lista(
        nombre: &'a str,
        sensor: &'a Sensor,
        motivo: &'a str,
        elegido: bool,
    ) -> Self {
        let base = if elegido {
            Style::new().fg(TINTA_FRIA).bg(FILA_ACTIVA).bold()
        } else {
            Style::new().fg(TINTA_APOYO)
        };
        Self {
            marca: if elegido { "►" } else { " " }.into(),
            estilo_de_la_marca: base,
            nombre,
            acortar,
            corto: "",
            estilo: base,
            sensor: Some(sensor),
            motivo,
        }
    }

    /// Si no entra todo, salen en orden el cambio, el nombre largo, los decimales, la marca y el
    /// nombre corto. La Lectura nunca se corta: si ni ella entra, queda "…".
    pub fn dibujar(&self, buffer: &mut Buffer, lugar: Rect, acumulado: &Acumulado) {
        if lugar.is_empty() {
            return;
        }
        let vivo = self.sensor.and_then(|s| Some((s, s.lectura?)));
        let (valores, estilo) = match vivo {
            Some((sensor, lectura)) => {
                let [entera, redonda] = formas(sensor, lectura);
                let cambio = acumulado.cambio(sensor).map_or(" ", |(marca, _)| marca);
                let con_cambio = format!("{entera} {cambio}");
                let mut valores = vec![entera, redonda];
                if lugar.width >= CON_CAMBIO {
                    valores.insert(0, con_cambio);
                }
                (valores, Style::new().fg(familia(sensor.tipo).vivo).bold())
            }
            None => {
                let valores = vec![format!("{SIN_VALOR} {}", self.motivo), SIN_VALOR.into()];
                (valores, Style::new().fg(CIEGO))
            }
        };
        let (marca, nombre, valor) = self.repartir(lugar.width, &valores);
        let (x, y) = (lugar.x, lugar.y);
        let x = pon(buffer, x, y, marca, self.estilo_de_la_marca);
        pon(buffer, x, y, &nombre, self.estilo);
        pon_a_la_derecha(buffer, lugar.right(), y, valor, estilo);
    }

    /// La marca, el nombre y el valor que entran. `valores` va del más largo al más corto.
    fn repartir<'v>(&self, columnas: u16, valores: &'v [String]) -> (&str, String, &'v str) {
        let nombre = |lugar: u16| {
            (lugar >= NOMBRE.min(ancho(self.nombre))).then(|| (self.acortar)(self.nombre, lugar))
        };
        let corto = |lugar: u16| {
            let entra = !self.corto.is_empty() && ancho(self.corto) <= lugar;
            entra.then(|| self.corto.to_string())
        };
        // La última forma de la Lectura es la que perdió los decimales.
        let enteros = &valores[..valores.len().saturating_sub(1).max(1)];
        let formas: [(&str, Nombrar, &[String]); 5] = [
            (&self.marca, &nombre, enteros),
            (&self.marca, &corto, valores),
            (&self.marca, &nombre, valores),
            ("", &corto, valores),
            ("", &nombre, valores),
        ];
        for (marca, forma, valores) in formas {
            for valor in valores {
                let lugar = columnas.checked_sub(ancho(marca) + 1 + ancho(valor));
                if let Some(nombre) = lugar.and_then(forma) {
                    return (marca, nombre, valor);
                }
            }
        }
        let solo = valores.iter().find(|valor| ancho(valor) <= columnas);
        ("", String::new(), solo.map_or("…", |valor| valor))
    }
}
