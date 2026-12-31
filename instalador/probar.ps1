#Requires -Version 7.4
<#
Corre el instalador real, de punta a punta, con un paquete de prueba que sirve esta misma
máquina. Cambia el PATH, crea un usuario y escribe en Program Files, así que solo corre
en GitHub Actions, donde la máquina se descarta.
#>
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'Este script modifica la máquina: solo corre en GitHub Actions.' }

$script = "$PSScriptRoot/instalar.ps1"
$powershell = "$([Environment]::SystemDirectory)\WindowsPowerShell\v1.0\powershell.exe"
$base = 'C:\prueba-instalador'
$servidor = 'http://127.0.0.1:8123'
$zip = 'pcmonitor-9.8.7-windows-x64.zip'
$enProgramFiles = 'C:\Program Files\pcmonitor'
$listaDeArchivos = 'archivos-instalados.txt'
$claveDelPath = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
$menuInicio = [Environment]::GetFolderPath('CommonPrograms')
$acceso = "$menuInicio\PCMonitor.lnk"
$fallas = @()

function Comprobar([bool]$cumple, [string]$que) {
    if (-not $cumple) { throw "No se cumple: $que" }
    Write-Host "  bien: $que"
}

# Sin expandir, como está guardado.
function Path-DeLaPC {
    (Get-Item $claveDelPath).GetValue('Path', $null, 'DoNotExpandEnvironmentNames')
}

# Con una entrada sin expandir, como el de cualquier PC.
$pathOriginal = "%SystemRoot%\de-prueba;$(Path-DeLaPC)"

# Lo que queda fuera de la carpeta de la app.
function Restaurar-PC {
    Set-ItemProperty $claveDelPath Path $pathOriginal -Type ExpandString
    Remove-Item $acceso -Recurse -Force -ErrorAction Ignore
}
Restaurar-PC

# Cada caso arranca sin nada instalado. Uno que falla no impide ver los demás.
function Caso([string]$nombre, [scriptblock]$prueba) {
    Write-Host "`n$nombre"
    try { & $prueba }
    catch {
        Write-Host "  MAL: $_" -ForegroundColor Red
        $script:fallas += $nombre
    }
    finally {
        $enProgramFiles, "$base\admin\pcmonitor" | Remove-Item -Recurse -Force -ErrorAction Ignore
        Restaurar-PC
    }
}

# Contesta las preguntas en orden y devuelve lo que se vio en pantalla.
function Instalar([string[]]$respuestas = @(''), [string]$origen = 'buena', [string]$programa = $powershell, [switch]$desinstalar) {
    $opcion = @(if ($desinstalar) { '-Desinstalar' })
    $salida = ($respuestas -join "`n") + "`n" |
        & $programa -NoProfile -ExecutionPolicy Bypass -File $script -Origen "$servidor/$origen/release.json" @opcion 2>&1 | Out-String
    Write-Host ($salida -replace '(?m)^', '    | ')
    @{ codigo = $LASTEXITCODE; texto = $salida -replace '\s+', ' ' }
}

# Hace algo cuando el script pide cerrar la app, y después aprieta Enter. Si vuelve a
# pedirlo, cancela.
function Al-PedirCerrarla([scriptblock]$accion, [string]$origen) {
    $inicio = [Diagnostics.ProcessStartInfo]::new($powershell, "-NoProfile -ExecutionPolicy Bypass -File `"$script`" -Origen $servidor/$origen/release.json")
    $inicio.UseShellExecute = $false
    $inicio.RedirectStandardInput = $inicio.RedirectStandardOutput = $true
    $proceso = [Diagnostics.Process]::Start($inicio)
    $texto = ''
    while (-not $texto.Contains('abierta') -and ($letra = $proceso.StandardOutput.Read()) -ge 0) { $texto += [char]$letra }
    Comprobar ($texto.Contains('abierta')) 'pide cerrarla'
    & $accion
    $proceso.StandardInput.Write("`nn`n")
    $texto += $proceso.StandardOutput.ReadToEnd()
    $proceso.WaitForExit()
    Write-Host ($texto -replace '(?m)^', '    | ')
    @{ codigo = $proceso.ExitCode; texto = $texto -replace '\s+', ' ' }
}

function Comprobar-SinRestos([string]$carpeta) {
    Comprobar (-not (Test-Path "$carpeta\pcmonitor.*" -PathType Container)) 'no quedan restos del cambio'
}

# Lo que Windows entiende de ese acceso, no lo que quiso escribir el instalador.
function Leer-Acceso([string]$ruta) {
    $enlace = (New-Object -ComObject Shell.Application).NameSpace([IO.Path]::GetDirectoryName($ruta)).ParseName([IO.Path]::GetFileName($ruta)).GetLink
    $icono = ''
    $numero = $enlace.GetIconLocation([ref]$icono)
    @{
        destino = $enlace.Path; argumentos = $enlace.Arguments; carpeta = $enlace.WorkingDirectory; ventana = $enlace.ShowCommand
        icono = "$icono,$numero"
        # `RunAsUser`, el casillero "Ejecutar como administrador". Windows no lo da de otra forma.
        administrador = [bool]([BitConverter]::ToInt32([IO.File]::ReadAllBytes($ruta), 20) -band 0x2000)
    }
}

function Comprobar-Acceso([string]$carpeta) {
    Comprobar ((Get-ChildItem $menuInicio -Force).Name -ccontains 'PCMonitor.lnk') 'PCMonitor está en el menú Inicio de todos los usuarios'
    $leido = Leer-Acceso $acceso
    Comprobar ($leido.destino -eq "$carpeta\pcmonitor.exe") "abre $($leido.destino)"
    Comprobar ($leido.argumentos -ceq '--elevada') "le pasa '$($leido.argumentos)'"
    Comprobar ($leido.carpeta -eq $carpeta) "trabaja en $($leido.carpeta)"
    Comprobar ($leido.icono -eq "$carpeta\pcmonitor.exe,0") "su ícono es $($leido.icono)"
    Comprobar ($leido.ventana -eq 3) 'abre maximizado'
    Comprobar $leido.administrador 'pide administrador'
    Comprobar-SinRestosDelAcceso
}

# Lo que había antes de probar: el instalador no tiene que dejar nada más.
$enElMenuInicio = (Get-ChildItem $menuInicio -Force).Name
function Comprobar-SinRestosDelAcceso {
    $demas = (Get-ChildItem $menuInicio -Force).Name | Where-Object { $_ -ne 'PCMonitor.lnk' -and $_ -notin $enElMenuInicio }
    Comprobar (-not $demas) "no queda nada más en el menú Inicio $demas"
}

function Comprobar-SinAcceso {
    Comprobar ((Get-ChildItem $menuInicio -Force).Name -notcontains 'PCMonitor.lnk') 'no hay ningún acceso en el menú Inicio'
    Comprobar-SinRestosDelAcceso
}

function Comprobar-Instalada($resultado, [string]$carpeta, [string]$paquete = 'paquete', [switch]$sinAcceso) {
    Comprobar ($resultado.codigo -eq 0) 'termina bien'
    $diferencias = Compare-Object (Contenido "$base\$paquete") (Contenido $carpeta)
    Comprobar-SinRestos $carpeta
    Comprobar (-not $diferencias) "$carpeta tiene lo mismo que el paquete $($diferencias.InputObject)"
    Comprobar ((Path-DeLaPC) -ceq "$($pathOriginal.TrimEnd(';'));$carpeta") 'el PATH suma la carpeta y conserva lo demás'
    Comprobar ((Get-Item $claveDelPath).GetValueKind('Path') -eq 'ExpandString') 'el PATH conserva su tipo'
    if (-not $sinAcceso) { Comprobar-Acceso $carpeta }
    Comprobar ($resultado.texto.Contains('en el menú Inicio, o ') -ne [bool]$sinAcceso) "el mensaje final $(if ($sinAcceso) { 'no ' })nombra el menú Inicio"
    Comprobar ($resultado.texto.Contains('escribí pcmonitor')) 'y la terminal'
}

function Comprobar-Detenida($resultado, [string]$mensaje) {
    Comprobar ($resultado.codigo -ne 0) 'termina con error'
    Comprobar ($resultado.texto.Contains($mensaje)) "dice '$mensaje'"
    Comprobar (-not (Test-Path $enProgramFiles)) 'no queda nada en Program Files'
    Comprobar ((Path-DeLaPC) -ceq $pathOriginal) 'el PATH queda igual'
    Comprobar-SinAcceso
}

function Contenido([string]$carpeta) {
    Get-ChildItem $carpeta -Recurse -File | Where-Object Name -NE $listaDeArchivos | ForEach-Object {
        "$([IO.Path]::GetRelativePath($carpeta, $_.FullName)) $((Get-FileHash $_).Hash)"
    }
}

# Que una corrida que se detuvo haya dejado todo como estaba.
function Comprobar-Intacta($resultado, [string]$mensaje, [string[]]$antes) {
    Comprobar ($resultado.codigo -ne 0) 'termina con error'
    Comprobar ($resultado.texto.Contains($mensaje)) "dice '$mensaje'"
    Comprobar (-not (Compare-Object $antes (Contenido $enProgramFiles))) 'la instalación queda igual'
    Comprobar ((Path-DeLaPC) -ceq "$($pathOriginal.TrimEnd(';'));$enProgramFiles") 'el PATH queda igual'
    Comprobar-SinRestos $enProgramFiles
    Comprobar-Acceso $enProgramFiles
}

function Comprobar-Desinstalada($resultado, [string]$carpeta, [switch]$conAjeno) {
    Comprobar ($resultado.codigo -eq 0) 'termina bien'
    Comprobar (-not (Test-Path $carpeta)) "no queda $carpeta"
    Comprobar ((Path-DeLaPC) -ceq $pathOriginal.TrimEnd(';')) 'el PATH queda sin la carpeta y conserva lo demás'
    Comprobar ((Get-Item $claveDelPath).GetValueKind('Path') -eq 'ExpandString') 'el PATH conserva su tipo'
    if (-not $conAjeno) { Comprobar-SinAcceso }
}

# Un programa que sigue abierto un minuto, parado en esa carpeta.
function Abrir([string]$programa, [string]$en = 'C:\') {
    $proceso = Start-Process $programa '-n 60 127.0.0.1' -PassThru -WindowStyle Hidden -WorkingDirectory $en
    Start-Sleep 1
    Comprobar (-not $proceso.HasExited) "$programa está abierto"
    $proceso
}

function Cerrar($proceso) {
    $proceso.Kill()
    $proceso.WaitForExit()
    Start-Sleep -Milliseconds 500
}

# Archivos del usuario, sueltos, entre los de la app, en carpetas y detrás de un enlace.
$rutasAjenas = 'mio.txt', 'auxiliar\mio.txt', 'mia\adentro\mio.txt'
function Agregar-Ajenos([string]$carpeta) {
    Remove-Item "$base\de-afuera" -Recurse -Force -ErrorAction Ignore
    $null = New-Item -ItemType Directory "$carpeta\mia\adentro", "$carpeta\vacia", "$base\de-afuera\auxiliar"
    foreach ($ruta in $rutasAjenas) { Set-Content "$carpeta\$ruta" 'mío' }
    # Con el nombre de uno de la app: si se siguiera el enlace, se borraría.
    Set-Content "$base\de-afuera\pcmonitor.exe" 'mío'
    $null = New-Item -ItemType Junction "$carpeta\enlace" -Target "$base\de-afuera"
}

function Comprobar-Ajenos($resultado, [string]$carpeta) {
    foreach ($ruta in $rutasAjenas) {
        Comprobar ((Get-Content "$carpeta\$ruta" -ErrorAction Ignore) -ceq 'mío') "conserva $ruta"
        Comprobar ($resultado.texto.Contains($ruta)) "avisa de $ruta"
    }
    Comprobar (Test-Path "$carpeta\vacia") 'conserva una carpeta vacía'
    Comprobar ((Get-Item "$carpeta\enlace").LinkType -eq 'Junction') 'conserva el enlace'
    Comprobar ((Get-Content "$base\de-afuera\pcmonitor.exe") -ceq 'mío') 'no toca nada detrás del enlace'
}

# Deja en el servidor una Release con ese zip.
function Publicar([string]$origen, [string]$desde, [string]$huella) {
    $null = New-Item -ItemType Directory "$base\servidor\$origen"
    Copy-Item $desde "$base\servidor\$origen\$zip"
    if (-not $huella) { $huella = (Get-FileHash $desde).Hash.ToLowerInvariant() }
    Set-Content "$base\servidor\$origen\$zip.sha256" "$huella  $zip`n" -NoNewline
    @{ assets = @("$zip.sha256", $zip, 'instalar.ps1' | ForEach-Object { @{ name = $_; browser_download_url = "$servidor/$origen/$_" } }) } |
        ConvertTo-Json -Depth 5 | Set-Content "$base\servidor\$origen\release.json"
}

# Un zip con esos archivos, en ese orden.
function Armar-Zip([string]$destino, [string[]]$entradas) {
    $archivo = [IO.Compression.ZipFile]::Open($destino, 'Create')
    try {
        foreach ($entrada in $entradas) {
            $escritor = [IO.StreamWriter]::new($archivo.CreateEntry($entrada).Open())
            $escritor.Write('prueba')
            $escritor.Dispose()
        }
    }
    finally { $archivo.Dispose() }
}

# Lo mismo que Start-Process, pero contesta Enter a todo y no espera para siempre.
function Correr([string]$programa, $argumentos, [hashtable]$opciones = @{}) {
    Set-Content "$base\enter.txt" "`n`n`n"
    $proceso = Start-Process $programa -ArgumentList $argumentos -PassThru -RedirectStandardInput "$base\enter.txt" `
        -RedirectStandardOutput "$base\salida.txt" -RedirectStandardError "$base\error.txt" @opciones
    if (-not $proceso.WaitForExit(60000)) { $proceso.Kill($true); throw 'Tardó demasiado.' }
    $texto = (Get-Content "$base\salida.txt", "$base\error.txt" -Raw -Encoding oem) -join "`n"
    Write-Host ($texto -replace '(?m)^', '    | ')
    @{ codigo = $proceso.ExitCode; texto = $texto -replace '\s+', ' ' }
}

# Corre un comando con la cuenta de un usuario común, en una sesión nueva.
function Como-UsuarioComun([string]$comando) {
    Set-Content "$base\comun\comando.ps1" $comando -Encoding utf8BOM
    Correr $powershell '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$base\comun\comando.ps1" @{
        Credential = $usuarioComun
        WorkingDirectory = "$base\comun"
        # El PATH como quedó guardado, no el de este proceso.
        UseNewEnvironment = $true
    }
}

# Los ataques que le salen a un usuario común contra esa carpeta.
function Atacar([string]$carpeta) {
    $resultado = Como-UsuarioComun @"
`$ErrorActionPreference = 'Stop'
`$c = '$carpeta'
`$ataques = [ordered]@{
    'agregar un archivo' = { Set-Content "`$c\version.dll" x }
    'agregar uno al auxiliar' = { Set-Content "`$c\auxiliar\version.dll" x }
    'cambiar el ejecutable' = { Set-Content "`$c\pcmonitor.exe" x }
    'cambiar el auxiliar' = { Set-Content "`$c\auxiliar\pcmonitor-auxiliar.exe" x }
    'cambiar los permisos' = { cmd /c "icacls ```"`$c```" /grant comun:F >nul 2>&1"; if (`$LASTEXITCODE) { throw } }
    'tomarla como propia' = { cmd /c "takeown /f ```"`$c\pcmonitor.exe```" >nul 2>&1"; if (`$LASTEXITCODE) { throw } }
    'borrar el ejecutable' = { Remove-Item "`$c\pcmonitor.exe" -Force }
    'renombrar la carpeta' = { Rename-Item `$c otra }
}
foreach (`$ataque in `$ataques.Keys) {
    try { & `$ataques[`$ataque]; "PUDO `$ataque" } catch { "no pudo `$ataque" }
}
"@
    $pudo = [regex]::Matches($resultado.texto, 'PUDO')
    Comprobar ($pudo.Count + [regex]::Matches($resultado.texto, 'no pudo').Count -eq 8) 'se probaron los 8 ataques'
    , $pudo
}

$null = New-Item -ItemType Directory $base
# Lo que se crea en la raíz del disco lo puede cambiar cualquiera.
icacls $base /inheritance:r /grant '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-32-545:(OI)(CI)RX' | Out-Null
$null = New-Item -ItemType Directory "$base\admin", "$base\paquete\auxiliar", "$base\paquete\licencias\rust\algo-1.0.0", "$base\servidor", "$base\comun"
# Un programa cualquiera que responde y termina.
Copy-Item "$([Environment]::SystemDirectory)\hostname.exe" "$base\paquete\pcmonitor.exe"
Set-Content "$base\paquete\auxiliar\pcmonitor-auxiliar.exe" 'auxiliar de prueba'
Set-Content "$base\paquete\licencias\rust\algo-1.0.0\LICENSE" 'licencia de prueba'
Compress-Archive "$base\paquete\*" "$base\bueno.zip"
# La versión siguiente: cambia el ejecutable, saca una licencia y agrega otra.
Copy-Item "$base\paquete" "$base\paquete-nuevo" -Recurse
Copy-Item "$([Environment]::SystemDirectory)\whoami.exe" "$base\paquete-nuevo\pcmonitor.exe"
Rename-Item "$base\paquete-nuevo\licencias\rust\algo-1.0.0" 'algo-2.0.0'
Compress-Archive "$base\paquete-nuevo\*" "$base\nuevo.zip"
$ping = "$([Environment]::SystemDirectory)\ping.exe"

$clave = "Pr-$([guid]::NewGuid())"
$null = New-LocalUser comun -Password (ConvertTo-SecureString $clave -AsPlainText -Force)
Add-LocalGroupMember -SID S-1-5-32-545 -Member comun -ErrorAction Ignore
$usuarioComun = [pscredential]::new("$env:COMPUTERNAME\comun", (ConvertTo-SecureString $clave -AsPlainText -Force))
icacls "$base\comun" /grant 'comun:(OI)(CI)M' | Out-Null

$python = Start-Process python -ArgumentList '-m', 'http.server', '8123', '--bind', '127.0.0.1', '--directory', "$base\servidor" -PassThru -WindowStyle Hidden
try {
    foreach ($intento in 1..50) {
        if ([Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners().Port -contains 8123) { break }
        Start-Sleep -Milliseconds 200
    }

    Publicar 'buena' "$base\bueno.zip"
    Publicar 'nueva' "$base\nuevo.zip"

    Caso 'Instala en la carpeta sugerida' {
        Comprobar-Instalada (Instalar) $enProgramFiles

        $comando = Como-UsuarioComun 'pcmonitor'
        Comprobar ($comando.codigo -eq 0 -and $comando.texto.Contains($env:COMPUTERNAME)) 'pcmonitor funciona desde una terminal nueva'

        Comprobar ((Atacar $enProgramFiles).Count -eq 0) 'un usuario común no puede modificar nada'
        # Los archivos pueden nacer con la cuenta de quien instala como dueña. Una carpeta con
        # los mismos permisos, donde además un usuario común puede crear archivos suyos.
        $sid = (Get-LocalUser comun).SID.Value
        $conDueño = (Get-Acl $enProgramFiles).GetSecurityDescriptorSddlForm('Access') + "(A;;0x2;;;$sid)"
        foreach ($caso in @{ sddl = $conDueño; codigo = 5 }, @{ sddl = $conDueño -replace '\(A;OICI;\w+;;;OW\)'; codigo = 0 }) {
            $seguridad = [Security.AccessControl.DirectorySecurity]::new()
            $seguridad.SetSecurityDescriptorSddlForm($caso.sddl)
            $null = [IO.FileSystemAclExtensions]::CreateDirectory($seguridad, "$base\suya")
            $dueño = Como-UsuarioComun "[IO.File]::Create('$base\suya\x').Dispose(); icacls '$base\suya\x' /grant comun:F; exit `$LASTEXITCODE"
            Comprobar ($dueño.codigo -eq $caso.codigo) "ser el dueño $(if ($caso.codigo) { 'no alcanza' } else { 'alcanzaría sin la regla OW' })"
            Remove-Item "$base\suya" -Recurse -Force
        }
        # Los mismos ataques tienen que andar donde sí puede: si no, no prueban nada.
        Copy-Item "$base\paquete" "$base\comun\control" -Recurse
        icacls "$base\comun\control" /grant 'comun:(OI)(CI)F' | Out-Null
        Comprobar ((Atacar "$base\comun\control").Count -eq 8) 'en una carpeta sin proteger puede todo'
    }

    Caso 'Anda también con PowerShell 7' {
        Comprobar-Instalada (Instalar -programa 'pwsh') $enProgramFiles
    }

    Caso 'Dice cómo instalar PawnIO solo si falta' {
        $registro = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO'
        Comprobar (-not (Test-Path $registro)) 'esta máquina no tiene PawnIO'
        # El mismo texto que el banner.
        $comando = [regex]::Match((Get-Content "$PSScriptRoot/../src/fuente.rs" -Raw), '`(winget install .+?)`').Groups[1].Value
        Comprobar ($comando -and (Instalar).texto.Contains($comando)) "sin PawnIO muestra '$comando'"
        Comprobar (-not (Test-Path $registro)) 'no lo instala'
        Remove-Item $enProgramFiles -Recurse -Force
        $null = New-Item $registro
        try {
            $resultado = Instalar
            Comprobar ($resultado.codigo -eq 0 -and -not $resultado.texto.Contains('winget')) 'con PawnIO no dice nada'
        }
        finally { Remove-Item $registro }
    }

    Caso 'Se detiene si la huella no coincide' {
        Publicar 'alterada' "$base\bueno.zip" ('0' * 64)
        Comprobar-Detenida (Instalar -origen 'alterada') 'no coincide'
    }

    Caso 'Se detiene si no hay ninguna Release' {
        Comprobar-Detenida (Instalar -origen 'no-existe') 'No se pudo bajar'
    }

    Caso 'Se detiene si la carpeta ya tiene archivos' {
        $null = New-Item -ItemType Directory $enProgramFiles
        Set-Content "$enProgramFiles\mio.txt" 'mío'
        $resultado = Instalar
        Comprobar ((Get-ChildItem $enProgramFiles).Name -ceq 'mio.txt' -and (Get-Content "$enProgramFiles\mio.txt") -ceq 'mío') 'el archivo ajeno sigue igual'
        Remove-Item $enProgramFiles -Recurse
        Comprobar-Detenida $resultado 'ya existe y tiene archivos'
    }

    Caso 'Se detiene si la carpeta es un enlace' {
        $null = New-Item -ItemType Directory "$base\destino"
        $null = New-Item -ItemType Junction $enProgramFiles -Target "$base\destino"
        $resultado = Instalar
        Comprobar ((Get-Item $enProgramFiles).LinkType -eq 'Junction' -and -not (Get-ChildItem "$base\destino")) 'el enlace y su destino siguen igual'
        [IO.Directory]::Delete($enProgramFiles)
        Comprobar-Detenida $resultado 'es un enlace'
    }

    Caso 'Protege una carpeta vacía que ya existía' {
        $null = New-Item -ItemType Directory $enProgramFiles
        icacls $enProgramFiles /grant 'comun:(OI)(CI)F' | Out-Null
        Comprobar-Instalada (Instalar) $enProgramFiles
        Comprobar (-not ((Get-Acl $enProgramFiles).Access.IdentityReference.Value -match 'comun')) 'el usuario común pierde sus permisos'
    }

    Caso 'No escribe fuera de su carpeta' {
        Armar-Zip "$base\escapa.zip" 'pcmonitor.exe', '../escapado.txt'
        Publicar 'escapa' "$base\escapa.zip"
        Comprobar-Detenida (Instalar -origen 'escapa') 'fuera de su carpeta'
        Comprobar (-not (Test-Path 'C:\Program Files\escapado.txt')) 'no escribe afuera'
    }

    Caso 'Si falla a mitad de camino, borra lo que creó' {
        # El segundo no se puede escribir, porque ya está.
        Armar-Zip "$base\repetido.zip" 'pcmonitor.exe', 'pcmonitor.exe'
        Publicar 'repetido' "$base\repetido.zip"
        Comprobar-Detenida (Instalar -origen 'repetido') 'pcmonitor\pcmonitor.exe'
    }

    Caso 'No acepta carpetas que no sirven' {
        $null = New-Item -ItemType Directory 'C:\con;punto', 'C:\con%porcentaje'
        $null = New-Item -ItemType Junction "$base\enlace" -Target "$base\admin"
        Comprobar-Detenida (Instalar "$base\enlace") 'es un enlace'
        foreach ($carpeta in '\\localhost\C$', 'Apps', 'C:\no-existe', 'C:\con;punto', 'C:\con%porcentaje') {
            Comprobar-Detenida (Instalar $carpeta) 'Esa carpeta no sirve'
        }
    }

    Caso 'No pide confirmación si la carpeta es segura' {
        $resultado = Instalar "$base\admin"
        Comprobar ($resultado.codigo -eq 0) 'la primera termina bien'
        Comprobar (-not $resultado.texto.Contains('no es segura')) 'no pide confirmación si la carpeta es segura'
    }

    Caso 'Avisa si el disco no tiene permisos' {
        "create vdisk file=$base\exfat.vhd maximum=64 type=expandable", 'attach vdisk', 'create partition primary',
            'format fs=exfat quick', 'assign letter=T' | Set-Content "$base\disco.txt"
        diskpart /s "$base\disco.txt" | Out-Null
        Comprobar ((Get-Volume T).FileSystem -eq 'exFAT') 'T: es exFAT'

        $resultado = Instalar 'T:\', ''
        Comprobar ($resultado.texto.Contains('exFAT')) 'dice por qué'
        Comprobar (-not (Test-Path 'T:\pcmonitor')) 'sin confirmar no instala'
        Comprobar-Detenida $resultado 'No se instaló'
        Comprobar-Instalada (Instalar 'T:\', 's') 'T:\pcmonitor'
    }

    Caso 'Avisa si un usuario común puede reemplazar la carpeta' {
        $null = New-Item -ItemType Directory "$base\comun\apps", "$base\comun\cerrada"
        icacls "$base\comun\cerrada" /inheritance:r /grant '*S-1-5-32-544:(OI)(CI)F' | Out-Null
        # La segunda está cerrada, pero se puede renombrar la que la contiene.
        foreach ($carpeta in "$base\comun\apps", "$base\comun\cerrada") {
            $antes = (Get-Acl $carpeta).Sddl
            $resultado = Instalar $carpeta, 'n'
            Comprobar ($resultado.texto.Contains("reemplazar $base\comun")) 'dice cuál'
            Comprobar (-not (Test-Path "$carpeta\pcmonitor")) 'sin confirmar no instala'
            Comprobar-Detenida $resultado 'No se instaló'
            Comprobar-Instalada (Instalar $carpeta, 's') "$carpeta\pcmonitor"
            Comprobar ((Get-Acl $carpeta).Sddl -ceq $antes) 'los permisos de la carpeta elegida quedan igual'
            Restaurar-PC
        }
    }

    Caso 'La raíz del disco es segura' {
        $resultado = Instalar 'C:\'
        Comprobar (-not $resultado.texto.Contains('no es segura')) 'no pide confirmación'
        Comprobar-Instalada $resultado 'C:\pcmonitor'
        Remove-Item 'C:\pcmonitor' -Recurse -Force
    }

    Caso 'Actualiza en la misma carpeta, sin preguntar' {
        foreach ($carpeta in $enProgramFiles, "$base\admin\pcmonitor") {
            Comprobar ((Instalar (Split-Path $carpeta)).codigo -eq 0) 'la primera instalación termina bien'
            $resultado = Instalar -origen 'nueva'
            Comprobar-Instalada $resultado $carpeta 'paquete-nuevo'
            Comprobar (-not $resultado.texto.Contains('Se crea una carpeta')) 'no pregunta dónde'
            Comprobar ((Atacar $carpeta).Count -eq 0) 'un usuario común sigue sin poder modificar nada'
            Restaurar-PC
        }
        Comprobar (-not $resultado.texto.Contains('conserv')) 'sin archivos ajenos, no avisa'
    }

    Caso 'Si la actualización no se puede bajar, queda la versión anterior' {
        $null = Instalar
        $antes = Contenido $enProgramFiles
        Comprobar-Intacta (Instalar -origen 'alterada') 'no coincide' $antes
        Comprobar-Intacta (Instalar -origen 'repetido') 'No se actualizó' $antes
    }

    Caso 'Con la app abierta, pide cerrarla antes de tocar nada' {
        foreach ($programa in 'pcmonitor.exe', 'auxiliar\pcmonitor-auxiliar.exe') {
            $null = Instalar
            Copy-Item $ping "$enProgramFiles\$programa" -Force
            $antes = Contenido $enProgramFiles
            $app = Abrir "$enProgramFiles\$programa"
            try {
                Comprobar-Intacta (Instalar '', 'n' -origen 'nueva') 'está abierta' $antes
                Comprobar-Intacta (Instalar '', 'n' -desinstalar) 'está abierta' $antes
                $resultado = Al-PedirCerrarla -origen 'nueva' {
                    Comprobar (-not (Compare-Object $antes (Contenido $enProgramFiles))) 'mientras espera no toca nada'
                    Comprobar-SinRestos $enProgramFiles
                    Cerrar $app
                }
                Comprobar-Instalada $resultado $enProgramFiles 'paquete-nuevo'
            }
            finally { if (-not $app.HasExited) { Cerrar $app } }
            Remove-Item $enProgramFiles -Recurse -Force
            Restaurar-PC
        }
    }

    Caso 'Si el cambio falla a mitad de camino, vuelve la versión anterior' {
        $null = Instalar
        $antes = Contenido $enProgramFiles
        # No es un programa, así que recién se nota al moverlo, después del ejecutable.
        $retenido = [IO.File]::Open("$enProgramFiles\licencias\rust\algo-1.0.0\LICENSE", 'Open', 'Read', 'Read')
        try { $resultado = Instalar -origen 'nueva' } finally { $retenido.Dispose() }
        Comprobar-Intacta $resultado 'No se actualizó' $antes
        Comprobar-Instalada (Instalar -origen 'nueva') $enProgramFiles 'paquete-nuevo'
    }

    Caso 'Si se cortó la luz durante el cambio, correrlo de nuevo la repara' {
        $anterior = "$enProgramFiles\pcmonitor.anterior"
        $nueva = "$enProgramFiles\pcmonitor.nueva"
        # `falta` es un archivo de la versión nueva que se llevó el antivirus.
        foreach ($caso in @{ corte = 'sacando la vieja' }, @{ corte = 'sacando la vieja'; falta = 'auxiliar' },
            @{ corte = 'poniendo la nueva' }, @{ corte = 'poniendo la nueva'; falta = 'pcmonitor.exe' }, @{ corte = 'limpiando' }) {
            $corte = $caso.corte
            Write-Host "  $corte $($caso.falta)"
            $null = Instalar
            $antes = Contenido $enProgramFiles
            $null = New-Item -ItemType Directory $anterior
            Copy-Item "$base\paquete-nuevo" $nueva -Recurse
            Get-ChildItem $nueva -Recurse -File | ForEach-Object { [IO.Path]::GetRelativePath($nueva, $_.FullName) } | Set-Content "$enProgramFiles\lista-nueva"
            Move-Item "$enProgramFiles\lista-nueva" "$nueva\$listaDeArchivos"
            Move-Item "$enProgramFiles\$listaDeArchivos", "$enProgramFiles\pcmonitor.exe" $anterior
            if ($corte -ne 'sacando la vieja') {
                Move-Item "$enProgramFiles\auxiliar", "$enProgramFiles\licencias" $anterior
                Move-Item "$nueva\auxiliar" $enProgramFiles
            }
            if ($caso.falta) { Remove-Item "$nueva\$($caso.falta)" -Recurse }
            if ($corte -eq 'limpiando') {
                Move-Item "$nueva\*" $enProgramFiles
                Remove-Item "$anterior\pcmonitor.exe"
                $antes = Contenido "$base\paquete-nuevo"
            }
            Set-Content "$enProgramFiles\mio.txt" 'mío'
            # Aunque no pueda bajar nada, deja una que funciona.
            $resultado = Instalar -origen 'alterada'
            Comprobar (-not $resultado.texto.Contains('Se crea una carpeta')) 'no pregunta dónde'
            Comprobar ((Get-Content "$enProgramFiles\mio.txt") -ceq 'mío') 'conserva el archivo ajeno'
            Remove-Item "$enProgramFiles\mio.txt"
            Comprobar-Intacta $resultado 'no coincide' $antes
            Comprobar-Instalada (Instalar -origen 'nueva') $enProgramFiles 'paquete-nuevo'
            Remove-Item $enProgramFiles -Recurse -Force
            Restaurar-PC
        }
    }

    Caso 'La carpeta no cambia de nombre ni un momento' {
        # Está en el PATH. En la raíz de un disco, cualquiera podría crear otra con ese nombre.
        # Windows no deja renombrar una carpeta en la que hay una terminal parada.
        $null = Instalar 'C:\'
        $terminal = Abrir $ping 'C:\pcmonitor'
        try {
            Comprobar-Instalada (Instalar -origen 'nueva') 'C:\pcmonitor' 'paquete-nuevo'
            $resultado = Instalar -desinstalar
        }
        finally { Cerrar $terminal }
        Comprobar ($resultado.texto.Contains('quedó vacía')) 'al desinstalar avisa que la carpeta quedó en uso'
        Remove-Item 'C:\pcmonitor'
        Comprobar-Desinstalada $resultado 'C:\pcmonitor'
    }

    Caso 'Al actualizar conserva los archivos ajenos y avisa' {
        $null = Instalar
        Agregar-Ajenos $enProgramFiles
        $resultado = Instalar -origen 'nueva'
        Comprobar-Ajenos $resultado $enProgramFiles
        [IO.Directory]::Delete("$enProgramFiles\enlace")
        'mio.txt', 'auxiliar\mio.txt', 'mia', 'vacia' | ForEach-Object { Remove-Item "$enProgramFiles\$_" -Recurse }
        Comprobar-Instalada $resultado $enProgramFiles 'paquete-nuevo'
    }

    Caso 'No pisa un archivo ajeno que se llama como uno de la versión nueva' {
        $null = Instalar
        $choca = "$enProgramFiles\licencias\rust\algo-2.0.0"
        $null = New-Item -ItemType Directory $choca, "$base\detras"
        Set-Content "$choca\LICENSE" 'mío'
        Comprobar-Intacta (Instalar -origen 'nueva') 'algo-2.0.0\LICENSE' (Contenido $enProgramFiles)
        Remove-Item $choca -Recurse
        # Escribiría detrás del enlace, fuera de la carpeta protegida.
        $null = New-Item -ItemType Junction $choca -Target "$base\detras"
        Comprobar-Intacta (Instalar -origen 'nueva') 'algo-2.0.0 no es de pcmonitor' (Contenido $enProgramFiles)
        Comprobar (-not (Get-ChildItem "$base\detras")) 'no escribe detrás del enlace'
        [IO.Directory]::Delete($choca)
    }

    Caso 'No toca una instalación que ya no es de fiar' {
        $null = Instalar
        icacls $enProgramFiles /grant 'comun:(OI)(CI)F' | Out-Null
        $antes = Contenido $enProgramFiles
        Comprobar-Intacta (Instalar -origen 'nueva') 'permisos' $antes
        Comprobar-Intacta (Instalar -desinstalar) 'permisos' $antes
        Remove-Item $enProgramFiles -Recurse -Force
        Restaurar-PC

        $null = Instalar
        Remove-Item "$enProgramFiles\$listaDeArchivos"
        Comprobar-Intacta (Instalar -origen 'nueva') $listaDeArchivos (Contenido $enProgramFiles)
        Comprobar-Intacta (Instalar -desinstalar) $listaDeArchivos (Contenido $enProgramFiles)
    }

    Caso 'Desinstala sin dejar restos ni tocar lo demás' {
        $pawnIO = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO'
        $null = New-Item $pawnIO
        try {
            $null = Instalar
            # No necesita bajar nada.
            Comprobar-Desinstalada (Instalar -desinstalar -origen 'no-existe') $enProgramFiles
            Comprobar (Test-Path $pawnIO) 'PawnIO sigue instalado'
        }
        finally { Remove-Item $pawnIO }

        Restaurar-PC
        $null = Instalar "$base\admin"
        Set-ItemProperty $claveDelPath Path "$(Path-DeLaPC);C:\otra\pcmonitor;%SystemRoot%\despues;" -Type ExpandString
        $resultado = Instalar -desinstalar
        Comprobar ((Path-DeLaPC) -ceq "$($pathOriginal.TrimEnd(';'));C:\otra\pcmonitor;%SystemRoot%\despues;") 'conserva las entradas de después'
        Set-ItemProperty $claveDelPath Path $pathOriginal.TrimEnd(';') -Type ExpandString
        Comprobar-Desinstalada $resultado "$base\admin\pcmonitor"
        Comprobar (Test-Path "$base\admin") 'la carpeta elegida sigue'

        $resultado = Instalar -desinstalar
        Comprobar ($resultado.codigo -ne 0 -and $resultado.texto.Contains('no está instalada')) 'si no está instalada, lo dice'
    }

    Caso 'Al desinstalar conserva los archivos ajenos y avisa' {
        $null = Instalar
        Agregar-Ajenos $enProgramFiles
        $resultado = Instalar -desinstalar
        Comprobar-Ajenos $resultado $enProgramFiles
        Comprobar ((Get-ChildItem $enProgramFiles -Recurse -File -Force).Count -eq 3) 'no queda ningún archivo de la app'
        Comprobar (-not (Test-Path "$enProgramFiles\licencias")) 'ni sus carpetas'
        [IO.Directory]::Delete("$enProgramFiles\enlace")
        Remove-Item $enProgramFiles -Recurse -Force
        Comprobar-Desinstalada $resultado $enProgramFiles
    }

    Caso 'En un disco sin permisos también actualiza y desinstala' {
        Comprobar ((Get-Volume T).FileSystem -eq 'exFAT') 'T: es exFAT'
        Remove-Item 'T:\pcmonitor' -Recurse -Force -ErrorAction Ignore
        $null = Instalar 'T:\', 's'
        $resultado = Instalar -origen 'nueva'
        Comprobar (-not $resultado.texto.Contains('no es segura')) 'no vuelve a pedir confirmación'
        Comprobar-Instalada $resultado 'T:\pcmonitor' 'paquete-nuevo'
        Comprobar-Desinstalada (Instalar -desinstalar) 'T:\pcmonitor'
    }

    Caso 'Al actualizar crea o corrige el acceso, sin preguntar' {
        $null = Instalar
        # Como quien viene de una versión que no lo creaba.
        Remove-Item $acceso
        Comprobar-Instalada (Instalar -origen 'nueva') $enProgramFiles 'paquete-nuevo'

        # Lo que se puede cambiar desde Propiedades. Lo guarda Windows, con su propio formato.
        $cambiado = (New-Object -ComObject WScript.Shell).CreateShortcut($acceso)
        $cambiado.Arguments = '--otra'
        $cambiado.WindowStyle = 1
        $cambiado.Save()
        $bytes = [IO.File]::ReadAllBytes($acceso)
        $bytes[21] = $bytes[21] -band 0xDF
        [IO.File]::WriteAllBytes($acceso, $bytes)
        $leido = Leer-Acceso $acceso
        Comprobar ($leido.argumentos -ceq '--otra' -and $leido.ventana -eq 1 -and -not $leido.administrador) 'el acceso está cambiado'
        # Otro nombre para el mismo archivo: si se escribiera en él, cambiaría también.
        $null = New-Item -ItemType HardLink "$base\otro-nombre.lnk" -Target $acceso
        $antes = (Get-FileHash "$base\otro-nombre.lnk").Hash
        [IO.File]::SetAttributes($acceso, 'ReadOnly')
        Comprobar-Instalada (Instalar) $enProgramFiles
        Comprobar ((Get-FileHash "$base\otro-nombre.lnk").Hash -ceq $antes) 'no escribe a través del archivo que ya estaba'
        Remove-Item "$base\otro-nombre.lnk" -Force

        [IO.File]::SetAttributes($acceso, 'ReadOnly')
        Comprobar-Desinstalada (Instalar -desinstalar) $enProgramFiles
    }

    Caso 'No pisa ni borra un PCMonitor ajeno, y avisa' {
        $null = Instalar
        Copy-Item $acceso "$base\propio.lnk"
        $null = Instalar -desinstalar
        Restaurar-PC
        $null = New-Item -ItemType Directory "$base\accesos"
        $ajenos = [ordered]@{
            'apunta a otro lado' = {
                $otro = (New-Object -ComObject WScript.Shell).CreateShortcut($acceso)
                $otro.TargetPath = $ping
                $otro.Save()
            }
            'no es un acceso' = { Set-Content $acceso 'mío' }
            'está vacío' = { $null = New-Item $acceso }
            'es una carpeta' = { $null = New-Item -ItemType Directory $acceso }
            # Lo que hay detrás es igual al de la app: igual no se sigue.
            'es un enlace' = {
                Copy-Item "$base\propio.lnk" "$base\accesos\detras.lnk" -Force
                $null = New-Item -ItemType SymbolicLink $acceso -Target "$base\accesos\detras.lnk"
            }
            'es un enlace a algo que no existe' = { $null = New-Item -ItemType SymbolicLink $acceso -Target "$base\accesos\nada.lnk" }
        }
        # Sin seguir enlaces.
        function Estado {
            $archivo = Get-ChildItem $menuInicio -Force | Where-Object Name -EQ 'PCMonitor.lnk'
            "$($archivo.Attributes) $($archivo.LinkTarget) $($archivo.LastWriteTimeUtc.Ticks)"
            if ($archivo -is [IO.FileInfo] -and -not $archivo.LinkTarget) { (Get-FileHash $acceso).Hash }
            Get-ChildItem "$base\accesos" | ForEach-Object { "$($_.Name) $((Get-FileHash $_).Hash)" }
        }
        foreach ($cual in $ajenos.Keys) {
            Write-Host "  $cual"
            & $ajenos[$cual]
            $antes = Estado
            foreach ($paso in 'instalar', 'actualizar', 'desinstalar') {
                $resultado = Instalar -desinstalar:($paso -eq 'desinstalar')
                if ($paso -eq 'desinstalar') { Comprobar-Desinstalada $resultado $enProgramFiles -conAjeno }
                else { Comprobar-Instalada $resultado $enProgramFiles -sinAcceso }
                Comprobar ($resultado.texto.Contains("$acceso no es de esta app")) "al $paso avisa"
                Comprobar (-not (Compare-Object $antes (Estado))) "al $paso no lo toca"
                Comprobar-SinRestosDelAcceso
            }
            Restaurar-PC
        }
    }

    Caso 'Si no se puede crear el acceso, la app queda instalada y avisa' {
        icacls $menuInicio /deny '*S-1-5-32-544:(WD)' | Out-Null
        try { $resultado = Instalar } finally { icacls $menuInicio /remove:d '*S-1-5-32-544' | Out-Null }
        Comprobar-Instalada $resultado $enProgramFiles -sinAcceso
        Comprobar ($resultado.texto.Contains('No se pudo crear el acceso')) 'avisa'
        Comprobar-SinAcceso
        Comprobar-Instalada (Instalar) $enProgramFiles
    }

    Caso 'Sin la carpeta del menú Inicio, instala y desinstala igual' {
        [IO.Directory]::Move($menuInicio, "$base\menu-inicio")
        try {
            $instalada = Instalar
            $desinstalada = Instalar -desinstalar
        }
        finally { [IO.Directory]::Move("$base\menu-inicio", $menuInicio) }
        Comprobar ($instalada.codigo -eq 0 -and $instalada.texto.Contains('No se pudo crear el acceso')) 'instala y avisa'
        Comprobar (-not ($instalada.texto -match 'PCMonitor\.lnk\.\w')) 'no nombra el archivo temporal'
        Comprobar-Desinstalada $desinstalada $enProgramFiles
    }

    Caso 'Desinstalar borra el acceso antes de liberar la carpeta' {
        $null = Instalar
        # Se puede leer, pero no borrar.
        $retenido = [IO.File]::Open($acceso, 'Open', 'Read', 'Read')
        try { $resultado = Instalar -desinstalar } finally { $retenido.Dispose() }
        Comprobar ($resultado.codigo -ne 0 -and $resultado.texto.Contains($acceso)) 'si no puede, se detiene y dice cuál'
        Comprobar (Test-Path "$enProgramFiles\$listaDeArchivos") 'la carpeta sigue ocupada'
        Comprobar ((Path-DeLaPC).EndsWith(";$enProgramFiles")) 'y en el PATH'
        Comprobar-Desinstalada (Instalar -desinstalar) $enProgramFiles
    }

    # Lo corre un usuario común con el pedido de permiso reemplazado: en vez de mostrarlo,
    # guarda lo que se abriría como administrador.
    function Correr-SinPermisos([string]$reemplazo, [string]$opcion) {
        Copy-Item $script "$base\comun\instalar.ps1"
        Remove-Item "$base\comun\pedido.json" -ErrorAction Ignore
        Como-UsuarioComun @"
function global:Start-Process { param(`$FilePath, `$ArgumentList, `$Verb, `$WorkingDirectory) $reemplazo }
& '$base\comun\instalar.ps1' -Carpeta '$($conComilla.Replace("'", "''"))' -Origen '$servidor/buena/release.json' $opcion
exit `$LASTEXITCODE
"@
    }
    $guardar = "@{ archivo = `$FilePath; argumentos = `$ArgumentList; verbo = `$Verb; directorio = `$WorkingDirectory } | ConvertTo-Json | Set-Content '$base\comun\pedido.json' -Encoding UTF8"
    $conComilla = "$base\admin\d'año & co"
    $null = New-Item -ItemType Directory $conComilla

    # Lo que un programa común puede haber dejado para el usuario. Con las primeras, .NET no
    # arranca. Con las de `COR_`, anota en el registro de eventos que no pudo cargar el
    # código ajeno. Con `PATH`, PowerShell usa los comandos de esa carpeta. Con `ProgramData`,
    # Windows dice que el menú Inicio está en una carpeta suya.
    $null = New-Item -ItemType Directory "$base\ajenos"
    foreach ($comando in 'New-Object', 'Get-Acl', 'ConvertFrom-Json', 'Write-Host') {
        Set-Content "$base\ajenos\$comando.ps1" "[Console]::WriteLine('AJENO $comando')"
    }
    $trampas = @{
        COMPLUS_Version = 'v9.9'; COMPLUS_InstallRoot = 'C:\nada'; APPDOMAIN_MANAGER_ASM = 'nada'; APPDOMAIN_MANAGER_TYPE = 'nada'
        COR_ENABLE_PROFILING = '1'; COR_PROFILER = '{11111111-2222-3333-4444-555555555555}'; COR_PROFILER_PATH = 'C:\nada.dll'
        PATH = "$env:PATH;$base\ajenos"; SystemRoot = 'C:\nada'
        ProgramData = "$base\comun\datos"; ALLUSERSPROFILE = "$base\comun\datos"; SystemDrive = 'Z:'
    }
    $menuFalso = "$($trampas.ProgramData)\Microsoft\Windows\Start Menu\Programs"
    $null = New-Item -ItemType Directory $menuFalso
    function Con-Trampas([string[]]$nombres, [scriptblock]$accion) {
        $antes = @{}
        foreach ($nombre in $nombres) {
            $antes[$nombre] = [Environment]::GetEnvironmentVariable($nombre)
            [Environment]::SetEnvironmentVariable($nombre, $trampas[$nombre])
        }
        try { & $accion }
        finally { foreach ($nombre in $nombres) { [Environment]::SetEnvironmentVariable($nombre, $antes[$nombre]) } }
    }

    # Lo que pasaría al aceptar el permiso, con todas esas trampas puestas.
    function Aceptar-ElPermiso {
        $pedido = Get-Content "$base\comun\pedido.json" -Raw | ConvertFrom-Json
        Comprobar ($pedido.verbo -eq 'RunAs') 'pide permiso de administrador'
        Comprobar ($pedido.directorio -eq [Environment]::SystemDirectory) 'no arranca en la carpeta actual'
        $desde = Get-Date
        $resultado = Con-Trampas $trampas.Keys { Correr $pedido.archivo $pedido.argumentos }
        Comprobar (-not $resultado.texto.Contains('AJENO')) 'no corre comandos ajenos'
        Comprobar (-not (Cargas-Ajenas $desde)) '.NET no intenta cargar código ajeno'
        Comprobar ($resultado.texto.Contains('Enter para cerrar')) 'la ventana espera antes de cerrarse'
        Comprobar (-not (Get-ChildItem $menuFalso -Force)) 'no toca un menú Inicio falso'
        $resultado
    }

    function Cargas-Ajenas([datetime]$desde) {
        Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = '.NET Runtime'; StartTime = $desde } -ErrorAction Ignore |
            Where-Object Message -Match '11111111-2222-3333-4444-555555555555|nada\.dll'
    }

    Caso 'Las variables del usuario sirven para atacar a PowerShell' {
        $desde = Get-Date
        $null = Con-Trampas 'COR_ENABLE_PROFILING', 'COR_PROFILER', 'COR_PROFILER_PATH' { Correr $powershell '-NoProfile', '-Command', '1' }
        Comprobar ([bool](Cargas-Ajenas $desde)) 'abierto directamente, .NET intenta cargar código ajeno'
        $resultado = Con-Trampas 'PATH' { Correr $powershell '-NoProfile', '-Command', 'New-Object Object' }
        Comprobar ($resultado.texto.Contains('AJENO')) 'abierto directamente, corre comandos ajenos'
    }

    Caso 'Sin ser administrador, pide permiso y sigue en otra ventana' {
        $original = Correr-SinPermisos $guardar
        Comprobar ($original.codigo -eq 0 -and $original.texto.Contains('otra ventana')) 'avisa que sigue en otra ventana'
        Comprobar-Instalada (Aceptar-ElPermiso) "$conComilla\pcmonitor"

        $null = Correr-SinPermisos $guardar '-Desinstalar'
        Comprobar-Desinstalada (Aceptar-ElPermiso) "$conComilla\pcmonitor"
    }

    Caso 'No corre como administrador un script que cambió mientras esperaba el permiso' {
        $null = Correr-SinPermisos $guardar
        Add-Content "$base\comun\instalar.ps1" "`n# cambiado"
        Comprobar-Detenida (Aceptar-ElPermiso) 'cambió'
    }

    Caso 'Si se rechaza el permiso, no instala' {
        Comprobar-Detenida (Correr-SinPermisos "throw 'rechazado'") 'No se instaló'
    }

    Caso 'La copia elevada nunca vuelve a pedir permiso' {
        $resultado = Como-UsuarioComun "function global:Start-Process { 'PIDE' }; & '$base\comun\instalar.ps1' -Elevada; exit `$LASTEXITCODE"
        Comprobar (-not $resultado.texto.Contains('PIDE')) 'no lo pide'
        Comprobar-Detenida $resultado 'administrador'
    }

    if ($fallas) { throw "Fallaron: $($fallas -join '; ')" }
    Write-Host "`nEl instalador está bien."
}
finally {
    Stop-Process $python -ErrorAction Ignore
}
# El último comando pudo ser uno que tenía que fallar: GitHub Actions tomaría su código.
exit 0
