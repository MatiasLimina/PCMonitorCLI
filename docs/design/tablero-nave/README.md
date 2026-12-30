# Tablero de nave: diseño aprobado

Diseño de la interfaz de PCMonitorCLI, aprobado el 2026-12-27. Es una maqueta: la app todavía no se ve así.

- **Medio:** aplicación de terminal, dibujada solo con caracteres. Tamaño de referencia, 150x40; anda en cualquiera, y por debajo de 80x24 muestra menos (ver "Por debajo de 80x24").
- **Para verla:** abrir `opcion.html` en el navegador. Responde a las teclas. Vistas directas: `#tablero`, `#grande`, `#grande-ram`, `#lista`, `#explorador`, `#limitacion` y `#80x24`.

| Archivo | Muestra |
|---|---|
| `desktop-1280.png` | Tablero al abrir |
| `grande.png`, `grande-ram.png` | Un Componente en grande |
| `lista.png` | Lista de Sensores abierta |
| `explorador.png` | Todos los Sensores |
| `limitacion.png` | Sin PawnIO |
| `80x24.png` | Ventana chica. El tablero ya no es así: ver "Tablero" |
| `tokens.css` | Colores, medidas y tiempos exactos |
| `taste/` | Análisis de las dos referencias visuales |

## Brief

El usuario pidió un diseño "TOP tier" con aspecto de tablero de nave espacial, paneles que se puedan acomodar y la posibilidad de "poner en grande lo q quiero ver puntualmente en el momento". Se podía repensar todo, sin salir de la terminal.

## Por qué ganó

Se compararon tres direcciones y después dos finalistas. El usuario eligió la A, "Mamparo de fósforo", y pidió: "quiero los colores de la opción C. Ademas de los detalles q hablamos antes". Del resultado salen de él:

- **Los instrumentos:** "Un ventilador que gira y los rpsm + otro panel cn el usage y algun grafico que siga la tematica".
- **Pocos datos al entrar:** "que vengan default ciertos datos q me importan, temp ventilador usage y que los demas sensores se abran de una lista desplegabe para no sobrecargar".
- **La línea de historial:** la eligió entre cuatro opciones, en lugar de un gráfico vertical que no le gustó.

La estructura pesada viene de `taste/consola-industrial/`; los cianes, de `taste/radar-cian/`. Las imágenes originales no se incluyen porque son obra ajena.

## Ficha de oficio

- **Intención:** alguien técnico que juega o compila y mira la terminal de reojo. Quiere saber si algo se calienta y poner esa Lectura en grande sin pensar. Tiene que sentirse como una sala de máquinas en guardia, pesada y despejada, porque se consulta en dos segundos y se vuelve a lo otro.
- **Punto focal:** una sola cifra encendida en amarillo, la del panel enfocado o la del panel en grande. Las cifras de los otros paneles quedan en el tono apagado de su Tipo, porque así el ojo sabe a dónde ir y ningún panel parece vacío.
- **Profundidad:** cambios de superficie, sin sombras. La chapa es estructura y el grafito es dato, porque en una terminal el color de fondo es la única "altura" que existe.
- **Superficies:** grafito frío para los datos y chapa cálida para vigas, placas y teclas, porque los dos materiales se separan aun con el mismo cian encima. El espacio libre es grafito abierto, sin caja, porque enmarcarlo lo convertiría en otro panel.
- **Espaciado:** la unidad es la celda de 8x16 px. Las filas van juntas y el aire va entre bloques, porque los números se comparan en columna, pero el tablero se mira de lejos.

## Colores

El color dice qué Tipo de sensor es. Nunca indica peligro, y la ayuda (`?`) lo explica. Los tokens están una sola vez, en `:root`, y el código los lee de ahí.

| Token | Color | Uso | Contraste en grafito / chapa |
|---|---|---|---|
| `--grafito` | `#080c0e` | fondo de datos y espacio libre | |
| `--chapa` | `#28261c` | vigas, cabecera, placas y teclas | |
| `--fila-activa` | `#142326` | fila elegida y pista de las reglas frías | |
| `--pista-calor` | `#2b1a0d` | pista de las reglas cálidas y banda de Limitación | |
| `--sombra-calor`, `--sombra-frio` | `#4a270f`, `#143f42` | sombra de la línea de historial, decorativa | |
| `--fosforo-vivo` | `#f0b445` | cifra protagonista, su cursor y la Limitación | 10,6 / 8,2 |
| `--ambar-calor` | `#d9822b` | Temperatura, Carga y Consumo | 6,7 / 5,2 |
| `--ambar-riel` | `#b35d1b` | regla cálida y tramo medio | 4,2 / 3,3 |
| `--ambar-trazo` | `#9c4d15` | tramo viejo y cifra apagada | 3,3 / solo en grafito |
| `--cian-vivo` | `#1bdcdf` | los demás Tipos de sensor | 11,6 / 8,9 |
| `--cian-foco` | `#269ea1` | aspas y tramo medio frío | 6,1 / 4,7 |
| `--cian-viga` | `#20878a` | vigas y regla fría | 4,6 / 3,5 |
| `--cian-marco` | `#197679` | tramo viejo frío y cifra apagada | 3,7 / solo en grafito |
| `--cian-riel` | `#1d6b6e` | aro del ventilador chico | 3,2 / solo en grafito |
| `--tinta-fria` | `#8fe3e4` | títulos y texto principal | 13,4 / 10,3 |
| `--tinta-apoyo` | `#5ebdc0` | nombres de Sensores y viga del foco | 8,9 / 6,9 |
| `--ciego` | `#7b9c9e` | unidades, Mín, Máx y "sin Lectura" | 6,6 / 5,1 |
| `--tinta-mando` | `#e4d4b7` | teclas y avisos, neutro | 13,5 / 10,4 |


## Tablero

- Carriles de 12 columnas. Un panel ocupa un tercio, la mitad, dos tercios o todo el ancho; el que no entra pasa a la fila de abajo. Los bordes se comparten y las juntas salen solas.
- Abre como el boceto: GPU en un tercio, CPU en la mitad, y el resto libre.
- El diseño de un panel depende de su tamaño, nunca del foco. Al enfocar se enciende la cifra y aparece el ventilador chico, si hay lugar; ninguna fila se mueve.
- El foco se ve por el título invertido con `►`, la viga más clara y la cifra encendida.
- Los paneles se acomodan en cualquier tamaño, y ningún cambio se rechaza por falta de lugar (#75). Reemplaza a la forma de `80x24.png`, con un Componente arriba y los otros en tiras.
  - **A lo alto:** se ven las filas que entran enteras. El tablero se desplaza por tandas para mostrar la del elegido, así los paneles no se corren con cada cambio de foco. La viga de abajo dice cuántos quedan: `↑ 2 más   ↓ 4 más`.
  - **A lo ancho:** un panel ocupa al menos 36 columnas. Si con su ancho no llega, se dibuja más ancho; si al lado no entra otro, ocupa toda la fila. El ancho elegido no cambia.
  - **Por debajo de 120x34:** cada panel conserva su cifra dibujada, y por eso entran menos a la vez. Las tarjetas van en un renglón.

## Por debajo de 80x24

La maqueta no llega a estos tamaños; la app sí. Ninguna vista pide agrandar la ventana y todas las teclas andan. El ancho y el alto se resuelven por separado: una ventana angosta y alta aprovecha el alto.

- **Orden al achicar:** primero se van las reglas, los gráficos y el ventilador dibujado; después, los datos que no son la cifra principal; al final, la cifra gigante pasa a texto. Lo último que queda es el nombre corto, la Lectura y su unidad.
- **Lecturas:** nunca cortadas. Si una no entra entera, no se muestra o pasa a una forma más corta.
- **Tablero:** con 36 columnas o más, los paneles que entren, al menos el elegido. Con menos ancho o muy poco alto, un renglón por panel.
- **En grande:** en una ventana angosta y alta, los instrumentos van debajo de la cifra.
- **Listas y ayuda:** dicen cuánto falta de cada lado y se recorren.
- **Limitaciones:** completas si dejan lugar para las Lecturas; si no, en un renglón. Si la ventana tiene un renglón solo, un `!` al lado de la Lectura.

## En grande

| Componente | Cifra | Instrumentos |
|---|---|---|
| GPU | Temperatura | Ventilador #1 y Carga |
| CPU | Temperatura | Ventilador del CPU ("lo mide el Super I/O") y Carga |
| Placa | Ventilador del CPU | Ventiladores de gabinete y siete temperaturas |
| RAM | Porcentaje en uso | GB ocupados y libres; un bloque es 1 GB |
| Disco | Temperatura | Throughput de lectura y de escritura |

- **Lista:** cerrada al entrar, en el renglón `▸ 94 Sensores más`. `s` o `↓` la abre sobre los instrumentos. `Enter` pone el Sensor en la cifra; `Esc` cierra sin cambiar nada.
- **Volver a los datos por defecto:** `0`, escrito en la viga apenas la cifra cambia. También encabezan la lista. La elección queda puesta también en el tablero y en la tarjeta, y se guarda (#78; antes se olvidaba al salir).
- **Ventilador:** 10 cuadros por segundo y 2,4 radianes por segundo a 1900 RPM, proporcional. En 0 queda quieto y dice "detenido". Sin Lectura no hay aspas: hay "—". `v` lo frena, y con movimiento reducido no gira.
- **Historial de la cifra:** una línea con sombra, de izquierda a derecha, entre el Mín y el Máx de la sesión; muestra hasta 60 Lecturas. El usuario la eligió en lugar de la cascada vertical, que no le gustó. Reemplaza también la regla en esa vista, porque ya rotula Mín y Máx. Si no hay lugar, queda la regla sola. Una Lectura ausente corta la línea.
- **Gráfico:** una columna por segundo, y rotula las que dibuja ("últimos 41 s"). Los porcentajes van de 0 a 100; el resto, de 0 a su Máx.
- **Si la cifra es la Carga,** el gráfico muestra la temperatura, para no repetir el dato.
- **Una cosa animada por pantalla:** solo gira un ventilador. En la placa, el del gabinete #1. Al agrandar, el marco crece en dos cuadros.

## Sin PawnIO

Si falta la temperatura del CPU, la cifra pasa a la Carga y lo dice. Lo que no se puede leer queda con "— falta PawnIO", en tamaño de texto. El conteo sale de los datos: 240 menos 157 da 83. Incluye cuatro Sensores de RAM (disponible y memoria virtual) porque se supone que Windows los da sin el driver. Hay que confirmarlo con la Fuente de sensores real.

## Teclas

| Tecla | Qué hace |
|---|---|
| `1` a `5` | Trae o enfoca el Componente; otra vez, lo agranda |
| `Tab`, flechas | Eligen panel; en grande, `Tab` y `← →` cambian de Componente |
| `<` `>`, `Alt+← →` | Mueven el panel. La barra muestra `<` `>` porque Windows Terminal puede quedarse con `Alt+← →` |
| `+` `-` | Cambian su ancho |
| `n`, `d`, `u` | Suma, quita, deshace |
| `Enter`, `Esc` | Agranda; vuelve |
| `s`, `0`, `v` | En grande: lista, datos por defecto, frenar el ventilador |
| `/`, `p` | Explorador; fijar un Sensor en su panel |
| `r`, `?`, `q` | Reinicia Mín y Máx, ayuda, salir |

Solo de la maqueta, y solo en la ayuda: `t` Limitación, `f` ventilador en 0 RPM o sin Lectura, `w` 80x24. `g`, caracteres, pasó a la app.

## Windows 10 clásico (tecla `g`)

| Caracteres | Nivel 1, bloques | Nivel 2, ASCII |
|---|---|---|
| Vigas `━┃┏┓┗┛┣┫┳┻╋` | `▄ ▌ █` | `- \| +` |
| Bisel de las placas `▗▖▝▘` | `▄ ▀` | sin bisel |
| Cifras `█▀▄` | igual | `#`; en la talla chica, `_ \|` |
| Aspas, línea y gráfico | igual | `#` lo claro, `+` lo oscuro |
| Regla y memoria `░▒▓·` | igual | `- - =` y `.` |
| `▸ ▾` | `► ▼` | `> v` |
| `↑↓←→►■—` | igual | `^ v < > > * -` |

No hay braille. El nivel ASCII conserva tildes, `ñ` y `°`. En ASCII el ventilador se reconoce peor que en los otros niveles.

## Verificación

La maqueta se probó en Chrome con teclas reales. El script de prueba no se guardó en el repo.

- 129 comprobaciones bien, 0 mal; 0 errores de consola; 9.472 filas medidas con el ancho exacto.
- 213 disposiciones de 0 a 5 paneles, con y sin Limitación: vigas cerradas, nada pisado ni cortado.
- Los 241 lugares de las cinco listas, puestos uno por uno en la cifra.
- Ningún texto bajo 4,5:1 ni trazo informativo bajo 3:1. El bisel de las placas es decorativo y queda afuera.
- También se recorrieron 100x30, 120x34, 132x43 y 190x50.

**No probado:** una terminal real, la consola de Windows 10 y un lector de pantalla.

## Para decidir o resolver al construir

1. **`Alt+← →`:** Windows Terminal usa esa combinación para pasar entre sus propios paneles. Si el usuario divide la ventana, puede no llegar a la app; por eso existen `<` y `>`.
2. **Historial:** la línea de la cifra y los gráficos necesitan 60 Lecturas por Sensor. La app hoy no las guarda.
3. **Redibujo:** la app se refresca cada 1 s. El giro pide 10 cuadros por segundo, solo mientras haya un ventilador a la vista.
4. **Vínculo del CPU con su ventilador:** no viene de la Fuente de sensores; hay que definir cómo se reconoce.
5. **Persistencia:** la disposición vive solo en la sesión.
6. **Umbrales:** no hay ninguno.
7. **Windows 10:** detección automática o tecla manual.

## Handoff

- **Tokens:** la app no tiene design system. `tokens.css` es la fuente de los valores; en ratatui pasan a constantes RGB. Los del marco de ventana no se construyen.
- **Tipografía:** la pone la terminal. No depender de ligaduras ni de braille. Los tamaños grandes son cifras dibujadas con bloques; la negrita marca títulos y valores.
- **Tamaños:** tarjetas completas desde 120x34; por debajo, en un renglón. Desde 80x24 para abajo se van soltando cosas. La celda no es siempre 8x16, así que el ventilador puede verse algo ovalado en otras fuentes.
- **Color:** la paleta pide color de 24 bits. Falta definir qué pasa en una terminal con menos colores.
- **Foco:** siempre visible sin depender del color: título invertido y `►`.
- **Movimiento:** un solo ventilador por pantalla. `v` lo frena. Falta definir cómo lee la app la preferencia de movimiento reducido de Windows, que en la maqueta sale del navegador.
- **Assets:** ninguno.

| Estado o caso borde | Qué se ve |
|---|---|
| Sin Lectura | "—", nunca un cero; la línea de historial se corta |
| Ventilador en 0 RPM | Aspas quietas y "detenido" |
| Ventilador sin Lectura | Sin aspas, "—" |
| Limitación | Banda fija arriba, conteo real y "falta PawnIO" en cada dato ausente |
| Tablero vacío | Aviso y teclas `1` a `5` para traer un Componente |
| Filtro sin resultados | Lo dice en el explorador, sin tabla vacía |
| Poco lugar para la línea | Queda la regla con Mín y Máx |
| Quitar un panel | `u` lo devuelve |

Lo que queda abierto está en "Para decidir o resolver al construir".
