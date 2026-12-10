# Cómo funciona hoy LibreHardwareMonitorLib (LHM)

Investigación del issue #2. Fecha: 2026-12-10. Las afirmaciones citan fuente primaria; lo que es inferencia propia está marcado como **(inferencia)**.

## Resumen

- LHM sigue vivo (último push 2026-12-10, licencia MPL-2.0). Última versión estable: **0.9.6** (2026-02-14). Hay builds `0.9.7-preNNN` en NuGet y `master` ya integró un driver nuevo (HAWK).
- **WinRing0 ya no se usa desde 0.9.5.** La estable 0.9.6 usa **PawnIO** y exige instalarlo aparte. `master` (post 0.9.6) suma **HAWK** como driver alternativo y, por defecto del enum, como driver por omisión.
- Admin: necesario para los sensores que pasan por el driver (CPU AMD, placa/Super I/O). La lectura NVIDIA va por NVAPI/NVML.
- Zen 2 está soportado explícitamente (`Amd17Cpu`, modelo `0x71` = Zen 2, el 3700X). La GTX 1660 SUPER está cubierta por `NvidiaGpu`.

## 1. API pública

Fuentes: [README](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/README.md), [Computer.cs](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/Hardware/Computer.cs), [IHardware.cs](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/Hardware/IHardware.cs), [ISensor.cs](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/Hardware/ISensor.cs).

**Recorrido (Componentes -> Sensores):**
- Se crea `Computer` con flags `IsCpuEnabled`, `IsGpuEnabled`, `IsMemoryEnabled`, `IsMotherboardEnabled`, `IsControllerEnabled`, `IsNetworkEnabled`, `IsStorageEnabled`, `IsPowerMonitorEnabled` (también existen `IsBatteryEnabled` e `IsPsuEnabled`).
- `computer.Open()` inicializa; `computer.Hardware` es la lista de Componentes (`IHardware`); cada uno tiene `SubHardware` (recursivo) y `Sensors` (`ISensor[]`).
- `IHardware`: `HardwareType`, `Name`, `Identifier`, `Parent`, `Sensors`, `SubHardware`, `Update()`, `GetReport()`, eventos `SensorAdded`/`SensorRemoved`, `Properties`.
- `computer.Close()` al terminar.

**Refresco de Lecturas:**
- Las Lecturas **no se actualizan solas**: hay que llamar `hardware.Update()`. El README usa un `IVisitor` (`UpdateVisitor`) con `computer.Accept(visitor)` que llama `Update()` en cada Componente y subcomponente; `computer.Traverse(visitor)` recorre todos los grupos.
- `ISensor`: `Name`, `SensorType`, `Value` (`float?`, null si no hay lectura), `Min`, `Max` (con `ResetMin/ResetMax`), `Values` + `ValuesTimeWindow` (historial), `Identifier`, `Index`, `IsDefaultHidden`, `Control` (control de ventiladores), `Parameters`.
- La lista de Componentes/Sensores puede cambiar en caliente (eventos `SensorAdded`/`SensorRemoved`, `HardwareAdded`): no asumir una lista fija.

**Tipos de sensor (`SensorType`, 20 valores):** Voltage (V), Current (A), Power (W), Clock (MHz), Temperature (°C), Load (%), Frequency (Hz), Fan (RPM), Flow (L/h), Control (%), Level (%), Factor (1), Data (B), Throughput (B/s), TimeSpan (s), Timing (ns), Energy (mWh), Noise (dBA), Conductivity (µS/cm), Humidity (%). Fuente: ISensor.cs.

**Tipos de Componente (`HardwareType`):** Motherboard, SuperIO, Cpu, Memory, GpuNvidia, GpuAmd, GpuIntel, Storage, Network, Cooler, EmbeddedController, Psu, Battery, PowerMonitor. Fuente: [HardwareType.cs](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/Hardware/HardwareType.cs).

## 2. Driver de kernel

Fuentes: [README (Used kernel drivers)](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/README.md), [HardwareDriver.cs](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/KernelDriver/HardwareDriver.cs), [issue #2075](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/issues/2075), [PR #2666](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/pull/2666), [release v0.9.5](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases/tag/v0.9.5).

**Historia:**
- Hasta 0.9.4 se usaba un driver derivado de WinRing0 (`LibreHardwareMonitor.sys`). Defender lo marca como `VulnerableDriver:WinNT/Winring0` y lo pone en cuarentena (issue #2075, reporte de nov-2025).
- Un mantenedor responde en #2075: "From 0.9.5 the underlying driver has been changed so Windows Defender should not notify anymore." El `csproj` de v0.9.6 embebe módulos `Resources\PawnIo\*.bin`.
- La release 0.9.5 trae un aviso: soporte AMD Family 10h temporalmente deshabilitado.

**Estado actual:**
- **v0.9.6 (estable, NuGet)**: solo **PawnIO**. La app WinForms trae un instalador de PawnIO; **una app que consume la librería tiene que instalar PawnIO por su cuenta**. La lib detecta la versión leyendo `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO` y abre `\\?\GLOBALROOT\Device\PawnIO` ([PawnIo.cs](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/KernelDriver/PawnIo/PawnIo.cs)).
- **master (post 0.9.6; PR #2666 mergeado 2026-12-09)**: dos drivers seleccionables: **HAWK** (`BlackSharp.Driver`, driver de kernel que la propia librería extrae, valida por hash, registra como servicio on-demand y arranca) y **PawnIO**. API: `HardwareDriver.Kind = HardwareDriverKind.Hawk | PawnIo` antes de `Computer.Open()`, o `computer.SwitchHardwareDriver(...)`. En el código, `CreateDriver` devuelve HAWK salvo que `Kind == PawnIo`, y `Hawk` es el valor 0 del enum, o sea que HAWK es el default. Hay que cerrar toda sesión antes de cambiar de driver.
- HAWK es **nuevo** (merge un día antes de esta investigación) y no está en ninguna release estable; solo en builds `0.9.7-pre*` / master. README de [BlackSharp.Driver](https://github.com/Blacktempel/BlackSharp.Driver): "Production distributions should use a properly signed HAWK binary" (hay docs de test-signing y attestation-signing; release 1.0.0 del 2026-12-04). **No verifiqué** si el binario HAWK incluido está firmado por Microsoft (el README menciona `HAWK_SIGNED.VERSION`, "the Microsoft-signed HAWK bundled in the release"): confirmarlo antes de depender de él.

**PawnIO (driver de terceros, namazso):**
- Sitio: [pawnio.eu](https://pawnio.eu): instalador `PawnIO_setup.exe` ([PawnIO.Setup releases](https://github.com/namazso/PawnIO.Setup/releases), último 2.2.0, 2026-03-15; el instalador tiene modo CLI/silencioso y en silencioso devuelve `ERROR_SUCCESS_REBOOT_REQUIRED` si hace falta reinicio). Edición "Official" firmada digitalmente y "Unrestricted" sin firma (se elige en el instalador). El sitio no habla de WHQL, blocklist ni HVCI.
- Licencia del driver: GPL v2+ con excepción para módulos que se comunican solo por la interfaz IOCTL ([repo](https://github.com/namazso/PawnIO)); [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules) es LGPL-2.1. Una app que solo habla con el driver instalado aparte queda, **(inferencia, no asesoría legal)**, dentro de esa excepción.
- Riesgo operativo: issue [#2483](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/issues/2483) (abierto): el PawnIO 2.1.0 embebido provoca boot loop en Win10 LTSC 2019; el título pide pasar a 2.2.0.

**Lista de drivers vulnerables de Microsoft:**
- Desde Windows 11 2022 la blocklist está **activada por defecto** y además se aplica con HVCI / Smart App Control / modo S; se actualiza trimestralmente y por Windows Update ([Microsoft Learn](https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules)). La página no lista nombres en el texto (la lista va en un XML descargable), así que **no pude confirmar desde ella** que WinRing0 esté bloqueado; la evidencia es la detección de Defender en #2075.
- **(inferencia)** Un driver tipo WinRing0 en Win 11 moderno termina bloqueado o en cuarentena: descartado. PawnIO y HAWK no aparecen en lo que leí como bloqueados, pero ninguna fuente primaria afirma compatibilidad con la blocklist/HVCI; hay que probarlo en la PC de referencia (con Memory integrity activa y sin activar).

## 3. Requisitos

Fuentes: [LibreHardwareMonitorLib.csproj](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/LibreHardwareMonitorLib.csproj), [README](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/README.md), [NuGet 0.9.6 nuspec](https://api.nuget.org/v3-flatcontainer/librehardwaremonitorlib/0.9.6/librehardwaremonitorlib.nuspec), [nuget.org](https://www.nuget.org/packages/LibreHardwareMonitorLib/).

- **Paquete NuGet:** `LibreHardwareMonitorLib` 0.9.6 (estable); existen prereleases `0.9.7-preNNN`.
- **Target frameworks:** 0.9.6 = `net472; netstandard2.0; net8.0; net9.0; net10.0`. master = `net472; netstandard2.0; net10.0; net11.0` (se quitaron net8/net9). README de master: Framework 4.7.2 y 4.8.1, .NET Standard 2.0, .NET 10, .NET 11.
- **Plataformas:** x64, x86, ARM64 (HAWK documentado solo para Windows x64).
- **Dependencias (0.9.6):** DiskInfoToolkit, HidSharp, RAMSPDToolkit-NDD, System.Management, System.Threading.AccessControl, System.IO.Ports. master pasó a paquetes `BlackSharp.*`.
- **Admin:** README: "Some sensors require administrator privileges"; recomienda manifest con `requireAdministrator`. BlackSharp.Driver: en Windows "normally need administrator privileges to manage the HAWK service".
- **(inferencia, no verificada)** Windows 10/11 recientes traen .NET Framework 4.8.x, por lo que la ruta `net472` podría evitar instalar un runtime extra; no lo contrasté con docs de Microsoft.

## 4. Licencia y redistribución

Fuentes: [LICENSE (MPL 2.0)](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LICENSE), [THIRD-PARTY-NOTICES.txt](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/THIRD-PARTY-NOTICES.txt), nuspec (`license type="expression"` MPL-2.0).

- MPL-2.0 es copyleft **a nivel de archivo**: si se modifican archivos de LHM y se distribuyen, esos archivos van bajo MPL-2.0. Usar la DLL sin modificar desde una app Rust con otra licencia no obliga a abrir la app **(inferencia basada en el texto de la MPL, no asesoría legal)**.
- Al redistribuir hay que incluir la licencia MPL y los avisos de terceros (THIRD-PARTY-NOTICES.txt incluye, entre otros, una licencia BSD y la LGPL).
- Los drivers: PawnIO es GPL v2+ con excepción (ver arriba); HAWK/BlackSharp.Driver es MPL-2.0 (API de GitHub del repo). Si PawnIO se pide instalado aparte, la app Rust no lo empaqueta.
- Una app Rust no enlaza una DLL .NET directamente: habría que hostearla (proceso .NET auxiliar con IPC, o `hostfxr`/NativeAOT) **(inferencia; es tema de otro ticket)**. El csproj marca `IsAotCompatible=true` para targets net10/net11.

## 5. Soporte para la PC de referencia

Fuentes: [Amd17Cpu.cs](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/Hardware/Cpu/Amd17Cpu.cs), [NvidiaGpu.cs](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/Hardware/Gpu/NvidiaGpu.cs), [NvidiaGroup.cs](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/Hardware/Gpu/NvidiaGroup.cs).

**Ryzen 7 3700X (Zen 2, family 17h, modelo 0x71):** el código trata `0x71` como Zen 2 explícitamente. Sensores esperados (nombres exactos del código):
- Temperatura: `Core (Tctl/Tdie)` (en Zen 2 Tctl = Tdie, sin offset), `CCD1 (Tdie)` (y `CCD2` si existe), `CCDs Max/Average (Tdie)` solo con más de un CCD.
- Potencia: `Package` (vía MSR de energía), `Core #N (SMU)` por núcleo (según la PM table de `RyzenSMU`).
- Voltaje: `Core (SVI2 TFN)`, `SoC (SVI2 TFN)` (habilitado explícitamente para 0x71), `Core #N VID`.
- Reloj: `Core #N`, `Core #N (Effective)`, `Cores (Average)`, `Cores (Average Effective)`, `Bus Speed`. Factor: multiplicador por núcleo. Carga: por núcleo y total (`CpuLoad`).
- Todo esto (MSR, SMN, SMU) pasa por el driver de kernel, así que **requiere admin y PawnIO/HAWK**. En 0.9.6 los módulos `AMDFamily17.bin` y `RyzenSMU.bin` van embebidos.
- Issues abiertos de otros CPU, como muestra de fragilidad: [#2084](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/issues/2084) (Ryzen 9700X, VID), [#2348](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/issues/2348) (8700F, temperatura 0). Por el título no afectan a Zen 2; **no confirmado en hardware real**.

**GTX 1660 SUPER (NVIDIA, Turing):** `NvidiaGroup` usa **NVAPI** (de la instalación del driver NVIDIA) y **NVML**; lo básico no pasa por el driver de kernel de LHM **(inferencia: los módulos `Nvidia.bin` de PawnIO/HAWK parecen servir para telemetría extra en algunas GPU)**. Sensores esperados (nombres del código; dependen de lo que cada GPU/driver exponga):
- Temperatura: `GPU Core`; `GPU Hot Spot` y `GPU Memory Junction` solo si el hardware los reporta (en Turing es probable que no).
- Reloj: `GPU Core`, `GPU Memory`, `GPU Shader`, `GPU Video`.
- Carga: `GPU Core`, `GPU Memory Controller`, `GPU Video Engine`, `GPU Bus`, `GPU Memory`.
- Ventilador: `GPU Fan` (RPM) y Control `GPU Fan` (%).
- Potencia: `GPU Package` (NVML) y/o `GPU Power`.
- Datos: `GPU Memory Free/Used/Total`, `D3D Dedicated/Shared Memory Used`. Throughput: `GPU PCIe Rx/Tx`.
- Voltaje: `GPU Core Voltage` (agregado en 0.9.6, PR #2175); no confirmado para Turing.
- Admin para NVAPI: **(inferencia, no verificada)** no hace falta.

## 6. Qué cambia el panorama / riesgos

1. **WinRing0 descartado**: ya no está, y era lo que Defender y la blocklist castigan.
2. **Dependencia de driver de terceros**: la estable (0.9.6) exige instalar PawnIO aparte (instalador, admin, posible reinicio). Cumple "no depender de otra app abierta", pero no es "cero instalación".
3. **HAWK es muy reciente** (2026-12-09) y no está en estable. Su ventaja (la lib lo autoinstala) evitaría el paso manual de PawnIO. Decisión pendiente: estable + PawnIO vs. prerelease + HAWK.
4. **net8/net9 desaparecen en master**; apuntar a `net10.0` o `net472`/`netstandard2.0`.
5. **Pendiente de verificar en la PC real**: lectura de CPU Zen 2 con PawnIO/HAWK, comportamiento con Memory integrity (HVCI) activa en Win 11 y sensores reales de la GTX 1660 SUPER.
