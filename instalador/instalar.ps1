#Requires -Version 5.1
<#
Instala pcmonitor: baja la última versión de GitHub, comprueba su huella y la deja en una
carpeta que solo un administrador puede modificar.

    powershell -ExecutionPolicy Bypass -File .\instalar.ps1

Tiene que andar con el PowerShell 5.1 que trae Windows. Está guardado con BOM porque, sin
eso, esa versión lee mal los acentos.
#>
param(
    # Si no viene, la pregunta.
    [string]$Carpeta,
    # Solo para las pruebas.
    [string]$Origen = 'https://api.github.com/repos/MatiasLimina/PCMonitorCLI/releases/latest'
)
$ErrorActionPreference = 'Stop'
# La lista del usuario puede tener módulos que reemplacen a los de Windows.
$env:PSModulePath = "$PSHOME\Modules"

$claveDelPath = 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
# Administradores y el sistema, todo; los demás, leer y ejecutar. `OW` le saca al dueño de
# un archivo el poder de cambiarle los permisos: puede ser tu cuenta, sin ser administrador.
$permisos = 'O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)'

function Es-Admin {
    $identidad = [Security.Principal.WindowsIdentity]::GetCurrent()
    ([Security.Principal.WindowsPrincipal]$identidad).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Bajar([string]$url) {
    $cliente = New-Object Net.WebClient
    # GitHub lo exige.
    $cliente.Headers['User-Agent'] = 'pcmonitor-instalador'
    try { , $cliente.DownloadData($url) }
    catch { throw "No se pudo bajar $url. $($_.Exception.GetBaseException().Message)" }
    finally { $cliente.Dispose() }
}

# Queda en memoria: en el disco, otro programa podría cambiarlo después de comprobarlo.
function Bajar-Paquete {
    $release = [Text.Encoding]::UTF8.GetString((Bajar $Origen)) | ConvertFrom-Json
    $zip = @($release.assets | Where-Object { $_.name -match '^pcmonitor-[\w.+-]+-windows-x64\.zip$' })
    $huella = @($release.assets | Where-Object { $zip -and $_.name -ceq "$($zip[0].name).sha256" })
    if ($zip.Count -ne 1 -or $huella.Count -ne 1) { throw 'La última versión publicada no tiene un paquete para instalar.' }

    Write-Host "Bajando $($zip[0].name)..."
    $bytes = Bajar $zip[0].browser_download_url
    $publicada = [Text.Encoding]::UTF8.GetString((Bajar $huella[0].browser_download_url)).Trim()
    $sha256 = [Security.Cryptography.SHA256]::Create()
    $real = [BitConverter]::ToString($sha256.ComputeHash($bytes)).Replace('-', '').ToLowerInvariant()
    if ($publicada -cne "$real  $($zip[0].name)") {
        throw 'La huella SHA-256 del paquete no coincide con la publicada: la descarga está incompleta o alterada.'
    }
    , $bytes
}

function Elegir-Carpeta {
    $sugerida = [Environment]::GetFolderPath('ProgramFiles')
    $elegida = $Carpeta
    if (-not $elegida) {
        Write-Host 'Se crea una carpeta pcmonitor adentro de la que elijas.'
        $elegida = Read-Host "Carpeta (Enter para usar $sugerida)"
    }
    $elegida = "$elegida".Trim(' "')
    if (-not $elegida) { return $sugerida }
    # `;` y `%` tienen otro significado en el PATH.
    if ($elegida -notmatch '^[A-Za-z]:[\\/][^;%]*$' -or -not [IO.Directory]::Exists($elegida)) {
        throw "Esa carpeta no sirve: $elegida. Tiene que existir, estar en un disco de esta PC y no llevar ; ni % en el nombre."
    }
    [IO.Path]::GetFullPath($elegida)
}

function Crear-Protegida([string]$ruta) {
    if (Test-Path -LiteralPath $ruta) {
        if ([IO.File]::GetAttributes($ruta) -band [IO.FileAttributes]::ReparsePoint) {
            throw "$ruta es un enlace a otra carpeta. No se tocó nada."
        }
        if (-not [IO.Directory]::Exists($ruta) -or @([IO.Directory]::GetFileSystemEntries($ruta))) {
            throw "$ruta ya existe y tiene archivos. No se tocó nada. Movelos a otro lado o elegí otra carpeta."
        }
        # Está vacía, pero puede ser de otro. Se crea de nuevo.
        [IO.Directory]::Delete($ruta)
    }
    $seguridad = New-Object Security.AccessControl.DirectorySecurity
    $seguridad.SetSecurityDescriptorSddlForm($permisos)
    # Nace protegida: no hay un momento en el que otro pueda meter algo.
    if ($PSVersionTable.PSEdition -eq 'Core') { $null = [IO.FileSystemAclExtensions]::CreateDirectory($seguridad, $ruta) }
    else { $null = [IO.Directory]::CreateDirectory($ruta, $seguridad) }
    # Si otro la creó justo antes, Windows no avisa. Pero un usuario común no puede ponerle
    # como dueño a los Administradores.
    $partes = [Security.AccessControl.AccessControlSections]'Owner, Access'
    $real = (Get-Acl -LiteralPath $ruta).GetSecurityDescriptorSddlForm($partes)
    if ($real -cne $seguridad.GetSecurityDescriptorSddlForm($partes)) { throw "Windows no protegió $ruta como se le pidió ($real)." }
}

function Descomprimir([byte[]]$bytes, [string]$destino) {
    Add-Type -AssemblyName System.IO.Compression
    $flujo = New-Object IO.MemoryStream(, $bytes)
    $zip = New-Object IO.Compression.ZipArchive($flujo)
    foreach ($entrada in $zip.Entries) {
        $nombre = $entrada.FullName.Replace('/', '\')
        if ($nombre.EndsWith('\')) { continue }
        $ruta = [IO.Path]::GetFullPath("$destino\$nombre")
        if (-not $ruta.StartsWith("$destino\", [StringComparison]::OrdinalIgnoreCase)) {
            throw "El paquete quiere escribir fuera de su carpeta: $nombre"
        }
        $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($ruta))
        $origen = $entrada.Open()
        $archivo = [IO.File]::Open($ruta, [IO.FileMode]::CreateNew)
        try { $origen.CopyTo($archivo) } finally { $archivo.Dispose() }
    }
}

function Leer-Path {
    $clave = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey($claveDelPath)
    # Sin expandir: %SystemRoot% tiene que seguir escrito así.
    "$($clave.GetValue('Path', '', 'DoNotExpandEnvironmentNames'))"
}

function Exigir-QueNoEsteInstalada {
    foreach ($entrada in (Leer-Path).Split(';')) {
        if ($entrada -like '?:*\pcmonitor' -and [IO.File]::Exists("$entrada\pcmonitor.exe")) {
            throw "pcmonitor ya está instalada en $entrada. Este script todavía no actualiza."
        }
    }
}

function Agregar-AlPath([string]$ruta) {
    $clave = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey($claveDelPath, $true)
    $actual = (Leer-Path).TrimEnd(';')
    if ($actual.Split(';') -notcontains $ruta) {
        $clave.SetValue('Path', "$actual;$ruta", $clave.GetValueKind('Path'))
    }
    # Borra una variable que no existe. Solo sirve para que Windows avise del cambio, así
    # las terminales nuevas lo ven sin reiniciar.
    [Environment]::SetEnvironmentVariable('pcmonitor-instalador', $null, 'Machine')
}

function Avisar-SiFaltaPawnIO {
    if (-not (Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO')) {
        Write-Host ''
        Write-Host 'Falta el driver PawnIO (temperatura del CPU, ventiladores). Instalalo con `winget install namazso.PawnIO` o desde pawnio.eu.'
    }
}

function Instalar {
    # Uno de 32 bits ve otro Program Files y otro registro.
    if (-not [Environment]::Is64BitProcess) { throw 'Hace falta la versión de 64 bits de PowerShell.' }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    # Sin esto, mostrar el progreso hace todo más lento.
    $ProgressPreference = 'SilentlyContinue'

    Exigir-QueNoEsteInstalada
    $destino = [IO.Path]::Combine((Elegir-Carpeta), 'pcmonitor')
    $paquete = Bajar-Paquete
    Crear-Protegida $destino
    $lista = $false
    try {
        Descomprimir $paquete $destino
        Agregar-AlPath $destino
        $lista = $true
    }
    finally {
        if (-not $lista) { [IO.Directory]::Delete($destino, $true) }
    }
    Write-Host "Listo: pcmonitor quedó en $destino. Abrí una terminal nueva y escribí pcmonitor."
    Avisar-SiFaltaPawnIO
}

$codigo = 0
try { Instalar }
catch {
    Write-Host "No se instaló pcmonitor. $($_.Exception.GetBaseException().Message)" -ForegroundColor Red
    $codigo = 1
}
exit $codigo
