# PCMonitorCLI

Monitor de hardware para la terminal: muestra en vivo los sensores de la máquina (temperaturas, consumo, ventiladores, cargas) al estilo HWMonitor.

## Hardware

**Componente**:
Una pieza de hardware que se monitorea: CPU, GPU, placa madre, RAM o disco. Puede contener subcomponentes (por ejemplo, el chip Super I/O de la placa madre).
_Avoid_: Dispositivo, hardware, equipo

**Clase de Componente**:
Qué pieza de hardware es un Componente de primer nivel: GPU, CPU, placa madre, RAM, disco u "Otro". La asigna la Fuente de sensores.
_Avoid_: Categoría, tipo de Componente

**Sensor**:
Una magnitud concreta que mide un Componente, como "Temperatura Core 1" o "Ventilador #2".
_Avoid_: Métrica, canal

**Tipo de sensor**:
La clase de magnitud que mide un Sensor, que además fija su unidad: temperatura (°C), consumo (W), ventilador (RPM), control de ventilador (%), carga (%), reloj (MHz), voltaje (V), corriente (A), datos (GB), throughput (MB/s), tiempo (h), timing o nivel (%). Lo que no encaja en ninguno es "Otro" y no tiene unidad.
_Avoid_: Categoría, unidad

**Papel**:
Lo que hace que un Sensor sea uno de los principales de su Componente, como la temperatura, el uso o el ventilador. Lo asigna la Fuente de sensores; si no reconoce el Sensor, queda sin papel.
_Avoid_: Rol, función, importancia

## Datos

**Lectura**:
El valor de un Sensor en un instante dado. Un Sensor detectado puede no tener Lectura.
_Avoid_: Muestra, sample, dato

**Mín / Máx**:
El menor y el mayor valor de Lectura de un Sensor desde que se abrió la app o desde el último reinicio.
_Avoid_: Pico, récord

**Historial**:
Las últimas 60 Lecturas de un Sensor, incluidas las ausentes. Vive solo en memoria y empieza de nuevo junto con el Mín y el Máx.
_Avoid_: Estela, registro, serie

**Fuente de sensores**:
Lo que obtiene las Lecturas del sistema operativo y el hardware; es la pieza intercambiable entre estrategias de captura.
_Avoid_: Backend, proveedor, driver

**Instantánea**:
Todo lo que la Fuente de sensores entrega cuando se le pide: el árbol de Componentes con sus Sensores, sus Lecturas y las Limitaciones vigentes, en un mismo instante. Si un Sensor no está en la Instantánea, no existe en ese momento.
_Avoid_: Snapshot, foto, captura

**Limitación**:
Una causa que impide a la Fuente de sensores leer todos los Sensores, como correr sin permisos de administrador. Se informa junto con las Lecturas para que el usuario sepa por qué faltan datos.
_Avoid_: Aviso, advertencia, error

## Interfaz

**Tablero**:
La vista con la que abre la app: paneles por Componente, solo con sus datos principales.
_Avoid_: Dashboard, inicio, resumen

**Panel**:
El recuadro de un Componente en el Tablero. Si no entra con su ancho, se dibuja más ancho; el del Acomodo no cambia.
_Avoid_: Widget, ventana

**En grande**:
La vista donde un solo Componente ocupa la pantalla, con la Lectura principal en una cifra gigante y su Historial.
_Avoid_: Zoom, detalle, pantalla completa

**Instrumento**:
El dibujo que acompaña a la cifra En grande con otro dato principal del Componente: el ventilador, el gráfico de uso, los bloques de memoria. Cuáles son depende de la clase.
_Avoid_: Indicador, gauge, medidor

**Datos por defecto**:
Los datos principales que se ven En grande al entrar: el de la cifra y los de los Instrumentos. El usuario puede dejar una Cifra elegida en su lugar y volver a ellos.
_Avoid_: Valores iniciales, preferidos

**Acomodo**:
Qué Paneles hay en el Tablero, en qué orden, con qué ancho, qué Sensores tienen fijados y cuál es la Cifra elegida de cada Componente. Lo cambia solo el usuario, nunca el tamaño de la ventana. El inicial es el que se ve al abrir la app mientras no se lo cambie; después, la app recuerda el último.
_Avoid_: Disposición, layout, distribución

**Nivel de caracteres**:
Con qué caracteres se dibuja toda la interfaz: completo, bloques o ASCII. Se guarda junto al Acomodo, pero no es parte de él: volver al inicial no lo cambia.
_Avoid_: Modo, tema, fuente

**Fijado**:
Un Sensor que el usuario sumó al Panel de su Componente, además de los datos principales. Forma parte del Acomodo.
_Avoid_: Favorito, anclado, marcado

**Cifra elegida**:
El Sensor que el usuario dejó como cifra principal de un Componente, en lugar del dato principal. Vale En grande, en su Panel y en su Tarjeta, tenga o no Panel, y ningún otro la reemplaza si le falta la Lectura. Forma parte del Acomodo.
_Avoid_: Cifra fijada, Sensor preferido, favorito

**Explorador**:
La vista con todos los Sensores de la Instantánea, que se filtran por texto, por Tipo de sensor y por Componente.
_Avoid_: Buscador, árbol, lista completa

**Tarjeta**:
El recuadro chico al pie del Tablero, con el número y la Lectura principal de un Componente, o la de su Cifra elegida. Está siempre, tenga o no Panel. Toda la RAM comparte una, y la clase "Otro" no tiene. En una Ventana chica van todas en un solo renglón, mientras haya lugar.
_Avoid_: Placa, ficha

**Ventana chica**:
Una ventana que no llega a 120 columnas o a 34 filas, por chica que sea. Los Paneles se acomodan igual que en una más grande, y las Tarjetas van en un solo renglón. Por debajo de 80x24 muestra menos cosas, pero nunca una Lectura cortada.
_Avoid_: Modo compacto, reducido

**Tira**:
Los uno o dos renglones que ocupa cada Panel del Tablero cuando en la ventana no entra ningún recuadro, con su número y sus primeros datos principales.
_Avoid_: Fila, tarjeta
