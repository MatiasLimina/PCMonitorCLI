#Requires -Version 7.4
<#
Compila la app y el auxiliar y arma en `target/paquete` el zip que se distribuye, con
su huella SHA-256. Es el mismo en local y en GitHub Actions.

Se detiene si una dependencia no figura en `dependencias.json` como se la revisó, o si
falta el texto de su licencia.
#>
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
# cargo escribe en UTF-8, y las rutas pueden tener acentos.
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)

$repo = Split-Path $PSScriptRoot
$salida = "$repo/target/paquete"
$contenido = "$repo/target/contenido-del-paquete"
$revisadas = Get-Content "$PSScriptRoot/dependencias.json" -Raw | ConvertFrom-Json -AsHashtable

# Las crates que usa la app en Windows, directas e indirectas. También las que solo
# corren al compilar, porque parte de lo que generan termina en el ejecutable.
function Dependencias-Rust {
    $carpetas = @{}
    foreach ($crate in (cargo metadata --locked --format-version 1 | ConvertFrom-Json -Depth 100).packages) {
        $carpetas["$($crate.name) $($crate.version)"] = Split-Path $crate.manifest_path
    }
    $lineas = cargo tree --locked --target x86_64-pc-windows-msvc --edges normal,build --prefix none --no-dedupe --format '{p}|{l}'
    # La primera es la app.
    foreach ($linea in $lineas | Select-Object -Skip 1 | Sort-Object -Unique) {
        if ($linea -notmatch '^(?<nombre>\S+) v(?<version>\S+).*\|(?<licencia>.*)$') { throw "No se entiende esta dependencia: $linea" }
        $nombre, $version, $licencia = $Matches.nombre, $Matches.version, $Matches.licencia
        # Alcanza con que siga la misma licencia: el texto y el enlace salen de la versión exacta.
        if (-not $licencia -or $revisadas.rust[$nombre] -cne $licencia) {
            throw "Hay una dependencia de Rust sin revisar: $nombre $version ($licencia). Leé su licencia y anotala en empaquetado/dependencias.json."
        }
        $textos = Get-ChildItem $carpetas["$nombre $version"] -File | Where-Object Name -Match '^(licen[cs]e|copying|unlicense|copyright|notice)'
        # Un aviso de copyright solo no alcanza.
        if (-not ($textos.Name -match '^(licen[cs]e|copying|unlicense)')) { $textos = @() }
        @{
            nombre = $nombre
            version = $version
            licencia = $licencia
            codigo = "https://docs.rs/crate/$nombre/$version/source/"
            textos = @($textos | ForEach-Object FullName)
            destino = "licencias/rust/$nombre-$version"
        }
    }
}

# No figura como dependencia, pero va adentro del ejecutable.
function Biblioteca-Estandar {
    $version = (rustc --version).Split(' ')[1]
    @{
        nombre = 'Biblioteca estándar de Rust'
        version = $version
        licencia = 'MIT OR Apache-2.0'
        codigo = "https://github.com/rust-lang/rust/tree/$version/library"
        # Incluye los avisos de sus propias dependencias.
        textos = @("$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html")
        destino = "licencias/rust/std-$version"
    }
}

# Los paquetes de NuGet que ponen alguna DLL junto al auxiliar, directos e indirectos.
function Dependencias-CSharp {
    $restaurado = Get-Content "$repo/auxiliar/obj/project.assets.json" -Raw | ConvertFrom-Json -AsHashtable
    # El nombre completo cambia con la versión del SDK.
    $paquetes = $restaurado.targets[@($restaurado.targets.Keys -like '*/win-x64')[0]]
    if (-not $paquetes) { throw 'No se encontraron los paquetes del auxiliar.' }
    foreach ($id in $paquetes.Keys | Sort-Object) {
        $dlls = @($paquetes[$id].runtime.Keys | Where-Object { $_ -and $_ -notlike '*/_._' } | Split-Path -Leaf)
        # Los que solo hacen falta para compilar no se distribuyen.
        if (-not $dlls) { continue }
        $nombre, $version = $id.Split('/')
        $revisada = $revisadas.csharp[$nombre]
        # Tiene que ser la misma versión: una DLL puede traer adentro cosas de otros, y eso
        # no lo dice el paquete.
        if ($revisada.version -cne $version) {
            throw "Hay una dependencia de C# sin revisar: $nombre $version. Leé su licencia, mirá qué trae adentro y anotala en empaquetado/dependencias.json."
        }
        # NuGet puede usar más de una carpeta, como la que instala Visual Studio.
        $paquete = $restaurado.packageFolders.Keys | Join-Path -ChildPath $restaurado.libraries[$id].path | Where-Object { Test-Path $_ } | Select-Object -First 1
        # Muchos paquetes nombran su licencia pero no traen el texto.
        $textos = @($revisada.textosDelPaquete | Where-Object { $_ } | ForEach-Object { "$paquete/$_" }) +
            @($revisada.textosPropios | Where-Object { $_ } | ForEach-Object { "$PSScriptRoot/licencias/$_" })
        @{
            nombre = $nombre
            version = $version
            licencia = $revisada.licencia
            codigo = $revisada.codigo
            textos = $textos
            incluye = $revisada.incluye
            dlls = $dlls
            destino = "licencias/csharp/$nombre-$version"
        }
    }
}

function Exigir-Textos($dependencia) {
    $faltan = $dependencia.textos | Where-Object { -not (Test-Path $_) -or -not (Get-Item $_).Length }
    if (-not $dependencia.textos -or $faltan) {
        throw "No se puede armar el paquete: falta la licencia de $($dependencia.nombre) $($dependencia.version). $faltan"
    }
}

function Escribir-Avisos($dependencias) {
    'pcmonitor usa la licencia MIT, que está en el archivo LICENSE.'
    'Incluye software de terceros con sus propias licencias. Los textos están en la'
    'carpeta de cada uno, y el código fuente de la versión exacta, en su enlace.'
    foreach ($dependencia in $dependencias) {
        ''
        "$($dependencia.nombre) $($dependencia.version)"
        "  Licencia: $($dependencia.licencia)"
        "  Código: $($dependencia.codigo)"
        "  Licencias: $($dependencia.destino.Replace('/', '\'))"
        if ($dependencia.incluye) { '  Trae adentro:' }
        foreach ($incluido in $dependencia.incluye) {
            "    $($incluido.nombre) $($incluido.version)"
            "      Licencia: $($incluido.licencia)"
            "      Código: $($incluido.codigo)"
        }
    }
}

Push-Location $repo
try {
    # Lo de una corrida anterior no puede quedar si esta falla.
    foreach ($carpeta in $salida, $contenido) {
        if (Test-Path $carpeta) { Remove-Item $carpeta -Recurse -Force }
    }

    # Las licencias van primero: es lo que más rápido falla.
    dotnet restore auxiliar --locked-mode
    $csharp = @(Dependencias-CSharp)
    $dependencias = @(Biblioteca-Estandar) + $csharp + @(Dependencias-Rust)
    foreach ($dependencia in $dependencias) { Exigir-Textos $dependencia }

    cargo build --locked --release --bin pcmonitor
    dotnet build auxiliar --configuration Release --no-restore --output "$contenido/auxiliar" -p:DebugType=none

    $esperados = @('pcmonitor-auxiliar.exe', 'pcmonitor-auxiliar.exe.config') + $csharp.dlls
    $diferencias = Compare-Object $esperados (Get-ChildItem "$contenido/auxiliar" -Recurse -File).Name
    if ($diferencias) { throw "El auxiliar no tiene los archivos de las dependencias revisadas: $($diferencias.InputObject -join ', ')" }

    Copy-Item target/release/pcmonitor.exe, LICENSE $contenido
    foreach ($dependencia in $dependencias) {
        $destino = New-Item -ItemType Directory "$contenido/$($dependencia.destino)"
        Copy-Item $dependencia.textos $destino
    }
    Escribir-Avisos $dependencias | Set-Content "$contenido/AVISOS-DE-TERCEROS.txt"

    $version = (Get-Item "$contenido/auxiliar/pcmonitor-auxiliar.exe").VersionInfo.ProductVersion
    $nombre = "pcmonitor-$version-windows-x64.zip"
    $null = New-Item -ItemType Directory $salida
    # Algunos textos tienen fechas anteriores a 1980, que un zip no puede guardar.
    Compress-Archive "$contenido/*" "$salida/$nombre" -WarningAction Ignore
    $huella = (Get-FileHash "$salida/$nombre" -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content "$salida/$nombre.sha256" "$huella  $nombre`n" -NoNewline
    Write-Host "Listo: $salida/$nombre"
}
finally {
    Pop-Location
}
