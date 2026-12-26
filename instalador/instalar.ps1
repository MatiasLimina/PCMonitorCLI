#Requires -Version 5.1
<#
Instala pcmonitor: baja la última versión de GitHub, comprueba su huella y la deja en una
carpeta que solo un administrador puede modificar. Si la que elegís no lo permite, avisa.

    powershell -ExecutionPolicy Bypass -File .\instalar.ps1

Tiene que andar con el PowerShell 5.1 que trae Windows. Está guardado con BOM porque, sin
eso, esa versión lee mal los acentos.
#>
param(
    # Si no viene, la pregunta.
    [string]$Carpeta,
    # Solo para las pruebas.
    [string]$Origen = 'https://api.github.com/repos/MatiasLimina/PCMonitorCLI/releases/latest',
    # Interna: la recibe la copia que se abre como administrador.
    [switch]$Elevada
)
$ErrorActionPreference = 'Stop'
# Las listas del usuario pueden tener comandos que reemplacen a los de Windows. Va antes que
# cualquier otro comando.
$env:PATH = [Environment]::SystemDirectory
$env:PSModulePath = "$PSHOME\Modules"

$claveDelPath = 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
# Administradores y el sistema, todo; los usuarios comunes, leer y ejecutar. `OW` le saca al dueño de
# un archivo el poder de cambiarle los permisos: puede ser tu cuenta, sin ser administrador.
$permisos = 'O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)'

function Es-Admin {
    $identidad = [Security.Principal.WindowsIdentity]::GetCurrent()
    ([Security.Principal.WindowsPrincipal]$identidad).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Huella([byte[]]$bytes) {
    [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($bytes)).Replace('-', '').ToLowerInvariant()
}

# Abre este mismo script como administrador, en otra ventana.
function Pedir-Permiso([string]$script) {
    $sistema = [Environment]::SystemDirectory
    $textos = @{
        script = $script
        huella = Huella ([IO.File]::ReadAllBytes($script))
        carpeta = $Carpeta
        origen = $Origen
    }
    foreach ($nombre in @($textos.Keys)) {
        # Una comilla doble cortaría el comando, y `%` lo cambia `cmd`.
        if ($textos[$nombre] -match '["%]') { throw "No se puede usar una comilla doble ni %: $($textos[$nombre])" }
        $textos[$nombre] = "'$([Management.Automation.Language.CodeGeneration]::EscapeSingleQuotedStringContent($textos[$nombre]))'"
    }
    # Mientras esperás para aceptar, otro programa podría cambiar el script. Por eso se
    # comprueba y se corre lo mismo que se leyó, sin volver al archivo.
    $comando = "`$ErrorActionPreference = 'Stop'; `$env:PSModulePath = `$PSHOME + '\Modules'; " +
        "`$b = [IO.File]::ReadAllBytes($($textos.script)); " +
        "if ([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash(`$b)).Replace('-', '') -eq $($textos.huella)) " +
        "{ & ([scriptblock]::Create([Text.Encoding]::UTF8.GetString(`$b).TrimStart([char]0xFEFF))) -Carpeta $($textos.carpeta) -Origen $($textos.origen) -Elevada } " +
        "else { Write-Host 'No se instaló pcmonitor. El script cambió mientras esperaba el permiso. Bajalo de nuevo.'; Write-Host 'Apretá Enter para cerrar.'; `$null = Read-Host; exit 1 }"
    # Un programa común puede dejar variables para tu usuario que hagan que PowerShell corra
    # código suyo al arrancar. Por eso `cmd` las vacía o las corrige antes de abrirlo.
    $variables = 'COR_ENABLE_PROFILING=', 'APPDOMAIN_MANAGER_ASM=', 'APPDOMAIN_MANAGER_TYPE=', 'COMPLUS_Version=', 'COMPLUS_InstallRoot=',
        "PATH=$sistema", "SystemRoot=$([IO.Path]::GetDirectoryName($sistema))" | ForEach-Object { "set $_& " }
    $powershell = "$sistema\WindowsPowerShell\v1.0\powershell.exe"
    $argumentos = "/d /v:off /s /c `"$(-join $variables)`"$powershell`" -NoProfile -ExecutionPolicy Bypass -Command `"$comando`"`""
    Write-Host 'Para instalar hacen falta permisos de administrador. Aceptá el pedido de Windows.'
    # No la carpeta actual, que puede tener algo ajeno.
    try { Start-Process -FilePath "$sistema\cmd.exe" -ArgumentList $argumentos -Verb RunAs -WorkingDirectory $sistema }
    catch { throw "Windows no dio el permiso de administrador. $($_.Exception.GetBaseException().Message)" }
    Write-Host 'La instalación sigue en otra ventana.'
}

function Bajar([string]$url) {
    $cliente = New-Object Net.WebClient
    # GitHub lo exige.
    $cliente.Headers['User-Agent'] = 'pcmonitor-instalador'
    # Sin el proxy del usuario: un programa común puede cambiarlo y contestar por GitHub.
    $cliente.Proxy = $null
    try { , $cliente.DownloadData($url) }
    catch { throw "No se pudo bajar $url. $($_.Exception.GetBaseException().Message)" }
    finally { $cliente.Dispose() }
}

# Queda en memoria: en el disco, otro programa podría cambiarlo después de comprobarlo.
function Bajar-Paquete {
    $release = [Text.Encoding]::UTF8.GetString((Bajar $Origen)) | ConvertFrom-Json
    $zip = @($release.assets | Where-Object { $_.name -match '^pcmonitor-[\w.+-]+-windows-x64\.zip$' })
    $archivoDeHuella = @($release.assets | Where-Object { $zip -and $_.name -ceq "$($zip[0].name).sha256" })
    if ($zip.Count -ne 1 -or $archivoDeHuella.Count -ne 1) { throw 'La última versión publicada no tiene un paquete para instalar.' }

    Write-Host "Bajando $($zip[0].name)..."
    $bytes = Bajar $zip[0].browser_download_url
    $publicada = [Text.Encoding]::UTF8.GetString((Bajar $archivoDeHuella[0].browser_download_url)).Trim()
    if ($publicada -cne "$(Huella $bytes)  $($zip[0].name)") {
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
    $elegida = [IO.Path]::GetFullPath($elegida)
    if ((New-Object IO.DriveInfo $elegida).DriveType -notin 'Fixed', 'Removable') {
        throw "Esa carpeta no sirve: $elegida. Tiene que estar en un disco de esta PC."
    }
    Exigir-SinEnlaces $elegida
    $elegida
}

# La carpeta y todas las que la contienen, hasta la raíz del disco.
function Tramos([string]$ruta) {
    if ($ruta -ne [IO.Path]::GetPathRoot($ruta)) { $ruta = $ruta.TrimEnd('\') }
    while ($ruta) {
        $ruta
        $ruta = [IO.Path]::GetDirectoryName($ruta)
    }
}

# Los permisos que se miran son los del destino, pero el enlace lo puede cambiar otro.
function Exigir-SinEnlaces([string]$ruta) {
    foreach ($tramo in Tramos $ruta) {
        if ($tramo -ne [IO.Path]::GetPathRoot($tramo) -and [IO.File]::GetAttributes($tramo) -band [IO.FileAttributes]::ReparsePoint) {
            throw "$tramo es un enlace a otra carpeta. Elegí la carpeta real."
        }
    }
}

function Formato([string]$ruta) { (New-Object IO.DriveInfo $ruta).DriveFormat }

function Disco-ConPermisos([string]$ruta) { (Formato $ruta) -in 'NTFS', 'ReFS' }

# Proteger la carpeta de la app no alcanza si alguien puede correr de lugar la que la
# contiene y poner otra con el mismo nombre.
function Puede-ReemplazarlaCualquiera([string]$ruta) {
    # Administradores, el sistema, TrustedInstaller, y el dueño, que se mira aparte.
    $confiables = 'S-1-5-32-544', 'S-1-5-18', 'S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464', 'S-1-3-0', 'S-1-3-4'
    $peligrosos = [Security.AccessControl.FileSystemRights]'DeleteSubdirectoriesAndFiles, ChangePermissions, TakeOwnership'
    # La raíz de un disco no se puede renombrar.
    if ($ruta -ne [IO.Path]::GetPathRoot($ruta)) { $peligrosos = $peligrosos -bor [Security.AccessControl.FileSystemRights]::Delete }
    # `GENERIC_ALL`, que no tiene nombre en .NET.
    $peligrosos = [int]$peligrosos -bor 0x10000000

    $sid = [Security.Principal.SecurityIdentifier]
    $acl = Get-Acl -LiteralPath $ruta
    if ($acl.GetOwner($sid).Value -notin $confiables) { return $true }
    foreach ($regla in $acl.GetAccessRules($true, $true, $sid)) {
        $soloHeredan = $regla.PropagationFlags -band [Security.AccessControl.PropagationFlags]::InheritOnly
        if ($regla.AccessControlType -eq 'Allow' -and -not $soloHeredan -and
            $regla.IdentityReference.Value -notin $confiables -and ([int]$regla.FileSystemRights -band $peligrosos)) { return $true }
    }
    $false
}

function Confirmar-SiEsInsegura([string]$elegida) {
    if (-not (Disco-ConPermisos $elegida)) {
        $motivo = "el disco usa $(Formato $elegida), que no tiene permisos: cualquier programa puede cambiar los archivos de la app"
    }
    else {
        $reemplazable = Tramos $elegida | Where-Object { Puede-ReemplazarlaCualquiera $_ } | Select-Object -First 1
        if (-not $reemplazable) { return }
        $motivo = "cualquier programa puede reemplazar $reemplazable por otra"
    }
    Write-Host ''
    Write-Host "Esa carpeta no es segura: $motivo." -ForegroundColor Yellow
    Write-Host 'pcmonitor corre como administrador, y la carpeta queda en el PATH de toda la PC. Un programa malicioso podría aprovecharlo para conseguir esos permisos.'
    Write-Host "Es más seguro usar $([Environment]::GetFolderPath('ProgramFiles')) o la raíz de un disco NTFS, como D:\."
    if ((Read-Host '¿Instalar ahí igual? (s/N)') -notin 's', 'si', 'sí') { throw 'Elegí otra carpeta y volvé a correr el script.' }
}

function Crear-Protegida([string]$ruta) {
    if (Test-Path -LiteralPath $ruta) {
        Exigir-SinEnlaces $ruta
        if (-not [IO.Directory]::Exists($ruta) -or @([IO.Directory]::GetFileSystemEntries($ruta))) {
            throw "$ruta ya existe y tiene archivos. No se tocó nada. Movelos a otro lado o elegí otra carpeta."
        }
        # Está vacía, pero puede ser de otro. Se crea de nuevo.
        [IO.Directory]::Delete($ruta)
    }
    $seguridad = New-Object Security.AccessControl.DirectorySecurity
    $seguridad.SetSecurityDescriptorSddlForm($permisos)
    # Nace protegida, si el disco lo permite: no hay un momento en el que otro pueda meter algo.
    if ($PSVersionTable.PSEdition -eq 'Core') { $null = [IO.FileSystemAclExtensions]::CreateDirectory($seguridad, $ruta) }
    else { $null = [IO.Directory]::CreateDirectory($ruta, $seguridad) }
    # Mientras bajaba el paquete, otro pudo cambiar una carpeta vacía por un enlace. Ahora
    # que no están vacías, Windows ya no lo deja.
    Exigir-SinEnlaces $ruta
    if (-not (Disco-ConPermisos $ruta)) { return }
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
        $contenido = $entrada.Open()
        $archivo = [IO.File]::Open($ruta, [IO.FileMode]::CreateNew)
        try { $contenido.CopyTo($archivo) } finally { $archivo.Dispose() }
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
    $elegida = Elegir-Carpeta
    Confirmar-SiEsInsegura $elegida
    $destino = [IO.Path]::Combine($elegida, 'pcmonitor')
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
try {
    if (Es-Admin) { Instalar }
    # Que la copia elevada nunca vuelva a pedir es lo que impide un ciclo.
    elseif ($Elevada) { throw 'Hacen falta permisos de administrador.' }
    else { Pedir-Permiso $PSCommandPath }
}
catch {
    Write-Host "No se instaló pcmonitor. $($_.Exception.GetBaseException().Message)" -ForegroundColor Red
    $codigo = 1
}
# Su ventana se cierra al terminar y se llevaría el mensaje.
if ($Elevada) {
    Write-Host "`nApretá Enter para cerrar."
    $null = Read-Host
}
exit $codigo
