# Cuanto tarda cada pagina de la ventana, sin abrirla. No toca el RustWaves instalado
# ni el abierto: corre un programa de prueba aparte, con datos inventados.
#   -Compilar        : solo hace el medidor, version final (varios minutos), y lo guarda con su -Nombre.
#   -Nombre x        : que medidor (ultimo). Uno con otro nombre no se pisa: asi se guarda cada version.
#   -Antes x -Ahora y: compara dos medidores ya hechos, por nombre o por ruta, alternandolos en cada
#                      parte (antes, ahora, ahora, antes).
#   -Vueltas N       : cuantas veces cada uno por parte (1, o 2 si se compara).
#   -Parte a,b       : solo esas partes. Sin decirlo, todas.
#   -Veces N         : cuadros por pagina, fase, idioma y escala (24).
#   -Carga N         : N hilos que solo calculan, en un proceso aparte y en prioridad normal.
#                      Apagada por omision; dura 60 s como mucho por tanda y se apaga sola.
#                      Lo que no quepa en esos 60 s se dice, para pedirlo en otra tanda.
#   -Simular         : dice lo que haria y no hace nada.
# Es para saber QUE PAGINA cuesta, en calma. Como responde la ventana con el procesador lleno lo
# dice ventana.ps1 -Carga: aqui nadie duerme ni despierta. Con -Carga se ensenan ciclos y no ms, y
# solo valen al lado de otra corrida con la misma carga.
param(
    [string[]]$Parte = @(),
    [ValidateRange(2, 500)][int]$Veces = 24,
    [ValidateRange(0, 64)][int]$Carga = 0,
    [ValidateRange(2, 60)][int]$Segundos = 60,
    [string]$Salida = 'D:\RustWaves-tmp\2026-12-28-coordinador-medir-071\paginas',
    [ValidatePattern('^[\w.-]+$')][string]$Nombre = 'ultimo',
    [string]$Antes, [string]$Ahora,
    [ValidateRange(0, 10)][int]$Vueltas = 0,
    [switch]$Compilar,
    [switch]$Simular
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$raiz = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
# Lo que tarda cada parte con 24 veces, a ojo, para el aviso.
$DURAN = [ordered]@{ microfono = 4; parlante = 4; senal = 1; celulares = 3; enviar = 7; pregunta = 17; ajustes = 4; letras = 8; ayuda = 6; menu = 1 }
$todas = @($DURAN.Keys)
$pedidas = @($Parte | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
$raras = @($pedidas | Where-Object { $_ -notin $todas })
if ($raras) { Write-Output "No hay parte: $($raras -join ', '). Son: $($todas -join ', ')."; exit 1 }
if (-not $pedidas) { $pedidas = $todas }

function Get-Ruta([string]$Cual) {
    if ($Cual -match '[\\/]') { return $Cual }
    Join-Path $Salida "medidor-paginas-$Cual.exe"
}
if ($Antes -or $Ahora) {
    if (-not ($Antes -and $Ahora) -or $Compilar) { 'Para comparar hacen falta -Antes y -Ahora, ya compilados.'; exit 1 }
    $medidores = @(@{ Quien = 'antes'; Exe = Get-Ruta $Antes }, @{ Quien = 'ahora'; Exe = Get-Ruta $Ahora })
}
else { $medidores = @(@{ Quien = 'unico'; Exe = Get-Ruta $Nombre }) }
if ($Vueltas -eq 0) { $Vueltas = $medidores.Count }
$guardado = Get-Ruta $Nombre
$pisa = $Compilar -and $Nombre -ne 'ultimo' -and (Test-Path -LiteralPath $guardado)

if ($Simular) {
    'Simulacion: no se hace nada.'
    if ($pisa) { " No empezaria: ya hay $guardado y no se pisa." }
    elseif ($Compilar) { " Se haria el medidor con cargo (version final) y se dejaria en $guardado" }
    else {
        $dura = ($pedidas | ForEach-Object { $DURAN[$_] } | Measure-Object -Sum).Sum * [math]::Max(0.3, $Veces / 24) * $medidores.Count * $Vueltas
        " Partes: $($pedidas -join ', '); $Veces cuadros por pagina, fase, idioma y escala; $Vueltas vuelta(s). Unos $([math]::Ceiling($dura + 4)) s en calma."
        foreach ($m in $medidores) { " Medidor $($m.Quien): $($m.Exe)$(if (-not (Test-Path -LiteralPath $m.Exe)) { ' (FALTA)' })" }
        if ($Carga) { " Con $Carga hilos de carga, como mucho $Segundos s. Se ensenarian ciclos, no ms." } else { ' Sin carga.' }
        " Resultados en $Salida"
    }
    exit 0
}
New-Item -ItemType Directory -Force -Path $Salida | Out-Null

if ($Compilar) {
    if ($pisa) { "Ya hay $guardado y no se pisa: usa otro -Nombre."; exit 1 }
    $turno = 'D:\RustWaves-tmp\compila.turno'
    # Una compilacion a la vez en toda la PC: crear la carpeta es tener el turno.
    while ($true) {
        try { New-Item -ItemType Directory -Path $turno -ErrorAction Stop | Out-Null; break } catch { Start-Sleep -Seconds 2 }
    }
    try {
        . (Join-Path $raiz 'scripts\entorno.ps1')
        Push-Location $raiz
        $dicho = & cargo test --release --locked -j 4 -p pc --lib --no-run 2>&1 | ForEach-Object { "$_" }
        if ($LASTEXITCODE -ne 0) { $dicho | Select-Object -Last 60; throw 'No compilo.' }
        $linea = $dicho | Where-Object { $_ -match 'Executable .*\((.+\.exe)\)' } | Select-Object -Last 1
        if (-not $linea -or $linea -notmatch '\((.+\.exe)\)') { throw 'No se hallo el programa compilado.' }
        $hecho = $Matches[1]
        if (-not [IO.Path]::IsPathRooted($hecho)) { $hecho = Join-Path $raiz $hecho }
        Copy-Item -LiteralPath $hecho -Destination $guardado -Force
        # Que codigo es, y con que medidor: dos medidores distintos no se comparan.
        $sueltos = @(& git status --porcelain -- crates Cargo.lock | ForEach-Object { $_.Substring(3) })
        $commit = (& git rev-parse --short HEAD) + $(if ($sueltos) { ", con cambios sin guardar en $($sueltos -join ', ')" })
        $regla = (Get-FileHash -LiteralPath 'crates\pc\src\ventana\rapidez.rs').Hash.Substring(0, 12)
        Set-Content -LiteralPath "$guardado.txt" -Value $commit, $regla -Encoding utf8
    }
    finally {
        Pop-Location -ErrorAction SilentlyContinue
        Remove-Item -LiteralPath $turno -ErrorAction SilentlyContinue
    }
    "Medidor listo: $guardado ($commit)"
    exit 0
}
foreach ($m in $medidores) {
    if (-not (Test-Path -LiteralPath $m.Exe)) { "Falta $($m.Exe): corre antes con -Compilar -Nombre."; exit 1 }
    # Uno de los primeros dejaria las columnas cambiadas.
    if (-not [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($m.Exe)).Contains('RW_QUIEN')) {
        "$($m.Exe) es de un medidor anterior a este guion: hay que compilarlo otra vez."; exit 1
    }
    $m.Codigo, $m.Regla = if (Test-Path -LiteralPath "$($m.Exe).txt") { Get-Content -LiteralPath "$($m.Exe).txt" } else { 'sin anotar', 'sin anotar' }
}

Add-Type -Namespace Medir -Name Reloj -MemberDefinition @'
[DllImport("kernel32.dll")] static extern bool GetSystemTimes(out long libre, out long nucleo, out long usuario);
public static long[] Leer() { long l, n, u; GetSystemTimes(out l, out n, out u); return new long[] { l, n + u }; }
'@

# El procesador en uso entre dos lecturas, en tanto por ciento del equipo entero, sin lo que
# gastaron los programas de esta medida.
function Get-Uso([long[]]$De, [long[]]$A, [double]$Propio = 0) {
    $total = $A[1] - $De[1]
    if ($total -le 0) { return 0.0 }
    [math]::Round([math]::Max(0, 100.0 * ($total - ($A[0] - $De[0]) - $Propio) / $total), 1)
}
function Get-Gasto($Proceso) { try { $Proceso.Refresh(); $Proceso.TotalProcessorTime.Ticks } catch { 0 } }
function Get-Compilando { @(Get-Process cargo, rustc, link, lld-link, java -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name -Unique) }

function Start-Medidor([string]$Exe, [string]$Prueba, [hashtable]$Con) {
    $como = [Diagnostics.ProcessStartInfo]::new($Exe)
    foreach ($a in "ventana::rapidez::$Prueba", '--exact', '--ignored', '--nocapture', '--test-threads=1') { $como.ArgumentList.Add($a) }
    foreach ($k in $Con.Keys) { $como.Environment[$k] = "$($Con[$k])" }
    $como.UseShellExecute = $false
    $como.CreateNoWindow = $true
    $como.RedirectStandardOutput = $true
    $como.RedirectStandardError = $true
    $como.StandardOutputEncoding = [Text.Encoding]::UTF8
    $como.StandardErrorEncoding = [Text.Encoding]::UTF8
    [Diagnostics.Process]::Start($como)
}

$cuando = Get-Date
$comparan = $medidores.Count -eq 2
$base = Join-Path $Salida ('{0:yyyyMMdd-HHmmss}{1}-carga{2}' -f $cuando, $(if ($comparan) { '-compara' }), $Carga)
$informe = "$base.txt"
function Write-Dicho([string]$Que) { Write-Output $Que; Add-Content -LiteralPath $informe -Value $Que -Encoding utf8 }

Set-Content -LiteralPath "$base-crudo.csv" -Encoding utf8 -Value ('medidor;vuelta;parte;pagina;idioma;escala;fase;n;armar_ms;triangulos_ms;' +
    'armar_kc;triangulos_kc;dibujos_nuevos;textos_nuevos;textos;vertices;kb_a_la_grafica')
$fases = 'estreno', 'primera', 'siguiente', 'cambia', 'triangulos'
$columnas = foreach ($en in 'ms', 'kc') { foreach ($que in $fases) { foreach ($n in 'mitad', '95', 'peor') { "${que}_${en}_$n" } } }
$dibujan = foreach ($en in 'ms', 'kc') { foreach ($n in 'mitad', '95', 'peor') { "dibujan_${en}_$n" } }
Set-Content -LiteralPath "$base-resumen.csv" -Encoding utf8 -Value ('medidor;vuelta;parte;pagina;que_cambia;' + ($columnas -join ';') +
    ';cuadros_cambia;cuadros_que_dibujan;' + ($dibujan -join ';') +
    ';nuevos_primera;nuevos_siguiente;nuevos_cambia;vertices;kb_peor;cuadros_por_segundo_quieta;quien_los_pide')

$compilando = Get-Compilando
$uno = [Medir.Reloj]::Leer()
Start-Sleep -Seconds 3
$usoAntes = Get-Uso $uno ([Medir.Reloj]::Leer())
Write-Dicho "Paginas de la ventana, sin abrirla. $($cuando.ToString('yyyy-MM-dd HH:mm')). $([Environment]::ProcessorCount) hilos. $Veces cuadros por pagina, fase, idioma y escala; $Vueltas vuelta(s)."
foreach ($m in $medidores) { Write-Dicho "Medidor $($m.Quien): $($m.Exe). Codigo $($m.Codigo)" }
if ($comparan -and ($medidores[0].Regla -ne $medidores[1].Regla -or $medidores[0].Regla -eq 'sin anotar')) {
    Write-Dicho 'OJO: no consta que los dos midan igual (rapidez.rs cambio entre uno y otro): sus cifras pueden no compararse.'
}
Write-Dicho "Procesador en uso antes: $usoAntes %.$(if ($compilando) { " OJO, alguien compilaba: $($compilando -join ', ')." })"
if ($Carga) {
    Write-Dicho "Carga: $Carga hilos en un proceso aparte, prioridad normal, $Segundos s como mucho."
    Write-Dicho 'Con carga se ensenan ciclos (los ms cuentan la espera del turno). Solo valen al lado de otra corrida con la misma carga, y no dicen como responde la ventana: eso es ventana.ps1 -Carga.'
}

$yo = Get-Process -Id $PID
$suyos = [Collections.Generic.List[Diagnostics.Process]]::new()
$faltan = [Collections.Generic.List[string]]::new()
$fallo = $false
$lleno = $null
$empieza = [Diagnostics.Stopwatch]::StartNew()
try {
    if ($Carga) {
        $lleno = Start-Medidor $medidores[0].Exe carga @{ RW_CARGA = $Carga; RW_SEGUNDOS = $Segundos }
        $suyos.Add($lleno)
        Start-Sleep -Milliseconds 1000
    }
    foreach ($p in $pedidas) {
        foreach ($vuelta in 1..$Vueltas) {
            # Antes, ahora; ahora, antes: lo que vaya cambiando en la PC toca a los dos.
            $orden = @($medidores)
            if ($vuelta % 2 -eq 0) { [array]::Reverse($orden) }
            foreach ($m in $orden) {
                if ($p -in $faltan) { continue }
                if ($lleno -and $lleno.HasExited) { $faltan.Add($p); continue }
                $con = @{ RW_PARTE = $p; RW_VECES = $Veces; RW_SALE = $base; RW_QUIEN = "$($m.Quien);$vuelta" }
                if ($Carga) { $con.RW_CICLOS = 1 }
                $medido = Start-Medidor $m.Exe paginas $con
                $suyos.Add($medido)
                $texto = $medido.StandardOutput.ReadToEndAsync()
                $error1 = $medido.StandardError.ReadToEndAsync()
                $de = [Medir.Reloj]::Leer()
                $gasto = (Get-Gasto $yo)
                $cargado = if ($lleno) { Get-Gasto $lleno } else { 0 }
                $t = [Diagnostics.Stopwatch]::StartNew()
                $propio = 0
                $sinCarga = $false
                while (-not $medido.WaitForExit(200)) {
                    $propio = Get-Gasto $medido
                    if ($lleno -and $lleno.HasExited) { $sinCarga = $true; $medido.Kill(); break }
                    if ($t.Elapsed.TotalSeconds -gt 240) { $medido.Kill(); throw "La parte $p no termina." }
                }
                $a = [Medir.Reloj]::Leer()
                $medido.WaitForExit()
                if ($sinCarga) {
                    # A medias no vale: se guarda solo al terminar la parte.
                    $faltan.Add($p)
                    continue
                }
                try { $propio = $medido.TotalProcessorTime.Ticks } catch { }
                $deCarga = if ($lleno) { (Get-Gasto $lleno) - $cargado } else { 0 }
                $durante = Get-Uso $de $a ($propio + (Get-Gasto $yo) - $gasto + $deCarga)
                $conCarga = if ($lleno) { ", mas la carga: $([math]::Round(100.0 * $deCarga / ($a[1] - $de[1]), 1)) %" } else { '' }
                Write-Dicho ''
                Write-Dicho "== $p$(if ($comparan -or $Vueltas -gt 1) { ", $($m.Quien), vuelta $vuelta" }), $([math]::Round($t.Elapsed.TotalSeconds, 1)) s. Procesador en uso por los demas: $durante %$conCarga"
                foreach ($linea in ($texto.Result -split "`r?`n")) {
                    if ($linea.Trim() -and $linea -notmatch '^(running \d|test |ok$|FAILED$|failures:)') { Write-Dicho $linea }
                    elseif ($linea -match '^test \S+ \.\.\. (RustWaves.*)$') { Write-Dicho $Matches[1] }
                }
                if ($medido.ExitCode -ne 0) {
                    $fallo = $true
                    Write-Dicho "FALLO la parte ${p}: $(($error1.Result -split "`r?`n" | Where-Object { $_.Trim() } | Select-Object -First 6) -join ' | ')"
                }
            }
        }
    }
}
finally {
    foreach ($s in $suyos) { try { if (-not $s.HasExited) { $s.Kill() } } catch { } }
}

$filas = @(Import-Csv -LiteralPath "$base-resumen.csv" -Delimiter ';')
$num = { param($t) [double]::Parse($t, [Globalization.CultureInfo]::InvariantCulture) }
if ($filas -and -not $comparan) {
    $en, $unidad, $entre = if ($Carga) { 'kc', 'Mciclos', 1000 } else { 'ms', 'ms', 1 }
    $cuesta = { param($f) ((& $num $f."cambia_${en}_95") + (& $num $f."triangulos_${en}_95")) / $entre }
    Write-Dicho ''
    Write-Dicho "Lo mas caro al moverse algo (armar + triangulos, 95 %, en $unidad):"
    foreach ($f in $filas | Sort-Object { & $cuesta $_ } -Descending | Select-Object -First 12) {
        Write-Dicho ('  {0,-12}{1,-28}{2,-15}{3,7:n2}  textos nuevos por cuadro: {4}' -f $f.parte, $f.pagina, $f.que_cambia, (& $cuesta $f), $f.nuevos_cambia)
    }
    if ($filas.que_cambia -contains 'rueda a fondo') { Write-Dicho '"rueda a fondo" es un caso extremo, 180 muescas por segundo; "rueda normal", una mano a 7,5.' }
    Write-Dicho 'Las que se redibujan solas sin que nada cambie (cuadros por segundo, y quien los pide):'
    $inquietas = $filas | Where-Object { (& $num $_.cuadros_por_segundo_quieta) -gt 0 } | Sort-Object { & $num $_.cuadros_por_segundo_quieta } -Descending
    foreach ($f in $inquietas) { Write-Dicho ('  {0,-12}{1,-28}{2,6}  {3}' -f $f.parte, $f.pagina, $f.cuadros_por_segundo_quieta, $f.quien_los_pide) }
}
if ($filas -and $comparan) {
    $cuentas = 'nuevos_primera', 'nuevos_siguiente', 'nuevos_cambia', 'vertices', 'cuadros_por_segundo_quieta'
    $cotejo = [Collections.Generic.List[object]]::new()
    $otras = [Collections.Generic.List[string]]::new()
    $enteras = 0
    foreach ($g in $filas | Group-Object parte, pagina) {
        $deAntes = @($g.Group | Where-Object medidor -EQ 'antes')
        $deAhora = @($g.Group | Where-Object medidor -EQ 'ahora')
        # Las que se quedaron a medias no se comparan.
        if ($deAntes.Count -ne $Vueltas -or $deAhora.Count -ne $Vueltas) { continue }
        $enteras++
        foreach ($que in $fases + 'dibujan') {
            foreach ($n in 'mitad', '95') {
                $vA, $vB, $msA, $msB = foreach ($par in @($deAntes, 'kc'), @($deAhora, 'kc'), @($deAntes, 'ms'), @($deAhora, 'ms')) {
                    , @($par[0] | ForEach-Object { $_."${que}_$($par[1])_$n" } | Where-Object { $_ } | ForEach-Object { & $num $_ })
                }
                if ($vA.Count -ne $Vueltas -or $vB.Count -ne $Vueltas) { continue }
                $x, $y = ($vA | Measure-Object -Average -Maximum -Minimum), ($vB | Measure-Object -Average -Maximum -Minimum)
                $baila = [math]::Max($x.Maximum - $x.Minimum, $y.Maximum - $y.Minimum)
                $va = $y.Average - $x.Average
                $cotejo.Add([pscustomobject]@{
                        parte = $deAntes[0].parte; pagina = $deAntes[0].pagina; fase = $que; cifra = $n
                        antes_kc = $x.Average; ahora_kc = $y.Average; cambia_pct = 100 * $va / $x.Average; baila_kc = $baila
                        antes_ms = ($msA | Measure-Object -Average).Average; ahora_ms = ($msB | Measure-Object -Average).Average
                        # Mas que el doble de lo que baila uno consigo mismo, un 5 % y 25 mil ciclos (0,01 ms).
                        cuenta = [math]::Abs($va) -gt 2 * $baila -and [math]::Abs($va) -ge 25 -and [math]::Abs($va) -ge 0.05 * $x.Average
                        baila_pct = 100 * $baila / [math]::Min($x.Average, $y.Average)
                    })
            }
        }
        foreach ($k in $cuentas) {
            # La onda da a veces unos vertices mas en el mismo programa: solo si nunca coinciden.
            $x, $y = @($deAntes.$k | Select-Object -Unique), @($deAhora.$k | Select-Object -Unique)
            if (-not ($x | Where-Object { $_ -in $y })) { $otras.Add(('  {0,-12}{1,-28}{2,-28}{3} -> {4}' -f $deAntes[0].parte, $deAntes[0].pagina, $k, ($x -join '/'), ($y -join '/'))) }
        }
    }
    # Con dos vueltas, una pagina puede salir igual las dos por casualidad: ademas tiene que pasar de
    # lo que bailan casi todas (el 95 %) en esa misma cifra.
    foreach ($g in $cotejo | Group-Object fase, cifra) {
        $bailan = @($g.Group.baila_pct | Sort-Object)
        $tope = $bailan[[math]::Ceiling(0.95 * $bailan.Count) - 1]
        foreach ($f in $g.Group) { $f.cuenta = $f.cuenta -and [math]::Abs($f.cambia_pct) -gt $tope }
    }
    $cotejo | Export-Csv -LiteralPath "$base-cotejo.csv" -Delimiter ';' -Encoding utf8
    Write-Dicho ''
    Write-Dicho "COMPARACION: $enteras paginas, por ciclos; los ms, de referencia. Media de $Vueltas vuelta(s) de cada uno."
    if ($Vueltas -lt 2) { Write-Dicho 'OJO: con una sola vuelta no se sabe cuanto baila cada uno consigo mismo. Lo de abajo no vale.' }
    Write-Dicho 'Suma de todas las paginas, la mitad de las veces:'
    foreach ($que in $fases) {
        $suyas = @($cotejo | Where-Object { $_.fase -eq $que -and $_.cifra -eq 'mitad' })
        if (-not $suyas) { continue }
        $s = @{}
        foreach ($k in 'antes_kc', 'ahora_kc', 'antes_ms', 'ahora_ms') { $s[$k] = ($suyas | Measure-Object $k -Sum).Sum }
        Write-Dicho ('  {0,-12}{1,9:n2} -> {2,9:n2} Mciclos ({3:+0.0;-0.0;0.0} %)   {4,8:n2} -> {5,8:n2} ms' -f $que, ($s.antes_kc / 1000), ($s.ahora_kc / 1000), (100 * ($s.ahora_kc / $s.antes_kc - 1)), $s.antes_ms, $s.ahora_ms)
    }
    $valen = @($cotejo | Where-Object { $_.cuenta -and $_.cifra -eq 'mitad' } | Sort-Object { [math]::Abs($_.ahora_kc - $_.antes_kc) } -Descending)
    Write-Dicho "Cambian mas de lo que baila cada uno consigo mismo: $($valen.Count) de $(@($cotejo | Where-Object cifra -EQ 'mitad').Count) (la mitad de las veces; el 95 % va en el CSV)"
    foreach ($f in $valen | Select-Object -First 20) {
        Write-Dicho ('  {0,-12}{1,-28}{2,-11}{3,8:n3} -> {4,8:n3} Mciclos ({5:+0;-0} %)   {6,7:n3} -> {7,7:n3} ms' -f $f.parte, $f.pagina, $f.fase, ($f.antes_kc / 1000), ($f.ahora_kc / 1000), $f.cambia_pct, $f.antes_ms, $f.ahora_ms)
    }
    Write-Dicho "Cuentas que cambian, que no dependen de la carga: $($otras.Count)"
    foreach ($o in $otras) { Write-Dicho $o }
    Write-Dicho "Todo el cotejo: $base-cotejo.csv"
}
if ($faltan.Count) { Write-Dicho "La carga se acabo antes. Falta medir: -Parte $($faltan -join ','). Si sola tampoco cabe, con menos -Veces." }
$tras = Get-Compilando
if ($tras) { Write-Dicho "OJO: al acabar alguien compilaba ($($tras -join ', ')); estas cifras no sirven para comparar." }
Write-Dicho "Tardo $([math]::Round($empieza.Elapsed.TotalSeconds)) s. Informe: $informe. Tambien $base-resumen.csv y $base-crudo.csv"
exit [int]$fallo
