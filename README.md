# PCMonitorCLI

Monitor de hardware para la terminal de Windows. En desarrollo: por ahora muestra datos inventados.

## Desarrollo

Hace falta [Rust](https://rustup.rs) estable.

```powershell
cargo run    # abre el dashboard con datos falsos; se cierra con q, Esc o Ctrl+C
cargo test
```

Los datos falsos existen solo en la compilación de desarrollo. Con `--release` no se compilan y, hasta que exista la Fuente real, la app sale con un aviso.
