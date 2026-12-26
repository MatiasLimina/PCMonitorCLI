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
$claveDelPath = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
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

function Restaurar-Path { Set-ItemProperty $claveDelPath Path $pathOriginal -Type ExpandString }
Restaurar-Path

# Cada caso arranca sin nada instalado. Uno que falla no impide ver los demás.
function Caso([string]$nombre, [scriptblock]$prueba) {
    Write-Host "`n$nombre"
    try { & $prueba }
    catch {
        Write-Host "  MAL: $_" -ForegroundColor Red
        $script:fallas += $nombre
    }
    finally {
        Remove-Item $enProgramFiles -Recurse -Force -ErrorAction Ignore
        Restaurar-Path
    }
}

# Contesta las preguntas en orden y devuelve lo que se vio en pantalla.
function Instalar([string[]]$respuestas = @(''), [string]$origen = 'buena', [string]$programa = $powershell) {
    $salida = ($respuestas -join "`n") + "`n" |
        & $programa -NoProfile -ExecutionPolicy Bypass -File $script -Origen "$servidor/$origen/release.json" 2>&1 | Out-String
    Write-Host ($salida -replace '(?m)^', '    | ')
    @{ codigo = $LASTEXITCODE; texto = $salida -replace '\s+', ' ' }
}

function Comprobar-Instalada($resultado, [string]$carpeta) {
    Comprobar ($resultado.codigo -eq 0) 'termina bien'
    $diferencias = Compare-Object (Contenido "$base\paquete") (Contenido $carpeta)
    Comprobar (-not $diferencias) "$carpeta tiene lo mismo que el paquete $($diferencias.InputObject)"
    Comprobar ((Path-DeLaPC) -ceq "$($pathOriginal.TrimEnd(';'));$carpeta") 'el PATH suma la carpeta y conserva lo demás'
    Comprobar ((Get-Item $claveDelPath).GetValueKind('Path') -eq 'ExpandString') 'el PATH conserva su tipo'
}

function Comprobar-Detenida($resultado, [string]$mensaje) {
    Comprobar ($resultado.codigo -ne 0) 'termina con error'
    Comprobar ($resultado.texto.Contains($mensaje)) "dice '$mensaje'"
    Comprobar (-not (Test-Path $enProgramFiles)) 'no queda nada en Program Files'
    Comprobar ((Path-DeLaPC) -ceq $pathOriginal) 'el PATH queda igual'
}

function Contenido([string]$carpeta) {
    Get-ChildItem $carpeta -Recurse -File | ForEach-Object {
        "$([IO.Path]::GetRelativePath($carpeta, $_.FullName)) $((Get-FileHash $_).Hash)"
    }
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

    Caso 'Se detiene si ya está instalada en otra carpeta' {
        $resultado = Instalar "$base\admin"
        Comprobar ($resultado.codigo -eq 0) 'la primera termina bien'
        Comprobar (-not $resultado.texto.Contains('no es segura')) 'no pide confirmación si la carpeta es segura'
        $pathConLaApp = Path-DeLaPC
        $resultado = Instalar
        Comprobar ((Path-DeLaPC) -ceq $pathConLaApp) 'el PATH no cambia'
        Restaurar-Path
        Comprobar-Detenida $resultado 'ya está instalada'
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
            Restaurar-Path
        }
    }

    Caso 'La raíz del disco es segura' {
        $resultado = Instalar 'C:\'
        Comprobar (-not $resultado.texto.Contains('no es segura')) 'no pide confirmación'
        Comprobar-Instalada $resultado 'C:\pcmonitor'
    }

    # Lo corre un usuario común con el pedido de permiso reemplazado: en vez de mostrarlo,
    # guarda lo que se abriría como administrador.
    function Correr-SinPermisos([string]$reemplazo) {
        Copy-Item $script "$base\comun\instalar.ps1"
        Remove-Item "$base\comun\pedido.json" -ErrorAction Ignore
        Como-UsuarioComun @"
function global:Start-Process { param(`$FilePath, `$ArgumentList, `$Verb, `$WorkingDirectory) $reemplazo }
& '$base\comun\instalar.ps1' -Carpeta '$($conComilla.Replace("'", "''"))' -Origen '$servidor/buena/release.json'
exit `$LASTEXITCODE
"@
    }
    $guardar = "@{ archivo = `$FilePath; argumentos = `$ArgumentList; verbo = `$Verb; directorio = `$WorkingDirectory } | ConvertTo-Json | Set-Content '$base\comun\pedido.json' -Encoding UTF8"
    $conComilla = "$base\admin\d'año & co"
    $null = New-Item -ItemType Directory $conComilla

    # Lo que un programa común puede haber dejado para el usuario. Con las primeras, .NET no
    # arranca. Con las de `COR_`, anota en el registro de eventos que no pudo cargar el
    # código ajeno. Con `PATH`, PowerShell usa los comandos de esa carpeta.
    $null = New-Item -ItemType Directory "$base\ajenos"
    foreach ($comando in 'New-Object', 'Get-Acl', 'ConvertFrom-Json', 'Write-Host') {
        Set-Content "$base\ajenos\$comando.ps1" "[Console]::WriteLine('AJENO $comando')"
    }
    $trampas = @{
        COMPLUS_Version = 'v9.9'; COMPLUS_InstallRoot = 'C:\nada'; APPDOMAIN_MANAGER_ASM = 'nada'; APPDOMAIN_MANAGER_TYPE = 'nada'
        COR_ENABLE_PROFILING = '1'; COR_PROFILER = '{11111111-2222-3333-4444-555555555555}'; COR_PROFILER_PATH = 'C:\nada.dll'
        PATH = "$env:PATH;$base\ajenos"; SystemRoot = 'C:\nada'
    }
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
