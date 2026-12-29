# Mide el sonido y las esperas de RustWaves, sin que se oiga nada: el motor de la PC y el
# codigo del celular de verdad, los dos dentro de esta maquina.
#
#   .\laboratorio\medir\sonido.ps1 -Paso Preparar              # compila (varios minutos la primera vez)
#   .\laboratorio\medir\sonido.ps1 -Simular                    # que haria, sin medir
#   .\laboratorio\medir\sonido.ps1                             # las tres partes, en calma: 3 minutos
#   .\laboratorio\medir\sonido.ps1 -Parte voz                  # una sola: 1 minuto
#   .\laboratorio\medir\sonido.ps1 -Parte voz -Carga 12        # con 12 hilos calculando, como mucho 60 s
#   .\laboratorio\medir\sonido.ps1 -Parte voz -Carga 12 -SinArchivo -Veces 5   # 5 tandas y su suma: 7 minutos
#   .\laboratorio\medir\sonido.ps1 -Parte aguante -Minutos 60  # habla, oye, corta y manda archivos
#
# Partes: voz (celular a PC), musica-baja (PC a celular), musica-sube (celular a PC).
# Cada una pasa dos veces por calma, ventana (alguien pide la vista 60 veces por segundo) y
# archivo (pasan 300 MB inventados); musica-sube no lleva archivo.
# Una tanda da 14 s de cada cosa: no ver cortes en ella no prueba que no los haya (caben 13
# por minuto). -Veces N la repite y suma los turnos, y entre dos con carga la PC descansa
# -Descanso segundos. -SinArchivo deja calma y ventana, con 24 s de cada una por tanda.
# -Ensayo pone estorbos a proposito: sirve para comprobar que el medidor los ve.
# No abre ningun aparato de sonido, no captura lo que suena y no sale de 127.0.0.0/8.
param(
    [ValidateSet('Medir', 'Preparar')][string]$Paso = 'Medir',
    [ValidateSet('todas', 'voz', 'musica-baja', 'musica-sube', 'aguante')][string]$Parte = 'todas',
    [ValidateRange(0, 64)][int]$Carga = 0,
    [ValidateRange(1, 12)][int]$Segundos = 7,
    [ValidateRange(1, 4)][int]$Rondas = 2,
    [ValidateRange(1, 20)][int]$Veces = 1,
    [ValidateRange(5, 300)][int]$Descanso = 20,
    [switch]$SinArchivo,
    [ValidateRange(1, 60)][int]$Minutos = 5,
    [switch]$Limpiar,
    [switch]$Ensayo,
    [string]$Exe,
    [string]$Carpeta = 'D:\RustWaves-tmp\2026-12-28-coordinador-medir-071\zona3-sonido',
    [switch]$Simular)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$fuente = Join-Path $raiz 'laboratorio\banco\sonido'
$turno = 'D:\RustWaves-tmp\compila.turno'
if (-not $Exe) { $Exe = Join-Path $Carpeta 'sonido.exe' }

if ($Paso -eq 'Preparar') {
    if ($Simular) { "Compilaria $fuente y dejaria $Exe"; exit 0 }
    New-Item -ItemType Directory -Force -Path $Carpeta | Out-Null
    . (Join-Path $raiz 'scripts\entorno.ps1')
    $mio = $false
    while (-not $mio) {
        try { New-Item -ItemType Directory -Path $turno -ErrorAction Stop | Out-Null; $mio = $true }
        catch { if (-not (Test-Path -LiteralPath $turno)) { throw }; Start-Sleep -Seconds 2 }
    }
    try {
        $env:CARGO_TARGET_DIR = Join-Path $raiz 'target'
        cargo build --release --locked -j 4 --manifest-path (Join-Path $fuente 'Cargo.toml')
        if ($LASTEXITCODE -ne 0) { throw 'cargo build fallo' }
        Copy-Item -LiteralPath (Join-Path $raiz 'target\release\sonido.exe') -Destination $Exe
        # De que codigo salio: la version, lo guardado y si habia cambios sin guardar.
        $version = [regex]::Match((Get-Content -Raw -LiteralPath (Join-Path $raiz 'Cargo.toml')), '(?m)^version = "([^"]+)"').Groups[1].Value
        $corto = git -C $raiz rev-parse --short HEAD
        $sucio = if (git -C $raiz status --porcelain -- crates Cargo.lock) { ' con cambios sin guardar en crates' } else { '' }
        Set-Content -LiteralPath "$Exe.txt" -Value "RustWaves $version, $corto$sucio" -Encoding utf8
    }
    finally { Remove-Item -LiteralPath $turno }
    "Listo: $Exe"
    exit 0
}

$partes = @(if ($Parte -eq 'todas') { 'voz', 'musica-baja', 'musica-sube' } else { $Parte })
if ($Parte -eq 'aguante' -and ($Carga -or $Ensayo -or $Limpiar -or $SinArchivo -or $Veces -gt 1)) {
    throw 'aguante no lleva -Carga, -Ensayo, -Limpiar, -SinArchivo ni -Veces'
}
# Lo mas que cabe en los 60 s que puede durar la carga.
if ($SinArchivo -and -not $PSBoundParameters.ContainsKey('Segundos')) { $Segundos = 12 }
if ($Simular) {
    foreach ($p in $partes) {
        if ($p -eq 'aguante') { "Mediria aguante durante $Minutos minutos" ; continue }
        $escenarios = if ($SinArchivo -or $p -eq 'musica-sube') { 2 } else { 3 }
        "Mediria $p $Veces veces, en unos $(15 + $Rondas * $escenarios * ($Segundos + 1)) s cada una, con $Carga hilos de carga"
        "    en total, $($Veces * $Rondas * $Segundos) s de cada cosa"
    }
    if ($Carga) { "Entre tanda y tanda, $Descanso s de descanso" }
    if (-not (Test-Path -LiteralPath $Exe)) { "Falta $Exe (-Paso Preparar)" }
    'Simulacion: no se midio nada'
    exit 0
}
if (-not (Test-Path -LiteralPath $Exe)) { throw "falta $Exe (-Paso Preparar)" }
[Console]::OutputEncoding = [Text.Encoding]::UTF8

# Quien trabaja a la vez: no se cierra nada, solo se dice. Primero si alguien compila o
# tiene abierto algo de RustWaves; despues, los tres que mas procesador gastan en un segundo.
function Get-Otros {
    $nombres = 'cargo', 'rustc', 'link', 'java', 'emulator', 'qemu-system*', 'banco', 'rustwaves'
    $otros = Get-Process -Name $nombres -ErrorAction SilentlyContinue | Group-Object ProcessName | ForEach-Object { "$($_.Name) x$($_.Count)" }
    $antes = @{}
    Get-Process | ForEach-Object { $antes[$_.Id] = $_.CPU }
    $reloj = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds 1
    $mas = Get-Process | Where-Object { $_.Id -ne 0 -and $antes.ContainsKey($_.Id) } |
        ForEach-Object { [pscustomobject]@{ N = $_.ProcessName; P = 100 * ($_.CPU - $antes[$_.Id]) / $reloj.Elapsed.TotalSeconds / [Environment]::ProcessorCount } } |
        Sort-Object P -Descending | Select-Object -First 3 | ForEach-Object { '{0} {1:N0} %' -f $_.N, $_.P }
    "$(if ($otros) { $otros -join ', ' } else { 'nadie' }). Los que mas gastan: $($mas -join ', ')"
}
# Suma lo contado en varias tandas de una parte. Los tiempos no se suman: estan en cada una.
function Show-Suma([string]$p, [string[]]$resumenes, [string]$archivo) {
    $sumas = [ordered]@{}
    $valen = 0
    foreach ($resumen in $resumenes) {
        $lineas = @(Get-Content -Encoding utf8 -LiteralPath $resumen)
        if ($lineas[0] -match 'NO VALE.*') { "    No se suma $(Split-Path -Leaf $resumen): $($Matches[0])"; continue }
        $valen++
        foreach ($f in $lineas | Select-Object -Skip 1 | ConvertFrom-Csv -Delimiter ';') {
            if ($f.unidad -notmatch '^veces de (\d+)$') { continue }
            $turnos = [int]$Matches[1]
            $clave = "$($f.escenario);$($f.medida)"
            if (-not $sumas.Contains($clave)) { $sumas[$clave] = [pscustomobject]@{ N = 0; Turnos = 0; Con = 0 } }
            $sumas[$clave].N += [int]$f.n
            $sumas[$clave].Turnos += $turnos
            if ([int]$f.n) { $sumas[$clave].Con++ }
        }
    }
    "=== SUMA de ${p}: valen $valen de $Veces tandas, con $Carga hilos de carga$(if ($Ensayo) { '. ENSAYO: no son cifras del programa' })"
    '    Se cuentan turnos de 10 ms: un solo corte largo son varios seguidos.'
    $filas = @('escenario;medida;n;segundos;tandas con alguno;tandas')
    foreach ($clave in $sumas.Keys) {
        $s = $sumas[$clave]
        $segundos = $s.Turnos / 100
        if (-not $segundos) { continue }
        # Sin ver ninguno: cuando pasan 3 de promedio, no ver ninguno ocurre 5 de cada 100 veces.
        $dice = if ($s.N) { "en $($s.Con) de las $valen tandas" } else { "menos de $([math]::Round(180 / $segundos, 1)) por minuto (al 95 %)" }
        '  {0,-54} {1,7} en {2} s: {3}' -f $clave.Replace(';', ': '), $s.N, [math]::Round($segundos), $dice
        $filas += "$clave;$($s.N);$segundos;$($s.Con);$valen"
    }
    Set-Content -LiteralPath $archivo -Value $filas -Encoding utf8
    "Suma: $archivo"
}
$de = if (Test-Path -LiteralPath "$Exe.txt") { (Get-Content -Raw -Encoding utf8 -LiteralPath "$Exe.txt").Trim() } else { 'version sin anotar' }
$salida = 0
$hechas = @{}
$van = 0
# Cada vuelta pasa por todas las partes: lo que cambie en la PC se reparte.
foreach ($p in $partes * $Veces) {
    if ($Carga -and $van) { "    Descansa $Descanso s"; Start-Sleep -Seconds $Descanso }
    $van++
    $ahora = Get-Date
    $marca = '{0:yyyy-MM-dd_HHmmss} {1}' -f $ahora, $de
    $argumentos = @('--salida', $Carpeta, '--marca', $marca, '--padre', $PID)
    if ($p -eq 'aguante') { $argumentos += '--aguante', $Minutos }
    else {
        $argumentos += '--parte', $p, '--segundos', $Segundos, '--rondas', $Rondas, '--carga', $Carga
        if ($SinArchivo) { $argumentos += '--sin-archivo' }
        if ($Limpiar) { $argumentos += '--limpiar' }
        if ($Ensayo) { $argumentos += '--ensayo' }
    }
    "--- $p ($van de $($partes.Count * $Veces)). Trabajando a la vez, al empezar: $(Get-Otros)"
    try {
        & $Exe @argumentos
        if ($LASTEXITCODE -ne 0) { "$p fallo: salio con $LASTEXITCODE"; $salida = 1 }
        else { $hechas[$p] += @(Join-Path $Carpeta "$($marca.Split(' ')[0])-$p-carga$Carga$(if ($Ensayo) { '-ENSAYO' })-resumen.csv") }
    }
    finally {
        # Lo que quede si se corto a medias.
        Get-ChildItem -LiteralPath $Carpeta -Directory -Filter 'temporal-*' | Where-Object {
            -not (Get-Process -Id ($_.Name -replace '\D') -ErrorAction SilentlyContinue)
        } | Remove-Item -Recurse -Force
    }
    "    Trabajando a la vez, al acabar: $(Get-Otros)"
}
if ($Veces -gt 1) {
    foreach ($p in $partes | Where-Object { $hechas[$_] }) {
        Show-Suma $p $hechas[$p] ($hechas[$p][0] -replace 'resumen\.csv$', 'suma.csv')
    }
}
exit $salida
