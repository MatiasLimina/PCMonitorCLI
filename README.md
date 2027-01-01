# PCMonitorCLI

Monitor de hardware para la terminal de Windows. La última versión publicada está en [Releases](https://github.com/MatiasLimina/PCMonitorCLI/releases/latest); el proyecto sigue en desarrollo.

## Instalación

Para Windows 10 y 11 de 64 bits. Bajá `instalar.ps1` de la [última versión](https://github.com/MatiasLimina/PCMonitorCLI/releases/latest) y correlo en PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -File "$HOME\Downloads\instalar.ps1"
```

Windows pide permiso de administrador y la instalación sigue en otra ventana. Ahí elegís dónde va; por defecto, en `C:\Program Files`. El script crea adentro una carpeta `pcmonitor` y no cambia los permisos de la que elegiste. También pregunta si querés un acceso en el escritorio; con Enter, no lo crea. Al terminar, ya podés [abrir la app](#abrir-la-app).

- **Por qué importa la carpeta:** la app corre como administrador. Si otro programa pudiera cambiar sus archivos, conseguiría esos permisos. Por eso solo un administrador puede modificar `pcmonitor`. Si el disco no tiene permisos (exFAT) o cualquiera puede reemplazar la carpeta que elegiste, el script avisa y pide confirmación.
- **Huella SHA-256:** el script compara el paquete con la huella publicada. Si no coincide, no instala nada.
- **PawnIO:** hace falta para la temperatura del CPU y los ventiladores. El script no lo instala; si falta, dice cómo hacerlo.

### Abrir la app

- **Desde el menú Inicio:** buscá "PCMonitor" y hacé clic. Windows pide permiso de administrador y la app abre en una sola ventana, maximizada. Si lo rechazás, no se abre nada. También podés anclar el acceso a la barra de tareas.
- **Desde el escritorio:** si dijiste que sí al instalar, el acceso "PCMonitor" abre la app de la misma forma.
- **Desde la terminal:** abrí una nueva y escribí `pcmonitor`. Si rechazás el permiso, la app abre ahí mismo y avisa qué no puede leer. Con `pcmonitor --no-elevate` no lo pide.

El instalador crea los accesos para todos los usuarios de la PC. Si no puede, avisa y la app queda instalada igual; para intentar de nuevo el del menú Inicio, corré el script otra vez. Si en alguno de los dos lugares ya hay un "PCMonitor" que no abre esta app, no lo toca y te avisa.

**Sumar el acceso del escritorio después:** buscá "PCMonitor" en el menú Inicio, hacé clic derecho, elegí "Abrir ubicación de archivo" y copiá el acceso al escritorio. Ese lo creaste vos: no tiene la protección que sigue y, si desinstalás la app, lo borrás a mano.

El acceso del escritorio que crea el instalador solo lo puede cambiar o borrar un administrador. Si no, otro programa podría hacer que abra algo suyo con esos permisos.

### Comprobar el origen

Cada versión lleva una constancia de GitHub que dice qué repo y qué flujo de Actions armaron el zip e `instalar.ps1`. Para comprobarla hace falta [GitHub CLI](https://cli.github.com), con tu cuenta iniciada (`gh auth login`):

```powershell
gh attestation verify "$HOME\Downloads\instalar.ps1" --repo MatiasLimina/PCMonitorCLI --signer-workflow MatiasLimina/PCMonitorCLI/.github/workflows/release.yml
```

Para el zip es el mismo comando, con la ruta del zip. Si no coincide, `gh` da un error: no uses ese archivo. Para exigir además una versión, sumá `--source-ref refs/tags/v0.2.0` con su número.

### Actualizar

Bajá el `instalar.ps1` de la última versión y correlo igual que la primera vez. Encuentra la carpeta solo y no pregunta nada. Si la app está abierta, pide cerrarla antes de tocar algo. Si falta el acceso del menú Inicio, lo crea; si le cambiaste algo en Propiedades, como el permiso de administrador, lo corrige. El escritorio no lo toca: si el acceso está, sigue igual; si no está, no lo crea.

Si falla, queda la versión anterior. Si se cortó en el medio (por ejemplo, se apagó la PC) y `pcmonitor` no abre, corré el script de nuevo: termina lo que faltaba.

### Desinstalar

```powershell
powershell -ExecutionPolicy Bypass -File "$HOME\Downloads\instalar.ps1" -Desinstalar
```

Borra solo lo que instaló, incluidos los accesos del menú Inicio y del escritorio, y lo saca del PATH. Si lo anclaste a la barra de tareas, desanclalo a mano. No toca PawnIO ni [el acomodo guardado](#qué-se-guarda).

Al instalar, el script anota sus archivos en `archivos-instalados.txt`, en la carpeta de la app. Si en esa carpeta hay archivos tuyos, los conserva y te dice cuáles son, tanto al actualizar como al desinstalar.

### Los avisos de Windows

La app no tiene firma digital, que es paga. Por eso Windows puede mostrar:

- **"Editor desconocido"**, en el pedido de permisos al abrir la app. Quiere decir que Windows no sabe quién la hizo, no que encontró algo malo. Fijate que el programa sea `pcmonitor.exe` y esté en la carpeta donde la instalaste.
- **"Windows protegió su PC"** (SmartScreen), si bajás el zip a mano. Aparece con los programas sin firma que poca gente bajó.

El pedido de permisos del instalador es distinto: dice "Procesador de comandos de Windows", de Microsoft, porque es Windows el que corre el script.

Bajá la app solo de este repo. Si no confiás en el script, abrilo antes de correrlo: es texto.

## Uso

Anda en una ventana de cualquier tamaño. Las tarjetas completas se ven desde 120x34 (columnas por filas); con menos, cambia como dice [Ventana chica](#ventana-chica).

La app abre en el tablero, con la GPU y el CPU. Al pie hay una tarjeta numerada por cada GPU, CPU, placa y disco, y una para toda la RAM. El número no cambia hasta cerrar la app. El amarillo marca la cifra del panel elegido y las Limitaciones; los demás colores dicen qué mide cada Sensor. Ninguno indica peligro.

| Tecla | Qué hace |
|---|---|
| `1` a `9` | Traen al tablero el Componente con ese número, o lo eligen si ya está. Si ya estaba elegido, lo ponen en grande |
| `Tab`, flechas | Eligen un panel |
| `Enter` | Pone en grande el Componente del panel elegido |
| `<` `>`, `Alt+←` `Alt+→` | Mueven el panel elegido |
| `+` `-` | Cambian su ancho: un tercio, la mitad, dos tercios o todo |
| `n` | Abre el menú para sumar un Componente, tenga o no tecla de número |
| `d` | Quita el panel elegido |
| `u` | Deshace el último cambio |
| `R` | Vuelve al acomodo inicial |
| `/` | Abre el explorador, con todos los Sensores |
| `p` | En el explorador y en grande, fija el Sensor en el panel de su Componente, o lo suelta |
| `v` | En el tablero y en grande, frena el ventilador o lo suelta |
| `s`, `↓` | En grande, abren la lista de Sensores |
| `0` | En grande, vuelve a los datos por defecto, también en el tablero y la tarjeta |
| `Esc` | Cierra la lista de Sensores, si está abierta; si no, vuelve a la vista anterior |
| `r` | Reinicia Mín, Máx y el historial |
| `g` | Cambia los [caracteres](#caracteres) con los que se dibuja |
| `?` | Abre la ayuda, con todas las teclas y qué quiere decir cada color |
| `q`, `Ctrl+C` | Cierran la app. Mientras escribís el filtro del explorador, solo `Ctrl+C` |

Abajo de todo están las teclas de cada vista. Si no entran todas, `?` es la última que sale, salvo mientras escribís el filtro del explorador, que la toma como texto, y en el menú de `n`. La ayuda se cierra con `Esc`, `Enter` o `?`; mientras está abierta solo funcionan además `g`, `q` y `Ctrl+C`. Si no entra entera, se recorre con `↑` `↓`, `RePág`, `AvPág`, `Inicio` y `Fin`.

En grande se ven una sola cifra, gigante, y la línea de sus últimas 60 Lecturas, entre el Mín y el Máx. Donde faltó la Lectura, la línea se corta. Ahí, `Tab`, `←` `→` y los números pasan a otro Componente sin volver al tablero. El historial no se guarda: se pierde al cerrar la app.

Al lado de la cifra están los otros datos principales, si hay lugar:

| Componente | Qué muestra |
|---|---|
| GPU y CPU | Su ventilador, con las RPM, y el gráfico de uso, de 0 a 100 %. Si la cifra ya es el uso, el gráfico muestra la temperatura |
| Placa | Los demás ventiladores y las temperaturas |
| RAM | Los GB ocupados y libres, en bloques de 1 GB. Si no entran, cada bloque vale más y lo dice |
| Disco | La lectura y la escritura, de 0 a su Máx |

Abajo dice cuántos Sensores más tiene ese Componente. `s` abre la lista: primero los datos por defecto y después el resto, por Tipo de sensor. Se recorre con las flechas, `RePág`, `AvPág`, `Inicio` y `Fin`; `Enter` deja el Sensor elegido en la cifra y `Esc` cierra sin cambiar nada. La lista de la RAM incluye los módulos y la memoria virtual.

El Sensor que dejaste en la cifra es la cifra de ese Componente en todas las vistas: en grande, en su panel y en su tarjeta, y la app lo recuerda. Por ejemplo, para seguir "GPU Hot Spot" en vez de la temperatura común:

- **Se ve cuál es:** el panel y la tarjeta dicen su nombre. Si en una ventana chica no entra, la clase lleva un `*`, como `GPU*`.
- **La temperatura común no se pierde:** pasa a los datos de abajo, si hay lugar.
- **Si falta su Lectura,** la cifra muestra "—" con la causa. Ningún otro Sensor ocupa su lugar, y cuando la Lectura vuelve, se ve de nuevo.
- **Para volver a la de siempre:** `0` en grande. En el tablero, `u` deshace la elección y `R` olvida todas.

`Enter` en el explorador, en cambio, pone el Sensor en grande solo hasta que salís de esa vista.

El ventilador del CPU lo mide la placa; si su nombre no se reconoce, no se muestra y otro dato toma su lugar. En 0 RPM dice "detenido". Un dato que no se puede leer se ve como "—", con la causa: "falta PawnIO", por ejemplo.

El ventilador dibujado gira en proporción a sus RPM, más lento que el real para que se distingan las aspas. Gira uno solo por pantalla: en el tablero, el del panel elegido, si hay lugar. Mientras gira, la app redibuja diez veces por segundo, pero sigue leyendo los Sensores una vez por segundo. `v` lo frena. Si desactivaste los efectos de animación de Windows (Configuración > Accesibilidad > Efectos visuales), no gira; la app se fija al abrir.

El explorador muestra todos los Sensores, incluidos los que no tienen tarjeta, como la red, con su Mín y su Máx. Abre listo para escribir: busca por nombre, Tipo, unidad o Componente, sin importar tildes ni mayúsculas.

| Tecla | En el explorador |
|---|---|
| `←` `→` | Filtran por Tipo de sensor |
| `Tab` | Filtra por Componente. En la lista también sirven los números |
| `Enter`, `↓` | Pasan del filtro a la lista. Ahí, `Enter` pone el Sensor en grande |
| `/` | Vuelve de la lista al filtro |
| `Esc` | Mientras escribís, borra todo el filtro. Si no hay filtro, o desde la lista, vuelve al tablero |

Un Sensor fijado se suma al final de su panel; si el panel no está en el tablero, lo trae. Los datos principales van siempre, así que no se sueltan. `u` y `R` también alcanzan a los fijados. Los Sensores sin tarjeta no se pueden fijar.

### Ventana chica

Los paneles se acomodan con las mismas teclas en cualquier tamaño, y ningún cambio se rechaza por falta de lugar:

- **Si no entran a lo alto,** el tablero se desplaza para mostrar el elegido. Abajo a la derecha dice cuántos quedan de cada lado, como `↑ 2 más   ↓ 4 más`.
- **Si uno no entra con su ancho,** se dibuja más ancho, hasta ocupar toda la fila. El ancho que elegiste no cambia: vuelve al agrandar la ventana. Si por eso no se ve lo que hacen `+` y `-`, el aviso dice igual qué ancho quedó.
- **Si un panel tiene más Sensores fijados de los que entran,** dice cuántos faltan. `Enter` lo pone en grande, y ahí la lista los tiene todos.

Cambiar el tamaño de la ventana nunca modifica el acomodo ni lo guardado.

Con menos de 120x34, las tarjetas ocupan un solo renglón en todas las vistas, mientras haya lugar. Si ni un panel entra (menos de 36 columnas o muy poco alto), cada uno ocupa uno o dos renglones, en el mismo orden.

Con menos de 80x24, todas las teclas siguen andando y se muestra lo que entra. A medida que la ventana se achica:

1. Se van las reglas, los gráficos y el ventilador dibujado.
2. Se van los datos que no son la cifra principal.
3. La cifra gigante pasa a texto.

Lo último que queda es el nombre corto, la Lectura y su unidad. Una Lectura nunca se corta a la mitad: si no entra entera, no se muestra. Las listas dicen cuánto falta de cada lado, y las Limitaciones se resumen en un renglón. Si queda un renglón solo, se ven como un `!` al lado de la Lectura.

### Caracteres

Si ves cuadraditos o signos de pregunta en lugar de los bordes, apretá `g`: pasa a caracteres más simples. Pasa mucho en la consola clásica de Windows 10. Hay tres niveles, y la app recuerda el que dejaste:

| Nivel | Cómo se ve |
|---|---|
| Completo | Con líneas gruesas y esquinas |
| Bloques | Los bordes son bloques. Lo demás no cambia |
| ASCII | Todo se dibuja con signos comunes, como `+`, `-` y `#`. Quedan las tildes, la `ñ` y el `°` |

En ASCII, un símbolo raro en el nombre de un Sensor puede verse como `?`.

### Qué se guarda

La app recuerda qué paneles hay, su orden, su ancho, los Sensores fijados, los que dejaste en las cifras y el nivel de caracteres. Los guarda después de cada cambio, en el registro de Windows de tu usuario. Si para dar el permiso de administrador usás otra cuenta, el acomodo es el de esa cuenta. Las Lecturas nunca se guardan.

Si un Componente o un Sensor guardado no está al abrir, no ocupa lugar, y vuelve al suyo cuando aparece. La excepción es el Sensor de una cifra: si está su Componente pero él no, se ve "Sensor elegido" con "—". `R` olvida también los que no están, pero no cambia el nivel de caracteres.

Si lo guardado está dañado, la app avisa y abre con el acomodo inicial; tu próximo cambio lo reemplaza. Si no lo puede leer o es de una versión más nueva, tampoco lo usa, y no guarda nada hasta que la vuelvas a abrir.

Desinstalar no lo borra. Para borrarlo, cerrá la app y corré:

```powershell
Remove-Item "HKCU:\Software\PCMonitorCLI"
```

Si diste el permiso con otra cuenta, abrí PowerShell como administrador con esa cuenta y corrélo ahí.

## Desarrollo

Hace falta [Rust](https://rustup.rs) estable. Para leer los Sensores de la PC, también el [SDK de .NET](https://dotnet.microsoft.com/download) 10: con él se compila el auxiliar en C#. Correr la app no pide instalar ningún runtime.

```powershell
cargo run    # abre el dashboard con datos falsos; se cierra con q o Ctrl+C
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

Con los datos falsos nunca lo pide. Tampoco lee ni guarda el acomodo; con `real` sí, y es el mismo de la app instalada.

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

### Publicar una versión

1. Cambiá la versión en `Cargo.toml` (y corré `cargo build` para que `Cargo.lock` la tome) y mergealo.
2. Subí la etiqueta `v` más la versión, por ejemplo `v0.1.0`. Si no coinciden, no se arma nada.
3. GitHub Actions corre los tests de los PR y deja la Release en borrador, con el zip, su huella e `instalar.ps1`.
4. Bajá el zip del borrador, probalo en una PC real y recién entonces publicala a mano. `instalar.ps1` no instala desde un borrador ni una versión con sufijo, como `1.0.0-rc.1`: esas se prueban con el zip.

### Probar el instalador

`instalador/probar.ps1` corre el instalador real con un paquete de prueba. Cambia el PATH, crea un usuario y escribe en Program Files, así que solo corre en GitHub Actions, en cada PR. No cubre el pedido de permisos de Windows, que se prueba a mano.

## Licencia

[MIT](LICENSE).
