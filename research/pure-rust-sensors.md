# Qué se puede leer en Windows sin LibreHardwareMonitorLib, solo con Rust

Issue: MatiasLimina/PCMonitorCLI#4 (wayfinder:research). Fecha: 2026-12-10.
PC de referencia: Gigabyte B550M AORUS ELITE, AMD Ryzen 7 3700X (Zen 2), NVIDIA GTX 1660 SUPER (driver 610.88), Windows 11. Discos: 2 SSD SATA (Gigabyte GP-GSTFS31120GNTD, Kingston SA400S37960G) y 1 HDD SATA (ST1000DM010). **No hay NVMe** en la máquina.

## Respuesta corta

- **Trivial en Rust puro, sin admin ni driver propio:** todo lo de la GPU NVIDIA (vía NVML), carga y frecuencia de CPU, RAM, red, discos como uso/espacio.
- **Posible en Rust puro pero con matices:** temperatura de discos (NVMe y SATA vía `DeviceIoControl`). En la máquina de referencia son todos SATA, así que aplica la ruta SMART/ATA, más artesanal y no verificada sin admin.
- **Imposible sin driver de kernel:** temperatura Tctl/Tdie y consumo de la CPU Zen 2, y ventiladores/voltajes del Super I/O de la placa. Es el hueco real que justifica LHM.
- **Cambia el panorama:** el driver que LHM usa hoy para ese hueco es PawnIO, que se puede hablar desde Rust con `DeviceIoControl` (hay un port de referencia en el crate `cpu-temp`). "Sin LHM" no obliga a "sin driver": obliga a reimplementar en Rust los módulos de lectura de LHM sobre PawnIO.

## 1. Crates y qué cubren de verdad en Windows

| Crate | Qué da en Windows | Fuente |
|---|---|---|
| `sysinfo` 0.40.5 | Componentes (temperaturas) leyendo WMI `root\WMI` clase `MSAcpi_ThermalZoneTemperature`, propiedad `CurrentTemperature` (décimas de Kelvin). No lee Tctl/Tdie ni ventiladores. | https://docs.rs/sysinfo/latest/sysinfo/struct.Components.html y https://github.com/GuillaumeGomez/sysinfo/blob/main/src/windows/component.rs |
| `nvml-wrapper` 0.13.0 | Envoltorio seguro de NVML. Carga la librería dinámicamente con `libloading` 0.8.1 (no linkea en build). Métodos: `temperature`, `power_usage`, `fan_speed(fan_idx)`, `utilization_rates`, `clock_info`, `max_clock_info`. | https://docs.rs/nvml-wrapper/latest/nvml_wrapper/device/struct.Device.html y https://docs.rs/crate/nvml-wrapper/latest/source/Cargo.toml |
| `windows` / `windows-sys` | Bindings oficiales de Win32: `CreateFileW`, `DeviceIoControl`, IOCTLs de almacenamiento. Base para discos y para hablar con un driver. | https://docs.rs/crate/windows/ |
| `wmi` | Consultas WMI/CIM desde Rust. WMI no expone sensores reales en esta máquina (sección 7). | no verificado en docs.rs en esta sesión |
| `cpu-temp` 0.1.0 | Port a Rust de la clase `PawnIo` de LHM: abre `\\?\GLOBALROOT\Device\PawnIO`, carga módulos y ejecuta funciones. Único precedente que encontré. Poca madurez (0.1.0). | https://docs.rs/crate/cpu-temp/0.1.0/source/src/pawnio/mod.rs |

No encontré un crate `pawnio` dedicado ni un crate que lea Tctl/Tdie o RAPL de AMD de forma completa.

## 2. GPU NVIDIA vía NVML

`nvml.dll` viene con el driver: está en `C:\Windows\System32\nvml.dll` en esta máquina (también `nvapi64.dll`). `nvml-wrapper` la carga en runtime, así que si falta se obtiene un error manejable.

| Tipo de sensor | Método de `nvml-wrapper` | Nota |
|---|---|---|
| Temperatura | `Device::temperature` | |
| Potencia | `Device::power_usage` | NVML la da en milivatios. |
| Ventilador | `Device::fan_speed(idx)` | Porcentaje de la velocidad pedida, no RPM. |
| Carga | `Device::utilization_rates` | GPU y memoria, en %. |
| Reloj | `Device::clock_info` / `max_clock_info` | MHz. |

Verificación local sin admin con `nvidia-smi` (usa NVML): 61 C, 84.35 W, ventilador 59 %, carga 54 %, reloj gráficos 1935 MHz, memoria 7000 MHz. Los 5 Tipos de sensor existen en la 1660 SUPER y no pidieron privilegios.

Referencia de API C: https://docs.nvidia.com/deploy/nvml-api/ (no pude abrir la subpágina de queries; las unidades de la tabla salen de la API conocida y del `nvidia-smi` local, confirmarlas al implementar).

## 3. Discos

- **NVMe:** Microsoft documenta `IOCTL_STORAGE_QUERY_PROPERTY` con `StorageDeviceTemperatureProperty` / `StorageAdapterTemperatureProperty` (devuelve `STORAGE_TEMPERATURE_DATA_DESCRIPTOR`, temperatura en C con signo), o con `StorageDeviceProtocolSpecificProperty` + `NVMeDataTypeLogPage` + `NVME_LOG_PAGE_HEALTH_INFO` (log SMART/Health, temperatura en Kelvin). Todo por `DeviceIoControl` sobre el handle del disco, driver in-box `StorNVMe.sys`. Es Rust puro con `windows`. Fuente: https://learn.microsoft.com/en-us/windows/win32/fileio/working-with-nvme-devices
- **SATA/ATA (el caso de esta PC):** SMART legacy por `SMART_RCV_DRIVE_DATA` con `SENDCMDINPARAMS` (comando SMART_CMD, 512 bytes de atributos). La temperatura sale de un atributo SMART (típicamente 0xC2 o 0xBE; esos IDs son convención y no los verifiqué contra una fuente primaria). Fuente de la IOCTL: https://learn.microsoft.com/previous-versions/windows/hardware/drivers/ff566206(v=vs.85) . `StorageDeviceTemperatureProperty` en SATA depende del driver y no lo verifiqué.
- **Admin:** no pude confirmar con fuente primaria si abrir el disco para SMART exige admin. Dato local relacionado: `Get-StorageReliabilityCounter` (expone temperatura/desgaste) devuelve "Acceso denegado" sin admin en esta máquina. Pendiente de spike.
- LHM tiene su propia capa (`ISmart.cs`, `SmartAttribute.cs`, `StorageDevice.cs`): https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/tree/master/LibreHardwareMonitorLib/Hardware/Storage

## 4. CPU AMD Zen 2: temperatura y consumo

No hay API pública de Windows para esto: hay que leer registros de hardware, y eso exige un driver de kernel. Lo que hace LHM en `Amd17Cpu.cs` (https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/Hardware/Cpu/Amd17Cpu.cs):

- **Tctl/Tdie:** lectura SMN del registro `0x00059800` (`F17H_M01H_THM_TCON_CUR_TMP`); temperatura en bits [31:21] (resolución 0,125 C). Si `TEMP_RANGE_SEL` (0x80000) o `TJ_SEL` (0x30000) están activos se resta 49. Los offsets por modelo aplican solo por nombre (1600X/1700X/1800X, 2700X, Threadripper); para el 3700X el offset es 0, así que Tctl y Tdie salen iguales.
- **Temperaturas por CCD:** `0x00059954` (familia 17h modelo 70h, que cubre Matisse/3700X).
- **Consumo (estilo RAPL):** MSR `0xC0010299` (unidad de energía, ESU en bits [12:8]), `0xC001029B` (energía del paquete), `0xC001029A` (por núcleo). Potencia = delta de energía x unidad / delta de tiempo, con manejo de overflow de 32 bits.
- **Relojes/voltaje:** MSR `0xC0010293` (estado P), APERF/MPERF `0xC00000E8`/`0xC00000E7`; voltaje por SVI2 en `0x0005A000`.
- Acceso vía `HardwareDriver.Instance.CreateAmdFamily17()` con `ReadMsr` y `TryReadSmn`, con mutex sobre el bus PCI. Todo pasa por un driver.

### Qué driver

- **WinRing0** (`WinRing0x64.sys`): Microsoft Defender lo marca como `VulnerableDriver:WinNT/Winring0`; Microsoft dice que la detección es válida (CVE-2020-14979) y lista como afectadas HWiNFO, Libre Hardware Monitor, MSI Afterburner, OpenRGB, ZenTimings, entre otras. Fuente: https://support.microsoft.com/en-us/windows/security/threat-malware-protection/microsoft-defender-antivirus-alert-vulnerabledriver-winnt-winring0 . La blocklist de drivers vulnerables de Microsoft (WDAC) se activa con HVCI o modo S: https://support.microsoft.com/kb/5020779 . No conviene depender de WinRing0 en una app nueva.
- **PawnIO** (namazso): driver de kernel "scriptable" firmado, GPL-2.0 con excepción para programas que lo usan solo por su interfaz IOCTL; los módulos oficiales (repo PawnIO.Modules, LGPL-2.1) corren dentro del driver. Módulos relevantes: `AMDFamily17`, `RyzenSMU`, `LpcIO`, `IntelMSR`, `Nvidia`, `SmbusPIIX4`. Fuentes: https://github.com/namazso/PawnIO , https://pawnio.eu/ , https://github.com/namazso/PawnIO.Modules . LHM lo ofrece como driver seleccionable (`HardwareDriverKind.PawnIo`): https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/README.md
- **Cómo se habla desde Rust:** el port `cpu-temp` abre `\\?\GLOBALROOT\Device\PawnIO` con `CreateFileW` y usa `DeviceIoControl` con `DEVICE_TYPE = 41394 << 16`, `IOCTL_PIO_LOAD_BINARY = 0x821 << 2` (carga el `.bin` del módulo) e `IOCTL_PIO_EXECUTE_FN = 0x841 << 2` (ejecuta una función con nombre de hasta 31 bytes más argumentos u64). Detecta la instalación por el registro (`...\Uninstall\PawnIO`). Fuente: https://docs.rs/crate/cpu-temp/0.1.0/source/src/pawnio/mod.rs
- **Requisitos:** el usuario instala PawnIO (`PawnIO_setup.exe`) y la app corre como administrador (LHM: "Some sensors require administrator privileges"). Esta sesión corrió sin admin y sin PawnIO (no hay servicio `PawnIO` ni `WinRing0*`).
- No encontré documentación primaria de los nombres de función de los módulos (el wiki del repo de módulos no fue accesible); hay que leer los `.p` fuente o el código C# de LHM.

## 5. Ventiladores y voltajes del Super I/O

Los chips Super I/O (Nuvoton NCT, ITE IT87, Winbond, Fintek) se acceden por puertos de E/S `0x2E/0x2F` y `0x4E/0x4F` (LHM `LpcIO.cs`: https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/Hardware/Motherboard/Lpc/LpcIO.cs). Windows no expone puertos de E/S a modo usuario, así que necesita driver (hoy, el módulo `LpcIO` de PawnIO; en `LpcIO.cs` solo vi una abstracción `LpcPort`, no pude confirmar el backend). LHM detecta qué chip tiene la placa y usa un driver por chip (`Nct677X`, `IT87XX`, `W836XX`, `F718XX`), con fórmulas de escala de voltaje por placa.

Placa de referencia: Gigabyte B550M AORUS ELITE. No verifiqué qué chip trae. LHM además llama a `HardwareDriver.Instance` para el EC de Gigabyte. Es el tramo más costoso de reimplementar (tablas de registros por chip, escalas por placa) y el mayor argumento a favor de LHM.

## 6. Carga y frecuencia de CPU, memoria, red

- `sysinfo` cubre uso de CPU, frecuencia (aproximada), memoria, discos, red y procesos en Windows sin admin.
- Frecuencia real por núcleo: contadores PDH (`\Processor Information(*)\% Processor Frequency`). `Get-Counter` falló en esta máquina con error `c0000bb8` (contadores de rendimiento dañados), pero `Win32_Processor` sí devolvió `CurrentClockSpeed` y `LoadPercentage`. Es un problema local; reverificar PDH.

## 7. Verificación local en la PC de referencia (sin admin, sin instalar nada)

| Comprobación | Resultado |
|---|---|
| `MSAcpi_ThermalZoneTemperature` (lo que usa `sysinfo`) | "Acceso denegado" sin admin. Sin admin, `sysinfo::Components` queda vacío aquí. Además sería una zona ACPI genérica, no Tctl. |
| `Win32_Fan`, `Win32_TemperatureProbe` | Sin instancias. |
| `Win32_PerfFormattedData_Counters_ThermalZoneInformation` | 1 instancia (zona ACPI genérica). |
| `Get-StorageReliabilityCounter` | "Acceso denegado" sin admin. |
| `Win32_Processor` | `CurrentClockSpeed` y `LoadPercentage` disponibles. |
| `nvidia-smi` (NVML) | Temperatura, potencia, ventilador, carga y relojes disponibles sin admin. |
| Sesión | No elevada; PawnIO y WinRing0 no instalados. |

## 8. Conclusión: Rust puro vs hueco que justifica LHM

| Tipo de sensor / Componente | ¿Rust puro? | Cómo |
|---|---|---|
| GPU NVIDIA: temperatura, potencia, ventilador (%), carga, relojes | **Sí** | `nvml-wrapper` + `nvml.dll` del driver |
| CPU: carga, frecuencia aproximada | **Sí** | `sysinfo` / PDH |
| RAM, red, uso de discos | **Sí** | `sysinfo` |
| Temperatura de disco NVMe | **Sí** (no hay NVMe en esta PC, no probado) | `IOCTL_STORAGE_QUERY_PROPERTY` con crate `windows` |
| Temperatura/SMART de discos SATA | **Sí**, admin a verificar | `SMART_RCV_DRIVE_DATA` / query property |
| CPU Zen 2: temperatura Tctl/Tdie y por CCD | **Con driver** | PawnIO `AMDFamily17` (SMN `0x59800`) |
| CPU Zen 2: consumo de paquete/núcleos | **Con driver** | PawnIO (MSR `0xC001029B` / `0xC001029A`) |
| CPU: voltaje y relojes por núcleo reales | **Con driver** | PawnIO (MSR / SVI2 `0x5A000`) |
| Placa: ventiladores (RPM) y voltajes | **Con driver** | PawnIO `LpcIO` + lógica por chip Super I/O |
| Placa: temperaturas de chipset/VRM | **Con driver** | Super I/O + EC Gigabyte |
| Temperatura vía WMI `MSAcpi_ThermalZoneTemperature` (lo que usa `sysinfo`) | **No** (inútil aquí) | Denegado sin admin; zona ACPI genérica |
| Ventiladores/voltajes vía WMI `Win32_Fan` | **No** | Sin datos |

"Con driver" en Rust puro es posible si se escribe el transporte PawnIO (corto, hay precedente) **y** se reimplementan las lecturas que hoy hace LHM en C#. Lo difícil no es hablar con el driver sino las tablas de registros y fórmulas por chip, placa y modelo de CPU.

## Preguntas abiertas

1. Confirmar con un spike si SMART/temperatura de discos SATA funciona con y sin admin en esta PC.
2. Qué chip Super I/O trae la B550M AORUS ELITE y si el módulo `LpcIO` de PawnIO lo cubre.
3. Nombres y firmas de las funciones de los módulos PawnIO `AMDFamily17` y `LpcIO` (leer los `.p` en PawnIO.Modules).
4. Si se acepta como requisito instalar PawnIO (instalador aparte, requiere admin) o la app debe ser autocontenida.
