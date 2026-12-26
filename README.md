# PCMonitorCLI

Monitor de hardware para la terminal de Windows. En desarrollo: todavía no hay una versión para instalar.

## Desarrollo

Hace falta [Rust](https://rustup.rs) estable. Para leer los Sensores de la PC, también el [SDK de .NET](https://dotnet.microsoft.com/download) 10: con él se compila el auxiliar en C#. Correr la app no pide instalar ningún runtime.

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

Los datos falsos existen solo en la compilación de desarrollo. Con `--release` no se compilan y la app muestra siempre los Sensores de la PC.

### Con los Sensores de la PC

La app busca el auxiliar solo en la subcarpeta `auxiliar` junto a su ejecutable, así que se compila ahí:

```powershell
dotnet build auxiliar -c Release -o target/debug/auxiliar
cargo run -- real
```

Con `--release` es igual, pero en `target/release/auxiliar` y sin el argumento `real`.

La temperatura del CPU, los ventiladores y los voltajes de la placa se leen solo como administrador y con el driver [PawnIO](https://pawnio.eu) instalado. Si falta algo de eso, un banner lo avisa. Se revisa una sola vez, al abrir la app.

Si no es administrador, la app le pide el permiso a Windows y se abre en una ventana nueva. Si lo rechazás, corre en la misma terminal con lo que pueda leer. Con `--no-elevate` no lo pide:

```powershell
cargo run -- real --no-elevate
```

Con los datos falsos nunca lo pide.

Los tests no usan el auxiliar real, sino uno de mentira (`examples/auxiliar_de_mentira.rs`), que `cargo test` compila solo. Con `cargo test --test fuente_lhm` no se compila: antes hace falta `cargo build --examples`.

### Grabar la PC de referencia

La traducción de LHM se prueba con `tests/grabaciones/pc-de-referencia.jsonl`: dos respuestas seguidas del auxiliar real, tomadas como administrador. Para grabar de nuevo, con el auxiliar ya compilado:

```powershell
cargo build --examples
Start-Process target/debug/examples/grabar_lhm.exe -Verb RunAs -Wait    # tarda cerca de un minuto
Get-Content target/debug/grabacion/informe.txt    # cuánto tardó cada pedido, o por qué falló
```

En `target/debug/grabacion`, que git ignora, quedan `cruda.jsonl` y `limpia.jsonl`, que es la misma sin las redes ni el uso de los discos. El repo es público: `cruda.jsonl` no se sube nunca, y `limpia.jsonl` se copia a `tests/grabaciones` recién después de leerla entera. Si cambió algún Componente, `tests/grabacion.rs` falla hasta que se agregue a los revisados.

### Armar el paquete

Hace falta [PowerShell](https://aka.ms/powershell) 7.4 o posterior.

```powershell
./empaquetado/empaquetar.ps1    # deja el zip y su huella SHA-256 en target/paquete
./empaquetado/probar.ps1        # arma el paquete, lo descomprime y revisa que esté bien
```

GitHub Actions corre `probar.ps1` en cada PR. El número de versión sale de `Cargo.toml`, también para el auxiliar.

El paquete lleva las licencias de todo lo que distribuye. No se arma si falta alguna o si una dependencia no figura en `empaquetado/dependencias.json` como se la revisó. Entonces hay que leer su licencia y anotarla:

- **Rust**: el nombre y la licencia. El texto sale de la propia dependencia, así que actualizarla no pide nada salvo que cambie de licencia.
- **C#**: también la versión exacta, el enlace a su código y lo que trae adentro de otros autores (`incluye`). Todos los textos se nombran: en `textosDelPaquete` los que trae el paquete de NuGet, y en `textosPropios` los que no trae, que van en `empaquetado/licencias`. Si cambian las DLL, se actualiza también la lista de `probar.ps1`. Los módulos de PawnIO que trae LHM se identifican comparándolos con los de [sus versiones publicadas](https://github.com/namazso/PawnIO.Modules/releases): el README de LHM 0.9.6 dice 0.1.6, pero son los de la 0.2.2.

## Licencia

[MIT](LICENSE).
