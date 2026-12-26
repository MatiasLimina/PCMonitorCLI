#Requires -Version 7.4
<#
Arma el paquete con `empaquetar.ps1`, lo descomprime y revisa lo que recibe el usuario.
Después prueba que no se arme si falta una licencia o si hay una dependencia sin revisar.
#>
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$repo = Split-Path $PSScriptRoot
$temporal = Join-Path ([IO.Path]::GetTempPath()) "pcmonitor-paquete-$PID"

function Comprobar([bool]$cumple, [string]$que) {
    if (-not $cumple) { throw "No se cumple: $que" }
    Write-Host "  bien: $que"
}

function Comprobar-Iguales($reales, $esperados, [string]$que) {
    $diferencias = Compare-Object @($esperados) @($reales) | ForEach-Object { "$($_.SideIndicator) $($_.InputObject)" }
    Comprobar (-not $diferencias) "$que $($diferencias -join ', ')"
}

function Probar-Paquete {
    & "$PSScriptRoot/empaquetar.ps1"

    $version = [regex]::Match((Get-Content "$repo/Cargo.toml" -Raw), '(?m)^version = "(.+?)"').Groups[1].Value
    $nombre = "pcmonitor-$version-windows-x64.zip"
    Comprobar-Iguales (Get-ChildItem "$repo/target/paquete").Name @($nombre, "$nombre.sha256") 'el zip y su huella'
    $zip = "$repo/target/paquete/$nombre"
    $huella = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    Comprobar ((Get-Content "$zip.sha256" -Raw) -ceq "$huella  $nombre`n") 'la huella es la del zip'

    $app = "$temporal/app"
    Expand-Archive $zip $app
    Comprobar-Iguales (Get-ChildItem $app).Name @(
        'auxiliar', 'AVISOS-DE-TERCEROS.txt', 'LICENSE', 'licencias', 'pcmonitor.exe'
    ) 'la raíz tiene solo lo esperado'
    $auxiliar = Get-ChildItem "$app/auxiliar"
    Comprobar-Iguales $auxiliar.Name @(
        'BlackSharp.Core.dll', 'DiskInfoToolkit.dll', 'HidSharp.dll', 'LibreHardwareMonitorLib.dll'
        'pcmonitor-auxiliar.exe', 'pcmonitor-auxiliar.exe.config', 'RAMSPDToolkit-NDD.dll'
        'System.Buffers.dll', 'System.CodeDom.dll', 'System.Memory.dll', 'System.Numerics.Vectors.dll'
        'System.Runtime.CompilerServices.Unsafe.dll', 'System.Security.AccessControl.dll'
        'System.Security.Principal.Windows.dll', 'System.Threading.AccessControl.dll'
    ) 'la carpeta del auxiliar tiene solo lo esperado'

    Comprobar ((& "$app/pcmonitor.exe" --version) -ceq "pcmonitor $version") 'la app muestra la versión'
    $delAuxiliar = (Get-Item "$app/auxiliar/pcmonitor-auxiliar.exe").VersionInfo.ProductVersion
    Comprobar ($delAuxiliar -ceq $version) 'el auxiliar tiene la misma versión'
    # Una línea es un pedido. Después se cierra stdin y el auxiliar termina.
    $respuesta = '' | & "$app/auxiliar/pcmonitor-auxiliar.exe" | ConvertFrom-Json -Depth 100
    Comprobar ([bool]$respuesta.componentes) 'el auxiliar responde desde el paquete'
    # Windows no trae estas DLL: la app no abriría en una PC sin el runtime de Visual C++.
    Comprobar (-not (Select-String -Path "$app/pcmonitor.exe" -SimpleMatch 'VCRUNTIME' -Quiet)) 'la app no pide el runtime de Visual C++'

    # Los Componentes principales de los datos falsos se llaman "... de ejemplo".
    # El auxiliar de mentira se nombra a sí mismo en un mensaje de error.
    # La grabación tiene los identificadores de LHM.
    Push-Location $repo
    try { cargo build --locked --bin pcmonitor --examples } finally { Pop-Location }
    $marcas = @{
        'de ejemplo' = "$repo/target/debug/pcmonitor.exe"
        'auxiliar de mentira' = "$repo/target/debug/examples/auxiliar_de_mentira.exe"
        '"identificador":"/' = "$repo/tests/grabaciones/pc-de-referencia.jsonl"
    }
    $distribuidos = (Get-ChildItem $app -Recurse -File).FullName
    foreach ($marca in $marcas.Keys) {
        Comprobar (Select-String -Path $marcas[$marca] -SimpleMatch $marca -Quiet) "la marca '$marca' sirve para buscar"
        Comprobar (-not (Select-String -Path $distribuidos -SimpleMatch $marca -Quiet)) "el paquete no contiene '$marca'"
    }

    $avisos = Get-Content "$app/AVISOS-DE-TERCEROS.txt" -Raw
    # Directas e indirectas, y lo que viene adentro de una DLL.
    foreach ($tercero in 'ratatui', 'itoa', 'Biblioteca estándar de Rust', 'LibreHardwareMonitorLib', 'HidSharp', 'System.Buffers', 'PawnIO.Modules', 'pci.ids') {
        Comprobar ($avisos -match "(?m)^\s*$([regex]::Escape($tercero)) \d") "los avisos nombran a $tercero"
    }
    $nombradas = [regex]::Matches($avisos, '(?m)^\s*Licencias: (\S+)').ForEach({ $_.Groups[1].Value.Replace('\', '/') })
    $carpetas = Get-ChildItem "$app/licencias/*/*" -Directory
    Comprobar-Iguales $carpetas.ForEach({ [IO.Path]::GetRelativePath($app, $_.FullName).Replace('\', '/') }) $nombradas 'cada aviso tiene su carpeta de licencias'
    $vacias = $carpetas | Where-Object { -not (Get-ChildItem $_ -File | Where-Object Length) }
    Comprobar (-not $vacias) 'ninguna carpeta de licencias está vacía'
}

# Cambia una copia del repo y espera que el paquete no se arme.
function Probar-Falla([string]$caso, [string]$mensaje, [scriptblock]$cambio) {
    $copia = "$temporal/$caso"
    foreach ($archivo in git -C $repo -c core.quotePath=false ls-files --cached --others --exclude-standard) {
        $destino = New-Item -ItemType Directory -Force (Split-Path "$copia/$archivo")
        Copy-Item "$repo/$archivo" $destino
    }
    # De una corrida anterior: si queda, alguien podría publicarlo.
    $null = New-Item -Force "$copia/target/paquete/viejo.zip"
    $json = "$copia/empaquetado/dependencias.json"
    $dependencias = Get-Content $json -Raw | ConvertFrom-Json -AsHashtable
    Push-Location $copia
    try { & $cambio $dependencias } finally { Pop-Location }
    $dependencias | ConvertTo-Json -Depth 10 | Set-Content $json

    $PSNativeCommandUseErrorActionPreference = $false
    $salida = pwsh -NoProfile -File "$copia/empaquetado/empaquetar.ps1" 2>&1 | Out-String
    Comprobar ($LASTEXITCODE -ne 0) "$caso`: falla"
    # Sin los colores ni los cortes de línea con los que PowerShell muestra un error.
    $plana = $salida -replace '\e\[[\d;]*m' -replace '[\s|]+', ' '
    Comprobar ($plana.Contains($mensaje)) "$caso`: dice '$mensaje' $(if (-not $plana.Contains($mensaje)) { $salida })"
    Comprobar (-not (Get-ChildItem "$copia/target/paquete" -ErrorAction Ignore)) "$caso`: no deja ningún paquete"
}

try {
    Probar-Paquete
    Probar-Falla 'rust-sin-revisar' 'sin revisar: itoa' {
        param($dependencias) $dependencias.rust.Remove('itoa')
    }
    Probar-Falla 'rust-otra-licencia' 'sin revisar: itoa' {
        param($dependencias) $dependencias.rust['itoa'] = 'GPL-3.0'
    }
    Probar-Falla 'rust-sin-licencia' 'falta la licencia de sin-licencia' {
        param($dependencias)
        $dependencias.rust['sin-licencia'] = 'MIT'
        $null = New-Item -ItemType Directory sin-licencia/src
        $null = New-Item sin-licencia/src/lib.rs
        Set-Content sin-licencia/Cargo.toml "[package]`nname = `"sin-licencia`"`nversion = `"1.0.0`"`nedition = `"2024`"`nlicense = `"MIT`""
        (Get-Content Cargo.toml -Raw).Replace("[dependencies]`n", "[dependencies]`nsin-licencia = { path = `"sin-licencia`" }`n") | Set-Content Cargo.toml
        $null = cargo metadata --offline --format-version 1
    }
    Probar-Falla 'csharp-sin-revisar' 'sin revisar: HidSharp' {
        param($dependencias) $dependencias.csharp['HidSharp'].version = '2.6.3'
    }
    Probar-Falla 'csharp-sin-licencia' 'falta la licencia de DiskInfoToolkit' {
        Remove-Item empaquetado/licencias/DiskInfoToolkit/LICENSE
    }
    # El único texto de la licencia de los módulos de PawnIO.
    Probar-Falla 'csharp-sin-licencia-de-lo-que-trae' 'falta la licencia de LibreHardwareMonitorLib' {
        Clear-Content empaquetado/licencias/LibreHardwareMonitorLib/THIRD-PARTY-NOTICES.txt
    }
    Write-Host 'El paquete está bien.'
}
finally {
    Remove-Item $temporal -Recurse -Force -ErrorAction Ignore
}
# El último comando fue uno que tenía que fallar: GitHub Actions tomaría su código.
exit 0
