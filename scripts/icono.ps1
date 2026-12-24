# Dibuja el logo (Hilos) y deja el icono del programa de la PC:
#   crates\pc\icono.res   el del .exe, que el enlazador mete dentro
#   crates\pc\icono.rgba  el de la ventana (64x64, RGBA sin cabecera)
# Sus salidas van en git: solo hay que correrlo si cambia el dibujo.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$pc = Join-Path (Split-Path -Parent $PSScriptRoot) 'crates\pc'

# Curvas de Bezier sobre una rejilla de 48: ancho, opacidad y puntos.
$grande = @(
    @{ ancho = 3.4; alfa = 1.0; p = 4,24, 11,24, 13,9, 19,9, 25,9, 26,39, 32,39, 38,39, 38,24, 44,24 },
    @{ ancho = 2.0; alfa = 0.6; p = 4,24, 12,24, 14,33, 19,33, 24,33, 27,15, 32,15, 37,15, 38,24, 44,24 },
    @{ ancho = 1.4; alfa = 0.35; p = 4,24, 13,24, 16,18, 20,18, 24,18, 27,30, 32,30, 37,30, 38,24, 44,24 }
)
# Hasta 24 px, dos hilos cruzados: se siguen reconociendo.
$chico = @(
    @{ ancho = 5.5; alfa = 1.0; p = 4,24, 11,24, 13,9, 19,9, 25,9, 26,39, 32,39, 38,39, 38,24, 44,24 },
    @{ ancho = 4.0; alfa = 0.5; p = 4,24, 11,24, 13,36, 19,36, 25,36, 26,12, 32,12, 38,12, 38,24, 44,24 }
)

function New-Dibujo([int]$lado) {
    $mapa = New-Object System.Drawing.Bitmap $lado, $lado, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($mapa)
    $g.SmoothingMode = 'AntiAlias'
    $g.PixelOffsetMode = 'HighQuality'

    # El cuadrado negro de esquinas redondas.
    $d = [single]($lado * 0.44)
    $fin = [single]($lado - $d)
    $caja = New-Object System.Drawing.Drawing2D.GraphicsPath
    $caja.AddArc(0, 0, $d, $d, 180, 90)
    $caja.AddArc($fin, 0, $d, $d, 270, 90)
    $caja.AddArc($fin, $fin, $d, $d, 0, 90)
    $caja.AddArc(0, $fin, $d, $d, 90, 90)
    $caja.CloseFigure()
    $g.FillPath([System.Drawing.Brushes]::Black, $caja)

    $pequeno = $lado -le 24
    $parte = if ($pequeno) { 0.9 } else { 0.7 }
    $escala = $lado * $parte / 48
    $margen = $lado * (1 - $parte) / 2
    $hilos = if ($pequeno) { $chico } else { $grande }
    foreach ($hilo in ($hilos | Sort-Object { $_.alfa })) {
        $puntos = [System.Drawing.PointF[]]@(
            for ($i = 0; $i -lt $hilo.p.Count; $i += 2) {
                New-Object System.Drawing.PointF ([single]($margen + $hilo.p[$i] * $escala)), ([single]($margen + $hilo.p[$i + 1] * $escala))
            })
        $a = [int](255 * $hilo.alfa)
        $pincel = New-Object System.Drawing.Drawing2D.LinearGradientBrush `
            (New-Object System.Drawing.PointF ([single]$margen), 0), `
            (New-Object System.Drawing.PointF ([single]($margen + 48 * $escala)), 0), `
            ([System.Drawing.Color]::Black), ([System.Drawing.Color]::Black)
        $mezcla = New-Object System.Drawing.Drawing2D.ColorBlend 3
        $mezcla.Colors = [System.Drawing.Color[]]@(
            [System.Drawing.Color]::FromArgb($a, 0xCE, 0x30, 0x1E),
            [System.Drawing.Color]::FromArgb($a, 0xF7, 0x4C, 0x00),
            [System.Drawing.Color]::FromArgb($a, 0xFF, 0x96, 0x28))
        $mezcla.Positions = [single[]]@(0, 0.5, 1)
        $pincel.InterpolationColors = $mezcla
        $pincel.WrapMode = 'TileFlipX'
        $lapiz = New-Object System.Drawing.Pen $pincel, ([single]($hilo.ancho * $escala))
        $lapiz.StartCap = 'Round'
        $lapiz.EndCap = 'Round'
        $g.DrawBeziers($lapiz, $puntos)
        $lapiz.Dispose()
        $pincel.Dispose()
    }
    $g.Dispose()
    $mapa
}

# --- El .res: un icono por tamano (en PNG) y el grupo que los junta. ---
$salida = New-Object System.IO.MemoryStream
$w = New-Object System.IO.BinaryWriter $salida

function Add-Recurso([int]$tipo, [int]$nombre, [byte[]]$datos, [int]$marcas) {
    $w.Write([uint32]$datos.Length); $w.Write([uint32]32)
    $w.Write([uint16]0xFFFF); $w.Write([uint16]$tipo)
    $w.Write([uint16]0xFFFF); $w.Write([uint16]$nombre)
    $w.Write([uint32]0); $w.Write([uint16]$marcas); $w.Write([uint16]0x0409)
    $w.Write([uint32]0); $w.Write([uint32]0)
    $w.Write($datos)
    while ($salida.Length % 4) { $w.Write([byte]0) }
}

# La entrada vacia con la que empieza todo .res.
$w.Write([uint32]0); $w.Write([uint32]32)
foreach ($n in 0xFFFF, 0, 0xFFFF, 0) { $w.Write([uint16]$n) }
$w.Write([byte[]]::new(16))

$lados = 16, 20, 24, 32, 40, 48, 64, 256
$grupo = New-Object System.IO.MemoryStream
$gw = New-Object System.IO.BinaryWriter $grupo
$gw.Write([uint16]0); $gw.Write([uint16]1); $gw.Write([uint16]$lados.Count)
$id = 0
foreach ($lado in $lados) {
    $id++
    $mapa = New-Dibujo $lado
    $png = New-Object System.IO.MemoryStream
    $mapa.Save($png, [System.Drawing.Imaging.ImageFormat]::Png)
    $mapa.Dispose()
    $datos = $png.ToArray()
    Add-Recurso 3 $id $datos 0x1010
    $gw.Write([byte]($lado % 256)); $gw.Write([byte]($lado % 256)); $gw.Write([byte]0); $gw.Write([byte]0)
    $gw.Write([uint16]1); $gw.Write([uint16]32); $gw.Write([uint32]$datos.Length); $gw.Write([uint16]$id)
}
Add-Recurso 14 1 $grupo.ToArray() 0x1030
[System.IO.File]::WriteAllBytes((Join-Path $pc 'icono.res'), $salida.ToArray())

# --- El de la ventana. ---
$mapa = New-Dibujo 64
$rgba = [byte[]]::new(64 * 64 * 4)
$i = 0
foreach ($y in 0..63) {
    foreach ($x in 0..63) {
        $c = $mapa.GetPixel($x, $y)
        $rgba[$i] = $c.R; $rgba[$i + 1] = $c.G; $rgba[$i + 2] = $c.B; $rgba[$i + 3] = $c.A
        $i += 4
    }
}
$mapa.Dispose()
[System.IO.File]::WriteAllBytes((Join-Path $pc 'icono.rgba'), $rgba)

# --- Los del paquete de Linux. ---
$linux = Join-Path $PSScriptRoot 'paquete\linux'
foreach ($lado in 64, 256) {
    $mapa = New-Dibujo $lado
    $mapa.Save((Join-Path $linux "rustwaves-$lado.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $mapa.Dispose()
}
Get-Item (Join-Path $pc 'icono.res'), (Join-Path $pc 'icono.rgba') | ForEach-Object { '{0}  {1} bytes' -f $_.Name, $_.Length }
