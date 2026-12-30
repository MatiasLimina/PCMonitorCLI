#Requires -Version 7.4
<#
Dibuja `pcmonitor.ico` a partir del logo aprobado, en `docs/design/logo-pcmonitor`. Hay
que correrlo a mano si cambia el logo: el ícono está en el repo y compilar no lo rehace.
#>
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$logo = "$(Split-Path $PSScriptRoot)/docs/design/logo-pcmonitor"
$dibujos = [ordered]@{
    16 = 'opcion-16.svg'; 20 = 'opcion-20.svg'; 24 = 'opcion-24.svg'
    32 = 'opcion.svg'; 48 = 'opcion.svg'; 64 = 'opcion.svg'; 256 = 'opcion.svg'
}

# Solo entiende lo que usa el logo: formas de un color, con lados rectos y en ruta absoluta.
function Dibujar([string]$archivo, [int]$lado) {
    $svg = ([xml](Get-Content $archivo -Raw)).svg
    $imagen = [Drawing.Bitmap]::new($lado, $lado, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $lienzo = [Drawing.Graphics]::FromImage($imagen)
    # Las coordenadas son bordes de píxel, no centros.
    $lienzo.PixelOffsetMode = 'Half'
    $escala = $lado / [int]$svg.viewBox.Split(' ')[2]
    foreach ($forma in $svg.path) {
        if ($forma.d -cnotmatch '^(M\d+ \d+([HV]\d+)+Z)+$') { throw "No se entiende esta forma de $archivo`: $($forma.d)" }
        $pincel = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml($forma.fill))
        foreach ($contorno in $forma.d.TrimEnd('Z').Split('Z')) {
            $x = $y = 0
            $puntos = foreach ($paso in [regex]::Matches($contorno, '([MHV])(\d+)(?: (\d+))?')) {
                $valor = [int]$paso.Groups[2].Value * $escala
                switch ($paso.Groups[1].Value) {
                    'M' { $x = $valor; $y = [int]$paso.Groups[3].Value * $escala }
                    'H' { $x = $valor }
                    'V' { $y = $valor }
                }
                if ($x % 1 -or $y % 1) { throw "$archivo no cae en píxeles enteros a $lado px" }
                [Drawing.Point]::new($x, $y)
            }
            $lienzo.FillPolygon($pincel, [Drawing.Point[]]$puntos)
        }
        $pincel.Dispose()
    }
    $lienzo.Dispose()
    $imagen
}

function En-Png($imagen) {
    $memoria = [IO.MemoryStream]::new()
    $imagen.Save($memoria, [Drawing.Imaging.ImageFormat]::Png)
    , $memoria.ToArray()
}

# El formato clásico de los íconos: un BMP sin su encabezado de archivo, de abajo hacia
# arriba, y una máscara de 1 bit que acá queda en 0 porque manda la transparencia.
function En-Bmp($imagen) {
    $lado = $imagen.Width
    $memoria = [IO.MemoryStream]::new()
    $datos = [IO.BinaryWriter]::new($memoria)
    foreach ($campo in 40, $lado, (2 * $lado)) { $datos.Write([int]$campo) }
    $datos.Write([int16]1)
    $datos.Write([int16]32)
    foreach ($campo in 1..6) { $datos.Write([int]0) }
    foreach ($y in ($lado - 1)..0) {
        foreach ($x in 0..($lado - 1)) { $datos.Write($imagen.GetPixel($x, $y).ToArgb()) }
    }
    $datos.Write([byte[]]::new([Math]::Ceiling($lado / 32) * 4 * $lado))
    , $memoria.ToArray()
}

$imagenes = foreach ($lado in $dibujos.Keys) {
    # Sin [object], tomaría el lado como posición y no como clave.
    $imagen = Dibujar "$logo/$($dibujos[[object]$lado])" $lado
    # A 256 px, un BMP pesaría 270 KB.
    @{ lado = $lado; datos = $lado -eq 256 ? (En-Png $imagen) : (En-Bmp $imagen) }
}

$memoria = [IO.MemoryStream]::new()
$ico = [IO.BinaryWriter]::new($memoria)
foreach ($campo in 0, 1, $imagenes.Count) { $ico.Write([int16]$campo) }
$posicion = 6 + 16 * $imagenes.Count
foreach ($imagen in $imagenes) {
    # Un 0 quiere decir 256.
    foreach ($campo in ($imagen.lado % 256), ($imagen.lado % 256), 0, 0) { $ico.Write([byte]$campo) }
    foreach ($campo in 1, 32) { $ico.Write([int16]$campo) }
    foreach ($campo in $imagen.datos.Length, $posicion) { $ico.Write([int]$campo) }
    $posicion += $imagen.datos.Length
}
foreach ($imagen in $imagenes) { $ico.Write([byte[]]$imagen.datos) }
[IO.File]::WriteAllBytes("$PSScriptRoot/pcmonitor.ico", $memoria.ToArray())
