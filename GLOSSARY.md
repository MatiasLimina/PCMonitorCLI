# PCMonitorCLI

Monitor de hardware para la terminal: muestra en vivo los sensores de la máquina (temperaturas, consumo, ventiladores, cargas) al estilo HWMonitor.

## Hardware

**Componente**:
Una pieza de hardware que se monitorea: CPU, GPU, placa madre, RAM o disco. Puede contener subcomponentes (por ejemplo, el chip Super I/O de la placa madre).
_Avoid_: Dispositivo, hardware, equipo

**Sensor**:
Una magnitud concreta que mide un Componente, como "Temperatura Core 1" o "Ventilador #2".
_Avoid_: Métrica, canal

**Tipo de sensor**:
La clase de magnitud que mide un Sensor: temperatura, consumo (W), ventilador (RPM), carga (%), reloj (MHz) o voltaje.
_Avoid_: Categoría, unidad

## Datos

**Lectura**:
El valor de un Sensor en un instante dado.
_Avoid_: Muestra, sample, dato

**Mín / Máx**:
El menor y el mayor valor de Lectura de un Sensor desde que se abrió la app.
_Avoid_: Pico, récord

**Fuente de sensores**:
Lo que obtiene las Lecturas del sistema operativo y el hardware; es la pieza intercambiable entre estrategias de captura.
_Avoid_: Backend, proveedor, driver
