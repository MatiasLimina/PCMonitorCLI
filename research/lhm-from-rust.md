# Formas de consumir LibreHardwareMonitorLib desde Rust

Ticket: MatiasLimina/PCMonitorCLI#3 (wayfinder:research). Fecha: 2026-12-10.
Esto es insumo para decidir; la decisión final la toma otro ticket.

## Resumen

| | (a) Proceso auxiliar C# | (b) Hostear .NET en Rust | (c) NativeAOT + FFI | (d) App LHM aparte (WMI/HTTP) |
|---|---|---|---|---|
| Complejidad | Baja-media: un proyecto C# + un protocolo (JSON por stdout/pipe) + manejo del proceso hijo | Media-alta: `hostfxr`, `runtimeconfig.json`, marshaling de strings/structs, un solo runtime por proceso; igual hace falta un shim C# | Alta e incierta: no hay evidencia de que LHM funcione bajo NativeAOT (ver sección 1) | Baja, pero descartada |
| Latencia por refresco | Sin medir. Dominada por `Hardware.Update()` de LHM; el IPC local agrega poco. El arranque del proceso se paga una vez | Sin medir. Llamada in-process: la más baja | Sin medir. Llamada in-process | n/a |
| Distribución | `.exe` Rust + auxiliar C# (framework-dependent con runtime .NET instalado, o self-contained) | `.exe` Rust + `LibreHardwareMonitorLib.dll` + shim + `runtimeconfig.json` + runtime .NET instalado (los hosting APIs solo soportan framework-dependent) | `.exe` Rust + una DLL nativa; sin runtime .NET instalado | Requiere otra app abierta |
| Admin | Debe estar elevado el proceso que abre el driver (el auxiliar). Un hijo hereda el token del padre: lo simple es elevar toda la app; alternativa, manifiesto `requireAdministrator` en el auxiliar | Todo corre en el proceso Rust: se eleva el `.exe` entero | Igual que (b) | La app LHM corre elevada aparte |
| Puerta a `.exe` único | Parcial: dos binarios; embeber y extraer el auxiliar es un hack | No (framework-dependent, varios archivos) | La más cercana (Rust + DLL nativa), pero la viabilidad de LHM es el problema | No |

Recomendación tentativa: **(a)** para el MVP. Es la única que no depende de que LHM sea compatible con NativeAOT, aísla fallas (un crash del driver o de LHM no tira la TUI) y es reemplazable. Dejar (c) como spike a futuro si se quiere `.exe` único.

## 1. Estado de LHM respecto de NativeAOT y trimming (lo que cambia el panorama)

Hechos verificados en fuentes primarias:

- Límites de NativeAOT según Microsoft: sin carga dinámica de ensamblados, sin `System.Reflection.Emit`, **en Windows sin COM integrado**, y requiere trimming. https://learn.microsoft.com/en-us/dotnet/core/deploying/native-aot/
- NativeAOT puede producir una librería compartida (DLL) con exports C vía `[UnmanagedCallersOnly(EntryPoint=...)]`; no se puede descargar con `FreeLibrary`. https://learn.microsoft.com/en-us/dotnet/core/deploying/native-aot/libraries
- El csproj de LHM (rama principal) marca los TFM modernos con `IsAotCompatible`, `IsTrimmable` y analizadores AOT, **pero silencia los warnings** `IL2026;IL3050;IL2075;IL2070` con el comentario "Suppress known AOT warnings from System.Management WMI usage and OpCode dynamic code". Declara compatibilidad, pero admite warnings conocidos sin resolver. https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/LibreHardwareMonitorLib.csproj
- Dependencia `System.Management` (WMI, basada en COM): el issue de LHM #1190 "WMI Uses System.Management which doesn't support Trimming" (cerrado el 2026-01-03) remite a dotnet/runtime#61960, que sigue **abierto**. https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/issues/1190 , https://github.com/dotnet/runtime/issues/61960
- El PR #1932 de LHM, que cambiaba `System.Management` por WmiLight "para soporte AOT", fue **cerrado sin mergear**, con esta respuesta: "Thanks, but I'm going to pass on this. There are probably more bits not working terribly well with AOT as there's quite some reflection usage." https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/pull/1932
- `OpCode.cs` usa `VirtualAlloc` + `Marshal.GetDelegateForFunctionPointer` para ejecutar código máquina (RDTSC/CPUID) y está anotado `[RequiresUnreferencedCode("Dynamic code generation for OpCode delegates")]`. `PawnIo.cs` carga módulos desde recursos embebidos con `Assembly.GetManifestResourceStream`. https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/Hardware/OpCode.cs
- Dependencias del NuGet 0.9.6: `HidSharp`, `System.Management`, `System.IO.Ports`, `DiskInfoToolkit`, `RAMSPDToolkit-NDD`, entre otras. https://api.nuget.org/v3-flatcontainer/librehardwaremonitorlib/0.9.6/librehardwaremonitorlib.nuspec
- Versiones: último release v0.9.6 (2026-02-14), con TFM net472, netstandard2.0, net8.0, net9.0 y net10.0 en el NuGet. La rama principal ya apunta a net10.0/net11.0. https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases

No encontré: ningún reporte de que alguien haya publicado LHM con `PublishAot` con éxito, ni un job de CI de LHM que lo pruebe. No compilé nada yo. Sobre `HidSharp` no encontré evidencia primaria de compatibilidad con trimming/AOT: queda sin verificar.

Conclusión sobre (c): no hay evidencia de que funcione y hay evidencia parcial de que no (WMI/COM sin trim-safe, y el propio responsable del proyecto sospecha más problemas por reflexión). Haría falta un spike: `dotnet publish -r win-x64 -p:PublishAot=true` de un wrapper mínimo, mirar warnings y probar en runtime. Hipótesis sin verificar: si las rutas de WMI no hacen falta para CPU/GPU/temperaturas del caso de referencia, quizá se puedan evitar.

## 2. Detalle por opción

### (a) Proceso auxiliar C#

- Un `.exe` C# con `LibreHardwareMonitorLib` abre `Computer`, hace `Update()` en bucle y emite Lecturas (JSON por línea en stdout, o named pipe). Rust lo lanza con `std::process::Command` y parsea. Uso de la librería según el README: crear `Computer`, habilitar categorías, `Open()`, visitar hardware y subhardware para leer sensores, `Close()`. https://github.com/LibreHardwareMonitor/LibreHardwareMonitor#readme
- Admin: el README indica que algunos sensores requieren administrador (manifiesto con nivel de ejecución admin); además hay un driver de kernel (PawnIO o HAWK).
- Elevación: el hijo hereda el token del padre. Si el auxiliar lleva `requireAdministrator` y Rust lo lanza con `ShellExecute runas`, se pierde la redirección directa de stdout y conviene named pipe. Sin elevar, el auxiliar arranca con datos parciales (comportamiento de LHM sin admin: no verificado).
- Aislamiento: si LHM o el driver cuelgan o crashean, la TUI sigue y puede reiniciar el auxiliar.
- Distribución: framework-dependent (cumple "se acepta requerir el runtime de .NET") o self-contained.

### (b) Hostear .NET en proceso

- Crate `netcorehost` 0.23.0: carga `hostfxr` (feature `nethost`), `initialize_for_runtime_config` con `runtimeconfig.json`, y obtiene punteros a métodos `[UnmanagedCallersOnly]`. https://docs.rs/netcorehost/latest/netcorehost/
- Microsoft: "The `nethost` and `hostfxr` hosting APIs only support framework-dependent deployments", y solo se puede cargar **un runtime por proceso**. https://learn.microsoft.com/en-us/dotnet/core/tutorials/netcore-hosting
- Hace falta un shim C# con exports igualmente, así que el trabajo C# no desaparece; se suma el pegamento FFI. Requiere runtime .NET instalado compatible con el TFM de LHM.
- Un fallo no manejado tira el proceso Rust entero. Cierra la puerta al `.exe` único.

### (c) NativeAOT + FFI

- Ver sección 1. Si funcionara, es la mejor en distribución (sin runtime .NET instalado, DLL nativa cargada con `libloading`). Hoy el riesgo es alto; además la DLL no se puede descargar del proceso.

### (d) App LHM aparte (WMI/HTTP), solo referencia

- Descartada por requerir otra app abierta. El servidor HTTP vive en la app `LibreHardwareMonitor.Windows.Forms` (`HttpServer.cs`), no en la librería.

## 3. Abierto para otros tickets

- Spike corto: wrapper mínimo con `PublishAot` contra LHM 0.9.6 y master, listando warnings y probando CPU/GPU/temperaturas en la PC de referencia (Ryzen 7 3700X + GTX 1660 SUPER).
- Medir latencia real de `Update()` y de la serialización en esa PC; no hay datos primarios, la comparación de latencia es cualitativa.
- Qué driver necesita LHM para el 3700X en Windows 11 (PawnIO vs HAWK) y qué implica instalarlo; no verificado aquí.
