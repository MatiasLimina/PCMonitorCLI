#Requires -Version 5.1
<#
Instala pcmonitor: baja la última versión de GitHub, comprueba su huella y la deja en una
carpeta que solo un administrador puede modificar. Si la que elegís no lo permite, avisa.

    powershell -ExecutionPolicy Bypass -File .\instalar.ps1

Si ya está instalada, la actualiza en la misma carpeta. Con -Desinstalar, la saca.

Tiene que andar con el PowerShell 5.1 que trae Windows. Está guardado con BOM porque, sin
eso, esa versión lee mal los acentos.
#>
param(
    # Si no viene, la pregunta.
    [string]$Carpeta,
    [switch]$Desinstalar,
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
# Windows las usa para decir dónde están el menú Inicio y el escritorio, y un programa común las puede
# cambiar: el script escribiría y borraría como administrador donde ese programa quiera. En esa clave,
# solo escribe un administrador. Va antes de preguntar por la carpeta, porque Windows recuerda la respuesta.
$perfiles = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey('SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList')
foreach ($nombre in 'ProgramData', 'Public') {
    $real = $perfiles.GetValue($nombre, $null, 'DoNotExpandEnvironmentNames') -replace '^%SystemDrive%', $env:PATH.Substring(0, 2)
    [Environment]::SetEnvironmentVariable($nombre, $real)
}

$claveDelPath = 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
# Administradores y el sistema, todo; los usuarios comunes, leer y ejecutar. `OW` le saca al dueño de
# un archivo el poder de cambiarle los permisos: puede ser tu cuenta, sin ser administrador.
$permisosDeLaCarpeta = 'O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)'
# Los mismos, para un archivo solo.
$permisosDelAcceso = 'O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;0x1200a9;;;BU)(A;;0x1200a9;;;OW)'

# Queda en la carpeta de la app. Lo que no figura ahí es ajeno.
$archivoDeLista = 'archivos-instalados.txt'
# Para actualizar. Van adentro de la carpeta de la app, que así nunca cambia de nombre: está en
# el PATH, y si el nombre quedara libre un momento, otro programa podría ocuparlo.
$carpetaNueva = 'pcmonitor.nueva'
$carpetaAnterior = 'pcmonitor.anterior'
# Para los mensajes. Es una tabla porque las funciones pueden cambiarla.
$estado = @{ accion = if ($Desinstalar) { 'desinstaló' } else { 'instaló' } }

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
        "{ & ([scriptblock]::Create([Text.Encoding]::UTF8.GetString(`$b).TrimStart([char]0xFEFF))) -Carpeta $($textos.carpeta) -Origen $($textos.origen) $(if ($Desinstalar) { '-Desinstalar ' })-Elevada } " +
        "else { Write-Host 'No se $($estado.accion) pcmonitor. El script cambió mientras esperaba el permiso. Bajalo de nuevo.'; Write-Host 'Apretá Enter para cerrar.'; `$null = Read-Host; exit 1 }"
    # Un programa común puede dejar variables para tu usuario que hagan que PowerShell corra
    # código suyo al arrancar. Por eso `cmd` las vacía o las corrige antes de abrirlo.
    $variables = 'COR_ENABLE_PROFILING=', 'APPDOMAIN_MANAGER_ASM=', 'APPDOMAIN_MANAGER_TYPE=', 'COMPLUS_Version=', 'COMPLUS_InstallRoot=',
        "PATH=$sistema", "SystemRoot=$([IO.Path]::GetDirectoryName($sistema))" | ForEach-Object { "set $_& " }
    $powershell = "$sistema\WindowsPowerShell\v1.0\powershell.exe"
    $argumentos = "/d /v:off /s /c `"$(-join $variables)`"$powershell`" -NoProfile -ExecutionPolicy Bypass -Command `"$comando`"`""
    Write-Host 'Hacen falta permisos de administrador. Aceptá el pedido de Windows.'
    # No la carpeta actual, que puede tener algo ajeno.
    try { Start-Process -FilePath "$sistema\cmd.exe" -ArgumentList $argumentos -Verb RunAs -WorkingDirectory $sistema }
    catch { throw "Windows no dio el permiso de administrador. $($_.Exception.GetBaseException().Message)" }
    Write-Host 'Sigue en otra ventana.'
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
    $seguridad.SetSecurityDescriptorSddlForm($permisosDeLaCarpeta)
    # Nace protegida, si el disco lo permite: no hay un momento en el que otro pueda meter algo.
    if ($PSVersionTable.PSEdition -eq 'Core') { $null = [IO.FileSystemAclExtensions]::CreateDirectory($seguridad, $ruta) }
    else { $null = [IO.Directory]::CreateDirectory($ruta, $seguridad) }
    # Si otro la creó justo antes, Windows no avisa. Y mientras bajaba el paquete, otro pudo
    # cambiar una carpeta vacía por un enlace. Ahora que no están vacías, Windows ya no lo deja.
    Exigir-Protegida $ruta
}

# Que tenga los permisos que le pone este script. Un usuario común no puede imitarlos, porque
# no puede ponerle como dueño a los Administradores.
function Exigir-Protegida([string]$ruta) {
    Exigir-SinEnlaces $ruta
    if (-not (Disco-ConPermisos $ruta)) { return }
    $esperados = New-Object Security.AccessControl.DirectorySecurity
    $esperados.SetSecurityDescriptorSddlForm($permisosDeLaCarpeta)
    $partes = [Security.AccessControl.AccessControlSections]'Owner, Access'
    $reales = (Get-Acl -LiteralPath $ruta).GetSecurityDescriptorSddlForm($partes)
    if ($reales -cne $esperados.GetSecurityDescriptorSddlForm($partes)) {
        throw "$ruta no tiene los permisos que le pone este script ($reales), así que otro programa pudo cambiarla. No se tocó. Si no los cambiaste vos, no abras pcmonitor. Borrá esa carpeta y volvé a instalar."
    }
}

function Tiene-Lista([string]$ruta) { [IO.File]::Exists("$ruta\$archivoDeLista") }

function Leer-Lista([string]$ruta) {
    $archivoDeLista
    [IO.File]::ReadAllLines("$ruta\$archivoDeLista")
}

# Los archivos de una carpeta y las subcarpetas vacías, que terminan en `\`. Un enlace a otra
# carpeta cuenta como un archivo: no se mira adentro.
function Contenido([string]$ruta, [string]$prefijo = '') {
    foreach ($hijo in [IO.Directory]::GetFileSystemEntries("$ruta\$prefijo")) {
        $nombre = $prefijo + [IO.Path]::GetFileName($hijo)
        $atributos = [IO.File]::GetAttributes($hijo)
        if (-not ($atributos -band [IO.FileAttributes]::Directory) -or $atributos -band [IO.FileAttributes]::ReparsePoint) { $nombre }
        elseif ([IO.Directory]::GetFileSystemEntries($hijo)) { Contenido $ruta "$nombre\" }
        else { "$nombre\" }
    }
}

function Es-DeLaApp([string]$nombre, [string[]]$lista) {
    if (-not $nombre.EndsWith('\')) { return $lista -contains $nombre }
    # Una carpeta de la app puede haber quedado vacía si algo se cortó.
    [bool]($lista | Where-Object { $_.StartsWith($nombre, [StringComparison]::OrdinalIgnoreCase) })
}

function Ajenos([string]$ruta) {
    $lista = Leer-Lista $ruta
    Contenido $ruta | Where-Object { -not (Es-DeLaApp $_ $lista) }
}

# Las que contenían a ese archivo y ya no tienen nada.
function Quitar-CarpetasVacias([string]$ruta, [string]$nombre) {
    while ($nombre = [IO.Path]::GetDirectoryName($nombre)) {
        if ([IO.Directory]::GetFileSystemEntries("$ruta\$nombre")) { return }
        [IO.Directory]::Delete("$ruta\$nombre")
    }
}

# No toca los archivos ajenos. La lista queda: si algo se corta, todavía se sabe qué falta borrar.
function Borrar-LoInstalado([string]$ruta) {
    $lista = Leer-Lista $ruta
    foreach ($nombre in Contenido $ruta) {
        if ($nombre -eq $archivoDeLista -or -not (Es-DeLaApp $nombre $lista)) { continue }
        if (-not $nombre.EndsWith('\')) { [IO.File]::Delete("$ruta\$nombre") }
        Quitar-CarpetasVacias $ruta $nombre
    }
}

# Un antivirus puede tener abierto por un momento un archivo recién escrito.
function Insistir([scriptblock]$accion) {
    foreach ($intento in 1..10) {
        try { & $accion; return }
        catch { if ($intento -eq 10) { throw } }
        Start-Sleep -Milliseconds 200
    }
}

function Mover-Archivo([string]$nombre, [string]$desde, [string]$hasta) {
    $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName("$hasta\$nombre"))
    Insistir { [IO.File]::Move("$desde\$nombre", "$hasta\$nombre") }
    Quitar-CarpetasVacias $desde $nombre
}

function Avisar-Ajenos([string]$ruta, [string[]]$ajenos) {
    if (-not $ajenos) { return }
    Write-Host "En $ruta hay archivos que no son de pcmonitor. Se conservaron:" -ForegroundColor Yellow
    $ajenos | ForEach-Object { Write-Host "  $_" }
}

# Windows deja mover un programa que está corriendo. Lo que no deja es escribir en él.
function En-Uso([string]$ruta) {
    foreach ($nombre in Leer-Lista $ruta) {
        if ($nombre -notlike '*.exe' -or -not [IO.File]::Exists("$ruta\$nombre")) { continue }
        try { [IO.File]::Open("$ruta\$nombre", 'Open', 'ReadWrite', 'None').Dispose() }
        catch [IO.IOException] { return $true }
    }
    $false
}

function Esperar-QueLaCierren([string]$ruta, [scriptblock]$cerrada) {
    while (-not (& $cerrada)) {
        Write-Host ''
        Write-Host "pcmonitor está abierta, o hay otro programa usando sus archivos en $ruta." -ForegroundColor Yellow
        if ((Read-Host 'Cerralo y apretá Enter para seguir, o escribí n para cancelar') -in 'n', 'no') { throw 'Lo cancelaste. No cambió nada.' }
    }
}

# La lista va primero: que esté acá y no en su lugar es lo que dice que el cambio quedó a medias.
function Apartar-Anterior([string]$destino) {
    $anterior = "$destino\$carpetaAnterior"
    Esperar-QueLaCierren $destino {
        if (En-Uso $destino) { return $false }
        $nombres = @(Leer-Lista $destino | Where-Object { [IO.File]::Exists("$destino\$_") })
        foreach ($nombre in $nombres) { Mover-Archivo $nombre $destino $anterior }
        # Ahora nadie la puede abrir, así que recién acá se sabe que va a seguir cerrada.
        if (-not (En-Uso $anterior)) { return $true }
        Volver-ALaAnterior $destino
        $false
    }
}

# La lista va al final: con ella en su lugar, el cambio está terminado.
function Poner-Nueva([string]$destino) {
    $nueva = "$destino\$carpetaNueva"
    foreach ($nombre in @(Leer-Lista $nueva | Where-Object { $_ -ne $archivoDeLista }) + $archivoDeLista) {
        Mover-Archivo $nombre $nueva $destino
    }
}

# Se puede cortar y volver a empezar en cualquier punto.
function Volver-ALaAnterior([string]$destino) {
    $nueva = "$destino\$carpetaNueva"
    $anterior = "$destino\$carpetaAnterior"
    if ((Tiene-Lista $destino) -or -not (Tiene-Lista $anterior)) { return }
    $listaAnterior = Leer-Lista $anterior
    foreach ($nombre in Leer-Lista $nueva) {
        # Ya se había puesto. Pero también puede faltar porque se la llevó un antivirus, y ser
        # de la versión anterior la que está en su lugar.
        $esLaAnterior = $listaAnterior -contains $nombre -and -not [IO.File]::Exists("$anterior\$nombre")
        if (-not [IO.File]::Exists("$nueva\$nombre") -and [IO.File]::Exists("$destino\$nombre") -and -not $esLaAnterior) {
            Mover-Archivo $nombre $destino $nueva
        }
    }
    foreach ($nombre in @(Contenido $anterior | Where-Object { $_ -ne $archivoDeLista -and -not $_.EndsWith('\') }) + $archivoDeLista) {
        Mover-Archivo $nombre $anterior $destino
    }
}

function Esta-Instalada([string]$destino) { (Tiene-Lista $destino) -or (Tiene-Lista "$destino\$carpetaAnterior") }

# Si una corrida anterior se cortó, por ejemplo porque se apagó la PC, la deshace o la termina.
function Completar-LoPendiente([string]$destino) {
    Volver-ALaAnterior $destino
    foreach ($resto in "$destino\$carpetaNueva", "$destino\$carpetaAnterior") {
        if ([IO.Directory]::Exists($resto)) { [IO.Directory]::Delete($resto, $true) }
    }
}

function Descomprimir([byte[]]$bytes, [string]$destino) {
    Add-Type -AssemblyName System.IO.Compression
    $flujo = New-Object IO.MemoryStream(, $bytes)
    $zip = New-Object IO.Compression.ZipArchive($flujo)
    $archivos = foreach ($entrada in $zip.Entries) {
        $nombre = $entrada.FullName.Replace('/', '\')
        if ($nombre.EndsWith('\')) { continue }
        $ruta = [IO.Path]::GetFullPath("$destino\$nombre")
        if (-not $ruta.StartsWith("$destino\", [StringComparison]::OrdinalIgnoreCase)) {
            throw "El paquete quiere escribir fuera de su carpeta: $nombre"
        }
        @{ entrada = $entrada; ruta = $ruta }
    }
    # Antes que los archivos: si algo se corta, ya se sabe cuáles son de la app.
    [IO.File]::WriteAllLines("$destino\$archivoDeLista", [string[]]($archivos | ForEach-Object { $_.ruta.Substring($destino.Length + 1) }))
    foreach ($archivo in $archivos) {
        $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($archivo.ruta))
        $contenido = $archivo.entrada.Open()
        $salida = [IO.File]::Open($archivo.ruta, [IO.FileMode]::CreateNew)
        try { $contenido.CopyTo($salida) } finally { $salida.Dispose() }
    }
}

function Leer-Path {
    $clave = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey($claveDelPath)
    # Sin expandir: %SystemRoot% tiene que seguir escrito así.
    "$($clave.GetValue('Path', '', 'DoNotExpandEnvironmentNames'))"
}

function Guardar-Path([string]$valor) {
    $clave = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey($claveDelPath, $true)
    $clave.SetValue('Path', $valor, $clave.GetValueKind('Path'))
    # Borra una variable que no existe. Solo sirve para que Windows avise del cambio, así
    # las terminales nuevas lo ven sin reiniciar.
    [Environment]::SetEnvironmentVariable('pcmonitor-instalador', $null, 'Machine')
}

function Agregar-AlPath([string]$ruta) {
    $actual = (Leer-Path).TrimEnd(';')
    if ($actual.Split(';') -notcontains $ruta) { Guardar-Path "$actual;$ruta" }
}

function Quitar-DelPath([string]$ruta) {
    Guardar-Path (@((Leer-Path).Split(';') | Where-Object { $_ -ne $ruta }) -join ';')
}

# El menú Inicio de todos los usuarios.
function Ruta-DelAcceso {
    # Aunque no exista: ahí no hay ningún acceso que borrar, y no tiene que frenar la desinstalación.
    $carpeta = [Environment]::GetFolderPath('CommonPrograms', 'DoNotVerify')
    if (-not $carpeta) { throw 'Windows no dice dónde está el menú Inicio.' }
    "$carpeta\PCMonitor.lnk"
}

# Funciones de una DLL de Windows. Cada una: nombre, qué devuelve y qué recibe.
# No se usa `Add-Type`, que compila en la carpeta temporal del usuario, ni COM, que busca sus
# componentes en el registro: ahí otro programa podría dejar código suyo.
function Funciones-DeWindows([string]$dll, [object[]]$funciones) {
    $ensamblado = [Reflection.Emit.AssemblyBuilder]::DefineDynamicAssembly((New-Object Reflection.AssemblyName 'pcmonitor'), 'Run')
    $tipo = $ensamblado.DefineDynamicModule('pcmonitor').DefineType('Windows', 'Public')
    $atributo = [Runtime.InteropServices.DllImportAttribute]
    # Con `SetLastError`, después se sabe por qué falló.
    $opciones = [Reflection.FieldInfo[]]@($atributo.GetField('CharSet'), $atributo.GetField('SetLastError'))
    $valores = [object[]]@([Runtime.InteropServices.CharSet]::Unicode, $true)
    foreach ($funcion in $funciones) {
        $metodo = $tipo.DefineMethod($funcion[0], 'Public, Static', $funcion[1], [Type[]]$funcion[2])
        $metodo.SetCustomAttribute((New-Object Reflection.Emit.CustomAttributeBuilder $atributo.GetConstructor([string]),
            @("$([Environment]::SystemDirectory)\$dll"), $opciones, $valores))
        $metodo.SetImplementationFlags('PreserveSig')
    }
    $tipo.CreateType()
}

# La forma en que Windows guarda una ruta en los accesos. No está documentada, así que la arma él.
function Ruta-ParaWindows([string]$ruta) {
    $shell = Funciones-DeWindows 'shell32.dll' @(
        @('ILCreateFromPathW', [IntPtr], @([string])), @('ILGetSize', [uint32], @([IntPtr])), @('ILFree', [void], @([IntPtr])))
    $lista = $shell::ILCreateFromPathW($ruta)
    if ($lista -eq [IntPtr]::Zero) { throw "Windows no encuentra $ruta." }
    try {
        $bytes = New-Object byte[] ([int]$shell::ILGetSize($lista))
        [Runtime.InteropServices.Marshal]::Copy($lista, $bytes, 0, $bytes.Length)
    }
    finally { $shell::ILFree($lista) }
    , $bytes
}

# Lo que identifica a un acceso de Windows.
$firmaDelAcceso = ([guid]'00021401-0000-0000-C000-000000000046').ToByteArray()

# El contenido del acceso, con el formato que publica Microsoft: [MS-SHLLINK].
function Armar-Acceso([string]$ejecutable) {
    $unicode = [Text.Encoding]::Unicode
    $flujo = New-Object IO.MemoryStream
    $salida = New-Object IO.BinaryWriter $flujo

    # Encabezado. Las opciones dicen qué partes siguen, más dos: `RunAsUser` pide administrador y
    # `ForceNoLinkTrack` evita que Windows busque el ejecutable en otro lado si no lo encuentra.
    $partes = 0x1 -bor 0x2 -bor 0x10 -bor 0x20 -bor 0x40 -bor 0x80
    $salida.Write([int]0x4C)
    $salida.Write($firmaDelAcceso)
    $salida.Write([int]($partes -bor 0x2000 -bor 0x40000))
    # Un archivo común, sin fechas ni tamaño, con el primer ícono.
    $salida.Write([int]0x20)
    $salida.Write((New-Object byte[] 32))
    # Maximizada, y sin atajo de teclado.
    $salida.Write([int]3)
    $salida.Write((New-Object byte[] 12))

    # El destino, como lo usa Windows.
    [byte[]]$lista = Ruta-ParaWindows $ejecutable
    $salida.Write([uint16]$lista.Length)
    $salida.Write($lista)

    # El destino, como lo lee `Destino-DelAcceso`: dónde empieza cada parte y después las partes,
    # que son el disco, la ruta sin acentos y la ruta completa.
    # La completa tiene que empezar en una posición par: si no, Windows la descarta al guardar.
    $sinAcentos = [Text.Encoding]::ASCII.GetBytes("$ejecutable`0$(if ($ejecutable.Length % 2 -eq 0) { "`0" })")
    $completa = $unicode.GetBytes("$ejecutable`0")
    $encabezado = 0x24
    $disco = 17
    $inicioSinAcentos = $encabezado + $disco
    $inicioCompleta = $inicioSinAcentos + $sinAcentos.Length + 1
    $fin = $inicioCompleta + $completa.Length
    # El 1 dice que está en un disco de esta PC. `$inicioCompleta - 1` y `$fin` son textos vacíos.
    foreach ($numero in ($fin + 2), $encabezado, 1, $encabezado, $inicioSinAcentos, 0, ($inicioCompleta - 1), $inicioCompleta, $fin) {
        $salida.Write([int]$numero)
    }
    # El disco: tamaño, tipo (3 es fijo), número de serie y nombre, que está vacío.
    foreach ($numero in $disco, 3, 0, 16) { $salida.Write([int]$numero) }
    $salida.Write([byte]0)
    $salida.Write($sinAcentos)
    $salida.Write([byte]0)
    $salida.Write($completa)
    $salida.Write([uint16]0)

    # La carpeta de trabajo, los argumentos y el ícono. Con `--elevada`, la app sabe que Windows ya
    # pidió el permiso y que tiene que esperar Enter si falla.
    foreach ($texto in [IO.Path]::GetDirectoryName($ejecutable), '--elevada', $ejecutable) {
        $salida.Write([uint16]$texto.Length)
        $salida.Write($unicode.GetBytes($texto))
    }
    $salida.Write([int]0)
    , $flujo.ToArray()
}

# A dónde apunta. Vacío si no es un acceso o no apunta a un archivo de esta PC.
function Destino-DelAcceso([byte[]]$bytes) {
    function Numero([int]$desde) { [BitConverter]::ToInt32($bytes, $desde) }
    function Texto([int]$desde, [Text.Encoding]$codificacion) {
        $texto = $codificacion.GetString($bytes, $desde, $bytes.Length - $desde)
        $texto.Substring(0, $texto.IndexOf([char]0))
    }
    try {
        if ((Numero 0) -ne 0x4C -or [BitConverter]::ToString($bytes, 4, 16) -ne [BitConverter]::ToString($firmaDelAcceso)) { return }
        $partes = Numero 20
        if (-not ($partes -band 0x2)) { return }
        $datos = 0x4C
        if ($partes -band 0x1) { $datos += 2 + [BitConverter]::ToUInt16($bytes, $datos) }
        if (-not ((Numero ($datos + 8)) -band 1)) { return }
        # La ruta viene en dos partes. En Unicode, solo si Windows lo necesitó.
        if ((Numero ($datos + 4)) -ge 0x24) { $lugares = 28, 32; $codificacion = [Text.Encoding]::Unicode }
        else { $lugares = 16, 24; $codificacion = [Text.Encoding]::GetEncoding(0) }
        -join ($lugares | ForEach-Object { Texto ($datos + (Numero ($datos + $_))) $codificacion })
    }
    # Le falta algo: no es un acceso.
    catch { }
}

# 'falta', 'propio' o 'ajeno'. Es propio si apunta al ejecutable instalado.
function Estado-DelAcceso([string]$ruta, [string]$ejecutable) {
    # No sigue enlaces.
    try { $atributos = [IO.File]::GetAttributes($ruta) }
    catch [IO.FileNotFoundException], [IO.DirectoryNotFoundException] { return 'falta' }
    if ($atributos -band [IO.FileAttributes]'Directory, ReparsePoint') { return 'ajeno' }
    # Un acceso pesa unos pocos KB.
    if ((New-Object IO.FileInfo $ruta).Length -gt 1MB) { return 'ajeno' }
    if ((Destino-DelAcceso ([IO.File]::ReadAllBytes($ruta))) -eq $ejecutable) { 'propio' } else { 'ajeno' }
}

function Avisar-AccesoAjeno([string]$ruta) {
    Write-Host "$ruta no es de esta app. No se tocó." -ForegroundColor Yellow
}

# Crea el acceso o lo corrige. Si no puede, avisa: la app ya quedó instalada. Devuelve si está.
function Poner-Acceso([string]$destino) {
    try {
        $ejecutable = "$destino\pcmonitor.exe"
        $ruta = Ruta-DelAcceso
        $estadoActual = Estado-DelAcceso $ruta $ejecutable
        if ($estadoActual -eq 'ajeno') {
            Avisar-AccesoAjeno $ruta
            Write-Host 'Si querés el de pcmonitor, movelo a otro lado y volvé a correr el script.'
            return $false
        }
        # Se escribe con un nombre que nadie puede haber ocupado antes. Cambiarle el nombre no sigue
        # enlaces ni escribe en el archivo que ya estaba.
        $temporal = "$ruta.$([guid]::NewGuid().ToString('N'))"
        try {
            $contenido = Armar-Acceso $ejecutable
            $archivo = [IO.File]::Open($temporal, [IO.FileMode]::CreateNew)
            try { $archivo.Write($contenido, 0, $contenido.Length) } finally { $archivo.Dispose() }
            if ($estadoActual -eq 'propio') {
                # Si es de solo lectura, Windows no deja cambiarlo.
                [IO.File]::SetAttributes($ruta, 'Normal')
                Insistir { [IO.File]::Replace($temporal, $ruta, [NullString]::Value) }
            }
            else { Insistir { [IO.File]::Move($temporal, $ruta) } }
        }
        # Si no se puede, importa más el error de antes.
        finally { try { [IO.File]::Delete($temporal) } catch { } }
        $true
    }
    catch {
        Write-Host "No se pudo crear el acceso del menú Inicio. $($_.Exception.GetBaseException().Message) Para intentarlo de nuevo, volvé a correr el script." -ForegroundColor Yellow
        $false
    }
}

function Quitar-Acceso([string]$destino) {
    try {
        $ruta = Ruta-DelAcceso
        switch (Estado-DelAcceso $ruta "$destino\pcmonitor.exe") {
            'propio' {
                [IO.File]::SetAttributes($ruta, 'Normal')
                Insistir { [IO.File]::Delete($ruta) }
            }
            'ajeno' { Avisar-AccesoAjeno $ruta }
        }
    }
    catch { throw "No se pudo borrar el acceso del menú Inicio $ruta. $($_.Exception.GetBaseException().Message) Volvé a correr el script para terminar." }
}

# Un usuario común puede tener permiso para cambiar lo que hay en el escritorio de todos, y hasta la
# carpeta misma por otra o por un enlace. Por eso acá todo se hace con el archivo abierto, para que nadie
# lo mueva mientras tanto, y comprobando dónde está de verdad.
function Ruta-DelEscritorio {
    $carpeta = [Environment]::GetFolderPath('CommonDesktopDirectory', 'DoNotVerify')
    if (-not $carpeta) { throw 'Windows no dice dónde está el escritorio.' }
    # Como la escribe Windows, para poder compararla.
    [IO.Path]::GetFullPath("$carpeta\PCMonitor.lnk")
}

function Kernel {
    if (-not $estado.kernel) {
        $abierto = [Microsoft.Win32.SafeHandles.SafeFileHandle]
        $estado.kernel = Funciones-DeWindows 'kernel32.dll' @(
            @('CreateFileW', $abierto, @([string], [int], [int], [IntPtr], [int], [int], [IntPtr])),
            @('GetFinalPathNameByHandleW', [int], @($abierto, [Text.StringBuilder], [int], [int])),
            @('SetFileInformationByHandle', [bool], @($abierto, [int], [byte[]], [int])))
    }
    $estado.kernel
}

function Falla-DeWindows([int]$codigo) {
    $falla = New-Object ComponentModel.Win32Exception $codigo
    # PowerShell 5.1 la escribe sin el punto final.
    New-Object ComponentModel.Win32Exception $codigo, "$($falla.Message.TrimEnd('.'))."
}

# Abre un archivo o una carpeta. Los números son los de `CreateFileW`:
# - `$permisos`: 0x120089 es leer, 0x120116 escribir y 0x10000 borrar.
# - `$compartir`, lo que otros pueden hacer mientras: 1 es leer y 2 escribir.
# - `$modo`: 1 es crear, y falla si ya existe; 3 es abrir.
# - `$opciones`: 0x200000 es no seguir un enlace y 0x2000000 permite abrir carpetas.
function Abrir-ConWindows([string]$ruta, [int]$permisos, [int]$compartir, [int]$modo, [int]$opciones, [IntPtr]$seguridad = [IntPtr]::Zero) {
    $abierto = (Kernel)::CreateFileW($ruta, $permisos, $compartir, $seguridad, $modo, $opciones, [IntPtr]::Zero)
    $codigo = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
    if ($abierto.IsInvalid) { throw (Falla-DeWindows $codigo) }
    $abierto
}

# Que lo abierto esté en esa ruta de verdad, y no en otra a la que llevó un enlace.
function Esta-En($abierto, [string]$ruta) {
    $real = New-Object Text.StringBuilder 32768
    $largo = (Kernel)::GetFinalPathNameByHandleW($abierto, $real, $real.Capacity, 0)
    $largo -gt 0 -and [string]::Equals($real.ToString(), "\\?\$ruta", [StringComparison]::OrdinalIgnoreCase)
}

# Borra el archivo abierto, sin volver a buscarlo por su nombre y aunque sea de solo lectura.
function Borrar-Abierto($abierto) {
    # 21 es `FileDispositionInfoEx`. Las opciones: borrar, ya mismo, y también si es de solo lectura.
    if (-not (Kernel)::SetFileInformationByHandle($abierto, 21, [BitConverter]::GetBytes(0x1 -bor 0x2 -bor 0x10), 4)) {
        throw (Falla-DeWindows ([Runtime.InteropServices.Marshal]::GetLastWin32Error()))
    }
}

# Mientras está abierta, nadie la puede mover. Vacío si es un enlace o está detrás de uno.
function Abrir-Escritorio([string]$carpeta) {
    # Solo para ver qué tiene.
    $abierta = Abrir-ConWindows $carpeta 0x100081 3 3 0x2200000
    if ((Esta-En $abierta $carpeta) -and -not ([IO.File]::GetAttributes($carpeta) -band [IO.FileAttributes]::ReparsePoint)) { return $abierta }
    $abierta.Dispose()
}

# Si tiene los permisos con los que lo crea este script. Sirve cuando alguien lo tiene retenido y no se
# puede ver a dónde apunta. Solo los puede imitar quien ya tenga control total sobre un archivo de los
# administradores; en ese caso, la desinstalación se detiene hasta que lo suelte.
function Parece-ElDelEscritorio([string]$ruta) {
    # Antes que los permisos, porque `Get-Acl` sigue los enlaces.
    if ([IO.File]::GetAttributes($ruta) -band [IO.FileAttributes]'Directory, ReparsePoint') { return $false }
    $esperados = New-Object Security.AccessControl.FileSecurity
    $esperados.SetSecurityDescriptorSddlForm($permisosDelAcceso)
    $partes = [Security.AccessControl.AccessControlSections]'Owner, Access'
    (Get-Acl -LiteralPath $ruta).GetSecurityDescriptorSddlForm($partes) -ceq $esperados.GetSecurityDescriptorSddlForm($partes)
}

# Borra el acceso si es de la app. Devuelve qué había, como `Estado-DelAcceso`.
function Borrar-DelEscritorio([string]$ruta, [string]$ejecutable) {
    # Para leer y borrar, sin seguir enlaces. Los demás solo pueden leer.
    try { $abierto = Abrir-ConWindows $ruta 0x130089 1 3 0x2200000 }
    catch [ComponentModel.Win32Exception] {
        switch ($_.Exception.NativeErrorCode) {
            { $_ -in 2, 3 } { return 'falta' }
            # El de la app lo puede leer cualquier administrador.
            5 { return 'ajeno' }
            # Otro lo tiene abierto. Quien puso uno ajeno no tiene que poder frenar la desinstalación.
            32 { if (-not (Parece-ElDelEscritorio $ruta)) { return 'ajeno' } }
        }
        throw
    }
    try {
        if (-not (Esta-En $abierto $ruta)) { return 'ajeno' }
        if ([IO.File]::GetAttributes($ruta) -band [IO.FileAttributes]'Directory, ReparsePoint') { return 'ajeno' }
        $lector = New-Object IO.FileStream $abierto, 'Read'
        if ($lector.Length -gt 1MB) { return 'ajeno' }
        try { $bytes = (New-Object IO.BinaryReader $lector).ReadBytes($lector.Length) }
        # También se puede abrir y que otro tenga bloqueado el contenido.
        catch [IO.IOException] { if (Parece-ElDelEscritorio $ruta) { throw }; return 'ajeno' }
        if ((Destino-DelAcceso $bytes) -ne $ejecutable) { return 'ajeno' }
        Borrar-Abierto $abierto
        'propio'
    }
    finally { $abierto.Dispose() }
}

# Con el escritorio abierto. Nace con sus permisos: si heredara los de la carpeta, un usuario común
# podría hacer que abra otro programa, y el pedido de administrador parecería el de pcmonitor.
function Crear-EnElEscritorio([string]$ruta, [byte[]]$contenido) {
    $seguridad = New-Object Security.AccessControl.FileSecurity
    $seguridad.SetSecurityDescriptorSddlForm($permisosDelAcceso)
    $descriptor = $seguridad.GetSecurityDescriptorBinaryForm()
    # `SECURITY_ATTRIBUTES`: su tamaño, dónde están los permisos, que van a continuación, y un cero.
    $marshal = [Runtime.InteropServices.Marshal]
    $memoria = $marshal::AllocHGlobal(24 + $descriptor.Length)
    try {
        $marshal::Copy((New-Object byte[] 24), 0, $memoria, 24)
        $marshal::WriteInt32($memoria, 24)
        $marshal::WriteInt64($memoria, 8, $memoria.ToInt64() + 24)
        $marshal::Copy($descriptor, 0, [IntPtr]($memoria.ToInt64() + 24), $descriptor.Length)
        # Para escribir y borrar, sin compartirlo ni seguir enlaces, y solo si no existe.
        $abierto = Abrir-ConWindows $ruta 0x13019F 0 1 0x200080 $memoria
    }
    finally { $marshal::FreeHGlobal($memoria) }
    $terminado = $false
    try {
        if (-not (Esta-En $abierto $ruta)) { throw 'Otro programa cambió la carpeta del escritorio.' }
        $escritor = New-Object IO.FileStream $abierto, 'Write'
        $escritor.Write($contenido, 0, $contenido.Length)
        $escritor.Flush()
        $terminado = $true
    }
    finally {
        try { if (-not $terminado) { Borrar-Abierto $abierto } } finally { $abierto.Dispose() }
    }
}

function Avisar-EscritorioEnlazado([string]$ruta) {
    Write-Host "$([IO.Path]::GetDirectoryName($ruta)) es un enlace a otra carpeta. No se tocó." -ForegroundColor Yellow
}

# Si no puede, avisa: la app ya quedó instalada.
function Poner-AccesoDelEscritorio([string]$destino) {
    try {
        $ejecutable = "$destino\pcmonitor.exe"
        $ruta = Ruta-DelEscritorio
        $contenido = Armar-Acceso $ejecutable
        $escritorio = Abrir-Escritorio ([IO.Path]::GetDirectoryName($ruta))
        if (-not $escritorio) { Avisar-EscritorioEnlazado $ruta; return }
        try {
            # Uno que quedó de antes puede tener otros permisos. Se hace de nuevo.
            if ((Insistir { Borrar-DelEscritorio $ruta $ejecutable }) -eq 'ajeno') { Avisar-AccesoAjeno $ruta }
            else { Crear-EnElEscritorio $ruta $contenido }
        }
        finally { $escritorio.Dispose() }
    }
    catch {
        Write-Host "No se pudo crear el acceso del escritorio. $($_.Exception.GetBaseException().Message) Podés copiar ahí el del menú Inicio." -ForegroundColor Yellow
    }
}

function Quitar-AccesoDelEscritorio([string]$destino) {
    try {
        $ruta = Ruta-DelEscritorio
        # Sin abrir la carpeta: quien la cambió por otra que no se puede abrir frenaría la desinstalación.
        try { $atributos = [IO.File]::GetAttributes([IO.Path]::GetDirectoryName($ruta)) }
        catch [IO.FileNotFoundException], [IO.DirectoryNotFoundException] { return }
        if ($atributos -band [IO.FileAttributes]::ReparsePoint) { Avisar-EscritorioEnlazado $ruta; return }
        if ((Insistir { Borrar-DelEscritorio $ruta "$destino\pcmonitor.exe" }) -eq 'ajeno') { Avisar-AccesoAjeno $ruta }
    }
    catch { throw "No se pudo borrar el acceso del escritorio $ruta. $($_.Exception.GetBaseException().Message) Volvé a correr el script para terminar." }
}

function Buscar-Instalada {
    foreach ($entrada in (Leer-Path).Split(';')) {
        if ($entrada -notlike '?:*\pcmonitor') { continue }
        if (Esta-Instalada $entrada) { return $entrada }
        if ([IO.File]::Exists("$entrada\pcmonitor.exe")) {
            throw "pcmonitor está en $entrada, pero falta $archivoDeLista y no se sabe qué archivos son suyos. No se tocó nada. Guardá lo que sea tuyo, borrá esa carpeta y volvé a instalar."
        }
    }
}

function Avisar-SiFaltaPawnIO {
    if (-not (Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO')) {
        Write-Host ''
        Write-Host 'Falta el driver PawnIO (temperatura del CPU, ventiladores). Instalalo con `winget install namazso.PawnIO` o desde pawnio.eu.'
    }
}

function Instalar-DeCero([byte[]]$paquete, [string]$destino) {
    Crear-Protegida $destino
    $terminada = $false
    try {
        Descomprimir $paquete $destino
        Agregar-AlPath $destino
        $terminada = $true
    }
    finally {
        if (-not $terminada) { [IO.Directory]::Delete($destino, $true) }
    }
}

# Arma la versión nueva aparte, y recién entonces cambia una por la otra.
function Actualizar([byte[]]$paquete, [string]$destino) {
    $ajenos = @(Ajenos $destino)
    $nueva = "$destino\$carpetaNueva"
    try {
        $null = [IO.Directory]::CreateDirectory($nueva)
        Descomprimir $paquete $nueva
        foreach ($nombre in Leer-Lista $nueva) {
            foreach ($ajeno in $ajenos) {
                # También chocan un archivo y una carpeta, o un enlace por el que se escribiría afuera.
                if ("$ajeno\".StartsWith("$nombre\", [StringComparison]::OrdinalIgnoreCase) -or
                    "$nombre\".StartsWith("$ajeno\", [StringComparison]::OrdinalIgnoreCase)) {
                    throw "$destino\$ajeno no es de pcmonitor, pero la versión nueva trae algo con ese nombre. No cambió nada. Movelo a otro lado y volvé a correr el script."
                }
            }
        }
        Apartar-Anterior $destino
        Poner-Nueva $destino
    }
    catch {
        $motivo = $_.Exception.GetBaseException().Message
        try { Completar-LoPendiente $destino }
        catch {
            if (Tiene-Lista $destino) { throw $motivo }
            throw "$motivo El cambio quedó a medias y pcmonitor no va a abrir. Para repararla, reiniciá la PC y volvé a correr este script."
        }
        throw $motivo
    }
    Agregar-AlPath $destino
    try { Completar-LoPendiente $destino }
    catch { Write-Host "Quedaron restos de la versión anterior en $destino\$carpetaAnterior. Se borran la próxima vez que corras el script." -ForegroundColor Yellow }
    Avisar-Ajenos $destino $ajenos
}

function Instalar {
    $enElEscritorio = $false
    $destino = Buscar-Instalada
    if (-not $destino) {
        $elegida = Elegir-Carpeta
        Confirmar-SiEsInsegura $elegida
        $destino = [IO.Path]::Combine($elegida, 'pcmonitor')
    }
    if (Esta-Instalada $destino) {
        $estado.accion = 'actualizó'
        Exigir-Protegida $destino
        Write-Host "pcmonitor ya está en $destino. Se actualiza ahí."
        Completar-LoPendiente $destino
        Esperar-QueLaCierren $destino { -not (En-Uso $destino) }
        Actualizar (Bajar-Paquete) $destino
    }
    else {
        Write-Host '¿Crear también un acceso en el escritorio?'
        $enElEscritorio = (Read-Host 's para crearlo, Enter para no (s/N)') -in 's', 'si', 'sí'
        Instalar-DeCero (Bajar-Paquete) $destino
    }
    # Recién ahora: si algo falló antes, no queda un acceso que no abre nada.
    if ($enElEscritorio) { Poner-AccesoDelEscritorio $destino }
    $comoAbrirla = if (Poner-Acceso $destino) { 'Buscá PCMonitor en el menú Inicio, o abrí' } else { 'Abrí' }
    Write-Host "Listo: pcmonitor quedó en $destino. $comoAbrirla una terminal nueva y escribí pcmonitor."
    Avisar-SiFaltaPawnIO
}

function Desinstalar {
    $destino = Buscar-Instalada
    if (-not $destino) { throw 'La app no está instalada.' }
    Exigir-Protegida $destino
    Completar-LoPendiente $destino
    $ajenos = @(Ajenos $destino)
    Esperar-QueLaCierren $destino {
        if (En-Uso $destino) { return $false }
        # Primero, para que nadie la abra mientras se borra el resto.
        try { [IO.File]::Delete("$destino\pcmonitor.exe"); $true } catch { $false }
    }
    try { Borrar-LoInstalado $destino }
    catch { throw "$($_.Exception.GetBaseException().Message) Cerrá lo que esté usando esa carpeta y volvé a correr el script para terminar." }
    # Antes que la carpeta: ni los accesos ni el PATH apuntan nunca a un nombre libre.
    Quitar-Acceso $destino
    Quitar-AccesoDelEscritorio $destino
    Quitar-DelPath $destino
    [IO.File]::Delete("$destino\$archivoDeLista")
    Write-Host 'Listo: pcmonitor se desinstaló.'
    Avisar-Ajenos $destino $ajenos
    if ([IO.Directory]::GetFileSystemEntries($destino)) { return }
    try { [IO.Directory]::Delete($destino) }
    catch { Write-Host "La carpeta $destino quedó vacía, pero otro programa la está usando. Borrala cuando lo cierres." }
}

$codigo = 0
try {
    if (Es-Admin) {
        # Uno de 32 bits ve otro Program Files y otro registro.
        if (-not [Environment]::Is64BitProcess) { throw 'Hace falta la versión de 64 bits de PowerShell.' }
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        # Sin esto, mostrar el progreso hace todo más lento.
        $ProgressPreference = 'SilentlyContinue'
        if ($Desinstalar) { Desinstalar } else { Instalar }
    }
    # Que la copia elevada nunca vuelva a pedir es lo que impide un ciclo.
    elseif ($Elevada) { throw 'Hacen falta permisos de administrador.' }
    else { Pedir-Permiso $PSCommandPath }
}
catch {
    Write-Host "No se $($estado.accion) pcmonitor. $($_.Exception.GetBaseException().Message)" -ForegroundColor Red
    $codigo = 1
}
# Su ventana se cierra al terminar y se llevaría el mensaje.
if ($Elevada) {
    Write-Host "`nApretá Enter para cerrar."
    $null = Read-Host
}
exit $codigo
