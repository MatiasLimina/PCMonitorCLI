# PCMonitorCLI

Monitor de hardware para la terminal de Windows. En desarrollo: por ahora muestra datos inventados.

## Desarrollo

Hace falta [Rust](https://rustup.rs) estable.

```powershell
cargo run    # abre el dashboard con datos falsos; se cierra con q, Esc o Ctrl+C
cargo run -- sensores-intermitentes    # lo mismo, con otro escenario
cargo test
```

| Escenario | Qué muestra |
|---|---|
| `normal` (por defecto) | Todo anda. Incluye Sensores sin Lectura y estáticos |
| `sin-admin` | El banner de la Limitación por falta de permisos, sin los Sensores que los necesitan |
| `sin-driver` | El banner de la Limitación por falta de PawnIO, sin los Sensores que lo necesitan |
| `sensores-intermitentes` | Sensores y Componentes que desaparecen y vuelven, y uno que pierde la Lectura por un rato |

Los datos falsos existen solo en la compilación de desarrollo. Con `--release` no se compilan y, hasta que exista la Fuente real, la app sale con un aviso.
