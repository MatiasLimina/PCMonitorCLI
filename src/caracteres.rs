//! Los niveles de caracteres de la tecla `g`, para las consolas que no tienen todos.

use ratatui::buffer::Buffer;
use serde::{Deserialize, Serialize};

/// Con qué caracteres se dibuja. La tabla está en `docs/design/tablero-nave/README.md`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Nivel {
    #[default]
    Completo,
    /// Sin líneas gruesas ni cuartos de bloque, que la consola de Windows 10 no tiene.
    Bloques,
    Ascii,
}

impl Nivel {
    /// El que sigue, dando la vuelta.
    pub fn siguiente(self) -> Self {
        match self {
            Self::Completo => Self::Bloques,
            Self::Bloques => Self::Ascii,
            Self::Ascii => Self::Completo,
        }
    }

    pub fn aviso(self) -> &'static str {
        match self {
            Self::Completo => "Caracteres completos",
            Self::Bloques => "Caracteres en bloques, para Windows 10",
            Self::Ascii => "Caracteres ASCII, los más simples",
        }
    }

    /// Cambia los caracteres de toda la pantalla, también los que vengan en un nombre. Cada
    /// uno sigue ocupando lo mismo. En ASCII, las cifras, los dibujos y las tarjetas cambian
    /// de forma, así que ya tienen que venir dibujados para ese nivel.
    pub fn adaptar(self, buffer: &mut Buffer) {
        let cambiar = match self {
            Self::Completo => return,
            Self::Bloques => en_bloques,
            Self::Ascii => en_ascii,
        };
        for celda in &mut buffer.content {
            // Puede haber más de uno si lleva la tilde aparte.
            let mut letras = celda.symbol().chars();
            let cambio = letras.next().and_then(cambiar);
            if let Some(cambio) = cambio {
                celda.set_char(cambio);
            } else if self == Self::Ascii
                && letras.next().is_some()
                && let Some(primera) = celda.symbol().chars().next()
            {
                celda.set_char(primera);
            }
        }
    }
}

/// `None` si queda igual.
fn en_bloques(letra: char) -> Option<char> {
    Some(match letra {
        '━' | '╸' | '╺' | '┏' | '┓' | '┗' | '┛' | '▗' | '▖' => '▄',
        '┃' | '╹' | '╻' => '▌',
        '┣' | '┫' | '┳' | '┻' | '╋' => '█',
        '▝' | '▘' => '▀',
        '▸' => '►',
        '▾' => '▼',
        _ => return None,
    })
}

/// `None` si queda igual.
fn en_ascii(letra: char) -> Option<char> {
    Some(match letra {
        ' '..='~' => return None,
        '·' => '.',
        // Las letras con tilde, la ñ, el ° y los demás signos de Europa occidental.
        '¡'..='ÿ' if letra != '\u{ad}' => return None,
        '━' | '╸' | '╺' | '─' | '░' | '▒' | '—' | '–' | '−' => '-',
        '┃' | '╹' | '╻' | '│' | '║' | '├' | '┤' => '|',
        '┏' | '┓' | '┗' | '┛' | '┣' | '┫' | '┳' | '┻' | '╋' | '╔' | '╗' | '╚' | '╝' => {
            '+'
        }
        '▓' | '═' => '=',
        '█' | '▌' => '#',
        '▸' | '►' | '→' | '›' => '>',
        '▾' | '↓' => 'v',
        '↑' => '^',
        '←' => '<',
        '■' => '*',
        '…' => '~',
        // Solo puede venir en un nombre.
        _ => '?',
    })
}
