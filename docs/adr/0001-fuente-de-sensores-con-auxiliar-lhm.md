# La Fuente de sensores del MVP es un auxiliar C# con LibreHardwareMonitorLib

La app es Rust, pero sus Lecturas las captura un programa auxiliar en C# (.NET Framework 4.7.2) que usa LibreHardwareMonitorLib y responde por stdin/stdout con JSON: Rust pide cada refresco y el auxiliar contesta. Rust puro no alcanza: la temperatura y el consumo del CPU, y los ventiladores y voltajes de la placa necesitan un driver de kernel (PawnIO) y tablas por chip que LHM ya resuelve. En la PC de referencia, LHM 0.9.6 + PawnIO leyó los 240 Sensores. La app se reabre elevada vía UAC al arrancar, y el auxiliar hereda esos permisos.

## Considered Options

- **Hostear .NET dentro del proceso Rust**: igual necesita código C# intermedio, es más complejo y exige el runtime instalado.
- **Híbrido (Rust puro para GPU y sistema, LHM para el resto)**: no gana cobertura y deja dos caminos de captura que hay que mantener compatibles.
- **Rust puro sobre PawnIO**: lo más cercano a un `.exe` único, pero obliga a reimplementar las tablas por chip de LHM.
- **NativeAOT de LHM**: no hay evidencia de que LHM funcione bajo AOT (WMI/COM y reflexión).
- **Elevar solo el auxiliar**: el dashboard seguiría en la terminal del usuario, pero un proceso elevado no puede usar los pipes de uno sin elevar, así que habría que pasar a un pipe con nombre.

## Consequences

- Se distribuyen el ejecutable Rust, el auxiliar y las DLL de LHM. Con .NET Framework 4.7.2, que viene con Windows 10 y 11, no hace falta instalar ningún runtime.
- Al elevarse, la app abre una ventana de consola nueva y la terminal original queda libre. `--no-elevate` evita el UAC, y si el usuario lo rechaza la app corre sin admin con un aviso.
- Si el auxiliar se cae, la app lo relanza una vez. Si vuelve a fallar, sale con un error claro.
- Como el ritmo lo marca Rust, el auxiliar queda sin estado y la Fuente de sensores se puede reemplazar (Rust puro, NativeAOT) sin tocar el dashboard.
