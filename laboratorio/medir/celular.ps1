#requires -Version 7
# Mide la app del celular: abrir, cuadros, memoria, procesador y despertares.
#
# En el emulador, con una PC de mentira y datos inventados (antes: celular-armar.ps1):
#   .\laboratorio\medir\celular.ps1 -Parte Abrir -Simular
#   .\laboratorio\medir\celular.ps1 -Parte Abrir -Dejar      # deja el emulador abierto
#   .\laboratorio\medir\celular.ps1 -Parte Hojas -Dejar      # lo aprovecha
#   .\laboratorio\medir\celular.ps1 -Apagar                  # lo cierra
#
# En un celular por cable, la app tal como esta instalada y con su propia PC:
#   .\laboratorio\medir\celular.ps1 -Serie <id> -Parte Abrir
# No instala nada sin -Instalar, que pone al lado la de medir (pe.rustwaves.medir); como ahi no
# tiene PC, solo sirve para Abrir. Nunca cambia ajustes del celular ni de la app, y no enciende
# el microfono sin -Hablar. Si la app se esta usando, no empieza. Abrir en frio la cierra antes.
#
# Partes, cada una de cerca de un minuto (mas unos 30 s de preparar en el emulador):
#   Abrir    en frio, tibia y caliente (am start -W) y hasta conectar con la PC
#   Portada  cuadros con la portada quieta, con musica en la PC y hablando
#   Hojas    cuadros al abrir y cerrar cada hoja
#   Listas   cuadros al bajar y subir por los ajustes, las letras y la ayuda (las que no quepan)
#   Archivo  cuadros y velocidad mientras pasa un archivo de la PC al celular
#   Reposo   memoria, procesador y despertares: quieta, hablando y fuera de la vista
# -Repeticiones cambia cuantas veces (por omision, 10 de cada gesto). -Solo 'ajustes|tu PC'
# deja solo eso: hojas en Hojas y Listas, clases en Abrir ('en frio') y ratos en Portada y
# Reposo ('hablando'). Con todas las hojas, Hojas pasa de los 4 minutos: van de dos en dos.
#
# Dos versiones, para comparar: -Apk vieja.apk,nueva.apk las alterna (A B B A) en el mismo
# celular, reparte las repeticiones y acaba con A contra B. Tarda unas cuatro veces mas.
#
# -Gpu host dibuja con la tarjeta de la PC. Sin el, el emulador dibuja con el procesador: el
# total de cada cuadro sale unas 4 veces mayor y tapa lo que tarda la app.
#
# -Carga N: N hilos que solo calculan DENTRO del celular, en prioridad normal. Cada uno
# lleva su propio plazo (-CargaSegundos, 60 como mucho) y muere solo aunque esto se corte.
# Para llegar al 100 %, tantos como procesadores tenga. Solo cuenta lo que empezo y acabo con
# todos calculando; como en 60 s no cabe una parte entera, se pide por trozos con -Solo.
#
# Deja en -Salida lo crudo (.csv) y resumen.txt.
param(
    [string]$Serie = 'emulator-5570',
    [ValidateSet('Abrir', 'Portada', 'Hojas', 'Listas', 'Archivo', 'Reposo')][string[]]$Parte,
    [string]$App,
    [string[]]$Apk,
    [switch]$Instalar,
    [switch]$Hablar,
    [ValidateRange(0, 16)][int]$Carga = 0,
    [ValidateRange(1, 60)][int]$CargaSegundos = 60,
    [ValidateRange(0, 50)][int]$Repeticiones = 0,
    [string]$Solo = '.',
    [ValidateRange(1, 1000)][int]$Megas = 100,
    [string]$Gpu,
    [switch]$Dejar,
    [switch]$Apagar,
    [string]$Carpeta = 'D:\RustWaves-tmp\2026-12-28-coordinador-medir-071\celular',
    [string]$Salida,
    [switch]$Simular)
$ErrorActionPreference = 'Stop'
[Threading.Thread]::CurrentThread.CurrentCulture = [Globalization.CultureInfo]::InvariantCulture
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$raiz = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk'
$adb = Join-Path $sdk 'platform-tools\adb.exe'
$avd = 'Medium_Phone_API_37.0'
$puertoPc = 47900
$deMentira = $Serie -match '^emulator-(\d+)$'
if ($deMentira) { $puertoEmulador = $Matches[1] }
# Los que nunca se miden desde aqui, uno por linea; el archivo no va a git.
$prohibidos = @('localhost:6520') + @(Get-Content -LiteralPath (Join-Path $PSScriptRoot '..\..\.entorno\celulares-vedados.txt') -ErrorAction SilentlyContinue)
if ($Serie -in $prohibidos) { throw "$Serie no se toca" }
if (-not $App) { $App = ($deMentira -or $Instalar) ? 'pe.rustwaves.medir' : 'pe.rustwaves' }
$componente = "$App/pe.rustwaves.Pantalla"

function Get-Emulador {
    Get-CimInstance Win32_Process -Filter "Name like 'qemu-system%'" |
        Where-Object { $_.CommandLine -match "-port $puertoEmulador\b" -and $_.CommandLine -match '-read-only' }
}
function Close-Emulador {
    if (-not (Get-Emulador)) { return }
    & $adb -s $Serie emu kill 2>$null | Out-Null
    $hasta = (Get-Date).AddSeconds(30)
    while ((Get-Emulador) -and (Get-Date) -lt $hasta) { Start-Sleep -Milliseconds 500 }
    # Queda unos 20 s un `emulator -kill ... -sleep 20`: es suyo y se va solo.
    if (Get-Emulador) { "Ojo: el emulador $Serie no se cerro" } else { "Emulador $Serie cerrado" }
}
if ($Apagar) {
    if (-not $deMentira) { throw '-Apagar es solo para el emulador' }
    if ($Simular) { "Cerraria el emulador $Serie si lo abrio este guion"; exit 0 }
    Close-Emulador
    exit 0
}
if (-not $Parte) { throw 'falta -Parte: Abrir, Portada, Hojas, Listas, Archivo o Reposo' }
if (-not $Apk -and ($deMentira -or $Instalar)) {
    $Apk = Get-ChildItem -LiteralPath $Carpeta -Filter 'rustwaves-medir-*.apk' -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime | Select-Object -Last 1 -ExpandProperty FullName
}
if ($Apk) {
    # Con `pwsh -File`, los dos llegan pegados.
    $Apk = @($Apk -split ',')
    if ($Apk.Count -gt 2) { throw '-Apk admite una o dos' }
    if (-not $deMentira -and -not $Instalar) { throw '-Apk en un celular por cable pide -Instalar' }
    foreach ($a in $Apk) { if (-not (Test-Path -LiteralPath $a)) { throw "falta $a" } }
}
$nombre = "$(Get-Date -Format 'HHmmss')-$($Parte -join '-')$($Carga ? "-carga$Carga" : '')"
if (-not $Salida) { $Salida = Join-Path $Carpeta "medidas\$nombre" }
if ($Simular) {
    if ($deMentira) { "Usaria el emulador $Serie; si no esta, lo abriria (avd $avd, solo lectura, sin ventana ni sonido)$($Dejar ? ' y lo dejaria abierto' : ' y lo cerraria')" }
    if ($deMentira -or $Instalar) { "Instalaria $($Apk ? ($Apk -join ' y, alternando, ') : 'la app de medir (falta: celular-armar.ps1)')" }
    "Mediria $($Parte -join ', ') de $App en $Serie$($Carga ? " con $Carga hilos de carga dentro, $CargaSegundos s como mucho cada vez" : ', sin carga')"
    "Dejaria las cifras en $Salida"
    exit 0
}

# --- Hablarle al celular. ---

function Invoke-Shell([string]$orden) {
    $dicho = & $adb -s $Serie shell ($orden -replace "`r", '') 2>&1
    $dicho | ForEach-Object { "$_".TrimEnd("`r") }
}
function Get-Numero([string[]]$lineas, [string]$patron) {
    foreach ($l in $lineas) { if ($l -match $patron) { return [double]$Matches[1] } }
    $null
}

# --- La PC de mentira. ---

$script:pc = $null
$script:leyendo = $null
# Si el celular esta conectado con ella ahora.
$script:unida = $false
function Read-Linea {
    $linea = $script:leyendo.Result
    if ($null -eq $linea) { throw 'la PC de prueba se cerro' }
    $script:leyendo = $script:pc.StandardOutput.ReadLineAsync()
    if ($linea -match '^(conectado|cortado);') { $script:unida = $Matches[1] -eq 'conectado' }
    $linea
}
function Open-Pc {
    $programa = Join-Path $Carpeta 'pc-de-prueba.exe'
    if (-not (Test-Path -LiteralPath $programa)) { throw "falta ${programa}: .\laboratorio\medir\celular-armar.ps1" }
    $script:datosPc = Join-Path $Carpeta "pc-$PID"
    $como = [Diagnostics.ProcessStartInfo]::new($programa)
    foreach ($a in $script:datosPc, $puertoPc, '10.0.2.2') { $como.ArgumentList.Add("$a") }
    $como.RedirectStandardInput = $como.RedirectStandardOutput = $true
    $como.CreateNoWindow = $true
    $script:pc = [Diagnostics.Process]::Start($como)
    $script:leyendo = $script:pc.StandardOutput.ReadLineAsync()
    if (-not (Wait-Pc '^lista$' 5)) { throw 'la PC de prueba no arranco (el puerto 47900 puede estar en uso)' }
}
# Espera una linea de la PC cuyo primer campo (y, si se da, sus datos) case; $null si no llega.
function Wait-Pc([string]$que, [double]$segundos, [string]$datos = '') {
    $hasta = [DateTime]::UtcNow.AddSeconds($segundos)
    while ([DateTime]::UtcNow -lt $hasta) {
        if (-not $script:leyendo.Wait(50)) { continue }
        $c = (Read-Linea) -split ';', 3
        if ($c[0] -match $que -and $c[2] -match $datos) { return [pscustomobject]@{ Que = $c[0]; Ms = [long]$c[1]; Datos = $c[2] } }
    }
}
function Clear-Pc { while ($script:pc -and $script:leyendo.Wait(0)) { [void](Read-Linea) } }
# Lo que se espera a que conecte: con el celular lleno puede tardar mucho mas que en calma.
$esperaConexion = 20
# Que paso con la conexion al abrir la app. Si ya estaba unida y no se corta, no hay nada que esperar.
function Wait-Conexion([bool]$unida) {
    $reloj = [Diagnostics.Stopwatch]::StartNew()
    while ($reloj.Elapsed.TotalSeconds -lt $esperaConexion) {
        $c = Wait-Pc '^(conectado|cortado)$' 0.5
        if ($c.Que -eq 'conectado') { return [pscustomobject]@{ Como = 'conecto'; Ms = $c.Ms } }
        if ($c.Que -eq 'cortado') { $unida = $false }
        if ($unida -and $reloj.Elapsed.TotalSeconds -gt 3) { return [pscustomobject]@{ Como = 'no se corto'; Ms = $null } }
    }
    [pscustomobject]@{ Como = 'no conecto'; Ms = $null }
}
function Send-Pc([string]$orden) { $script:pc.StandardInput.WriteLine($orden); $script:pc.StandardInput.Flush() }

# --- Cuanto procesador hay en uso. ---

Add-Type -Namespace Medir -Name Sistema -MemberDefinition '[DllImport("kernel32.dll")] public static extern bool GetSystemTimes(out long libre, out long nucleo, out long usuario);'
function Get-UsoPc {
    $libre = $nucleo = $usuario = 0L
    [void][Medir.Sistema]::GetSystemTimes([ref]$libre, [ref]$nucleo, [ref]$usuario)
    $emulador = 0L
    if ($script:idEmulador) { $emulador = (Get-Process -Id $script:idEmulador -ErrorAction SilentlyContinue).TotalProcessorTime.Ticks }
    $mio = (Get-Process -Id $PID).TotalProcessorTime.Ticks
    if ($script:pc -and -not $script:pc.HasExited) { $script:pc.Refresh(); $mio += $script:pc.TotalProcessorTime.Ticks }
    [pscustomobject]@{ Todo = $nucleo + $usuario; Usado = $nucleo + $usuario - $libre; Emulador = $emulador; Mio = $mio }
}
# En tanto por ciento de todo el equipo: lo de los demas y lo del emulador.
function Compare-UsoPc($a, $b) {
    $todo = [math]::Max(1.0,$b.Todo - $a.Todo)
    $suyo = 100 * ($b.Emulador - $a.Emulador) / $todo
    [pscustomobject]@{ Otros = [math]::Max(0.0,100 * ($b.Usado - $a.Usado - ($b.Mio - $a.Mio)) / $todo - $suyo); Emulador = $suyo }
}
function Test-Compila { (Test-Path 'D:\RustWaves-tmp\compila.turno') -or [bool](Get-Process -Name cargo, rustc -ErrorAction SilentlyContinue) }

# Lo que lleva gastado el celular entero, la app y cada uno de sus hilos.
$fotoCelular = 'echo "#cpu"; head -1 /proc/stat; cat /proc/uptime; '
$foto = 'P=$(pidof ' + $App + '); ' + $fotoCelular + 'echo "#proceso"; ' +
    '[ -n "$P" ] && { cat /proc/$P/stat; echo "#hilos"; cat /proc/$P/task/*/stat; echo "#estados"; cat /proc/$P/task/*/status; } 2>/dev/null; echo "#fin"'
# La del celular y su carga, sin la app: es la que se saca entre medida y medida.
$fotoCarga = $fotoCelular + 'echo "#carga"; for p in $(pgrep -f "[r]wmedircarga"); do cat /proc/$p/stat; done 2>/dev/null; echo "#fin"'
function Read-Foto([string[]]$lineas) {
    # Calculan: los hilos de la carga que siguen vivos.
    $f = @{ Usado = 0.0; Todo = 0.0; App = 0.0; Carga = 0.0; Calculan = 0; Hilos = @{}; Despiertos = @{}; Nombres = @{}; Hora = 0.0; Vive = $false }
    $en = ''; $id = ''
    foreach ($l in $lineas) {
        if ($l -match '^#(\w+)$') { $en = $Matches[1]; continue }
        if ($en -eq 'cpu') {
            if ($l -match '^cpu\s+(.+)') {
                # usuario, bajo, sistema, libre, disco, interrupciones (2) y robado; lo de invitados ya va dentro.
                $n = @($Matches[1] -split '\s+' | Select-Object -First 8 | ForEach-Object { [double]$_ })
                $f.Todo = ($n | Measure-Object -Sum).Sum
                $f.Usado = $f.Todo - $n[3] - $n[4]
            }
            elseif ($l -match '^([\d.]+) ') { $f.Hora = [double]$Matches[1] }
        }
        elseif ($en -in 'proceso', 'hilos', 'carga' -and $l -match '^(\d+) \((.*)\) \S (.+)$') {
            $quien = $Matches[1]; $como = $Matches[2]
            $c = $Matches[3] -split ' '
            $gasto = [double]$c[10] + [double]$c[11]
            switch ($en) {
                'proceso' { $f.App = $gasto; $f.Vive = $true }
                'hilos' { $f.Hilos[$quien] = $gasto; $f.Nombres[$quien] = $como }
                # Cada hilo es un `sh`; el otro proceso que sale es el `timeout` que lo vigila.
                'carga' { $f.Carga += $gasto; $f.Calculan += [int]($como -eq 'sh') }
            }
        }
        elseif ($en -eq 'estados') {
            if ($l -match '^Pid:\s+(\d+)') { $id = $Matches[1] }
            elseif ($l -match '^voluntary_ctxt_switches:\s+(\d+)') { $f.Despiertos[$id] = [double]$Matches[1] }
        }
    }
    [pscustomobject]$f
}
function Get-Foto { Read-Foto (Invoke-Shell $foto) }

# --- La carga dentro del celular. ---

$script:cargaHasta = [DateTime]::MaxValue
# La primera y la ultima foto con todos los hilos calculando: solo de ese tramo se dice el uso.
$script:cargaA = $script:cargaB = $null
function Get-FotoCarga { [pscustomobject]@{ Pc = Get-UsoPc; Cel = Read-Foto (Invoke-Shell $fotoCarga) } }
function Start-Carga {
    if (-not $Carga) { return }
    # Desde antes de lanzarla: asi el plazo de aqui vence siempre antes que el del celular.
    $script:cargaHasta = [DateTime]::UtcNow.AddSeconds($CargaSegundos)
    # El nombre va dentro de la orden para poder encontrarla. `timeout` la mata desde el propio celular.
    [void](Invoke-Shell "i=0; while [ `$i -lt $Carga ]; do timeout -s KILL $CargaSegundos sh -c ': rwmedircarga; while :; do :; done' >/dev/null 2>&1 </dev/null & i=`$((i+1)); done")
    Start-Sleep -Milliseconds 500
    $script:cargaA = Get-FotoCarga
    if ($script:cargaA.Cel.Calculan -lt $Carga) { throw "la carga no arranco: calculan $($script:cargaA.Cel.Calculan) de $Carga hilos" }
}
function Stop-Carga {
    if (-not $Carga) { return }
    [void](Invoke-Shell 'pkill -KILL -f "[r]wmedircarga"')
    $script:cargaHasta = [DateTime]::MaxValue
}
# Si a la carga le quedan esos segundos, para no empezar lo que casi seguro no acaba con ella.
function Test-Alcanza([double]$segundos) {
    if ([DateTime]::UtcNow.AddSeconds($segundos) -lt $script:cargaHasta) { return $true }
    Write-Dicho '  (se acaba la carga: lo que falta no se mide)'
    $false
}
# Al terminar cada medida: si la carga seguia entera. Si no, esa medida no cuenta y se dice,
# porque las que no llegan son justo las mas lentas.
function Confirm-Carga([string]$que) {
    if (-not $Carga) { return $true }
    $ahora = Get-FotoCarga
    if ([DateTime]::UtcNow -lt $script:cargaHasta -and $ahora.Cel.Calculan -ge $Carga) { $script:cargaB = $ahora; return $true }
    Write-Dicho "  (la carga se acabo a mitad de '$que': esa no cuenta, y pudo ser de las lentas)"
    $false
}

# --- Cifras. ---

$lineas = [Collections.Generic.List[string]]::new()
function Write-Dicho([string]$que) { $lineas.Add($que); Write-Host $que }
function Get-En([double[]]$ordenados, [int]$p) {
    $ordenados[[math]::Max(0, [math]::Ceiling($ordenados.Count * $p / 100) - 1)]
}
function Write-Cifras([string]$que, [double[]]$cuales, [string]$unidad = 'ms', [switch]$Menos, [string]$cuentan = 'veces') {
    if (-not $cuales.Count) { return Write-Dicho ('  {0,-34} sin ninguna medida' -f $que) }
    # Con -Menos, lo peor es lo mas chico.
    $o = @($cuales | Sort-Object -Descending:$Menos)
    Write-Dicho ('  {0,-34} mitad {1,7:0.0}  95 % {2,7:0.0}  peor {3,7:0.0} {4}  ({5} {6})' -f $que, (Get-En $o 50), (Get-En $o 95), $o[-1], $unidad, $o.Count, $cuentan)
}
# Que app se mide ahora ('A' o 'B' si son dos), en que turno, y cuantos turnos llevaba ya.
$script:cual = ''; $script:turno = 1; $script:vuelta = 0
# Las veces que tocan ahora; con dos versiones, la mitad en cada turno y numeradas de corrido.
function Get-Veces([int]$porOmision) {
    $n = $Repeticiones ? $Repeticiones : $porOmision
    if ($Apk.Count -lt 2) { return 1..$n }
    $cada = [int][math]::Ceiling($n / 2)
    ($script:vuelta * $cada + 1)..(($script:vuelta + 1) * $cada)
}
function Add-Fila($lista, $campos) {
    $fila = [ordered]@{ apk = $script:cual; turno = $script:turno; carga = $Carga }
    foreach ($k in $campos.Keys) { $fila[$k] = $campos[$k] }
    $lista.Add([pscustomobject]$fila)
}
filter Select-Mias { if ($_.apk -eq $script:cual) { $_ } }

$cuadros = [Collections.Generic.List[object]]::new()
$gestos = [Collections.Generic.List[object]]::new()
# Los cuadros que Android anoto; con varias lecturas del mismo rato, cada uno una vez.
function Read-Cuadros([string[]]$lineas, [string]$gesto, [int]$vez) {
    $dentro = $false; $sitio = $null; $vistos = @{}
    foreach ($l in $lineas) {
        if ($l -eq '---PROFILEDATA---') { $dentro = -not $dentro; $sitio = $null; continue }
        if (-not $dentro) { continue }
        $c = $l -split ','
        if ($null -eq $sitio) { $sitio = @{}; for ($i = 0; $i -lt $c.Count; $i++) { if ($c[$i]) { $sitio[$c[$i]] = $i } }; continue }
        $pedido = [long]$c[$sitio.IntendedVsync]
        $fin = [long]$c[$sitio.FrameCompleted]
        if ($pedido -le 0 -or $fin -le $pedido -or $vistos.ContainsKey($pedido)) { continue }
        $vistos[$pedido] = $true
        # Android 11 y anteriores no dicen el plazo: un cuadro de 60 Hz.
        $plazo = if ($sitio.ContainsKey('FrameDeadline')) { [long]$c[$sitio.FrameDeadline] } else { $pedido + 16666667 }
        [pscustomobject]@{
            apk = $script:cual; turno = $script:turno; gesto = $gesto; vez = $vez; carga = $Carga; vale = $true; marca = [int]$c[$sitio.Flags]; pedido_ns = $pedido
            total_ms = [math]::Round(($fin - $pedido) / 1e6, 2)
            espera_ms = [math]::Round(([long]$c[$sitio.HandleInputStart] - $pedido) / 1e6, 2)
            hilo_ms = [math]::Round(([long]$c[$sitio.SyncQueued] - [long]$c[$sitio.HandleInputStart]) / 1e6, 2)
            dibujo_ms = [math]::Round(($fin - [long]$c[$sitio.SyncQueued]) / 1e6, 2)
            tarde = [int]($fin -gt $plazo); fin_ns = $fin
        }
    }
}
# El mayor rato entre un cuadro terminado y el siguiente.
function Get-Hueco([object[]]$suyos) {
    $o = @($suyos | Sort-Object fin_ns); $mayor = 0.0
    for ($i = 1; $i -lt $o.Count; $i++) { $mayor = [math]::Max($mayor, ($o[$i].fin_ns - $o[$i - 1].fin_ns) / 1e6) }
    $mayor
}
# Un rato seguido: aqui lo que se repite es el cuadro.
function Write-Rato([string]$gesto, [object[]]$suyos) {
    if (-not $suyos) { return Write-Dicho ('  {0,-34} ningun cuadro (no se redibuja)' -f $gesto) }
    Write-Cifras $gesto $suyos.total_ms -cuentan 'cuadros'
    $tarde = ($suyos | Measure-Object tarde -Sum).Sum
    $hilo = @($suyos.hilo_ms | Sort-Object)
    $m = $suyos.pedido_ns | Measure-Object -Minimum -Maximum
    $s = ($m.Maximum - $m.Minimum) / 1e9
    Write-Dicho ('  {0,-34} tarde {1} de {2} ({3:0} %); hilo de la pantalla: mitad {4:0.0}, 95 % {5:0.0}; mayor rato sin cuadro nuevo: {6:0} ms{7}' -f '', $tarde, $suyos.Count,
        (100 * $tarde / $suyos.Count), (Get-En $hilo 50), (Get-En $hilo 95), (Get-Hueco $suyos), ($s -gt 1 ? ('; {0:0.0} cuadros por segundo' -f ($suyos.Count / $s)) : ''))
}
# Un gesto que se repite: de cada vez, su peor cuadro. Mezclar los cuadros de todas premia a la
# version que dibuja mas, porque los faciles de la animacion tapan los dificiles de abrir.
function Write-Gesto([string]$gesto) {
    $suyos = @($gestos | Select-Mias | Where-Object { $_.gesto -eq $gesto -and $_.vale })
    $con = @($suyos | Where-Object cuadros)
    Write-Cifras "${gesto}: peor cuadro" $con.cuadro_peor_ms -cuentan 'gestos'
    if ($con) {
        Write-Cifras '  mayor rato sin cuadro nuevo' $con.rato_sin_cuadro_ms -cuentan 'gestos'
        Write-Cifras '  peor del hilo de la pantalla' $con.hilo_peor_ms -cuentan 'gestos'
        $m = $con | Measure-Object cuadros, tarde -Sum
        Write-Dicho ('    {0} cuadros por gesto (mitad); tarde {1} de {2} ({3:0} %)' -f (Get-En @($con.cuadros | Sort-Object) 50), $m[1].Sum, $m[0].Sum, (100 * $m[1].Sum / $m[0].Sum))
    }
    if ($con.Count -lt $suyos.Count) { Write-Dicho "    Ojo: $($suyos.Count - $con.Count) gestos sin ningun cuadro, fuera de las cifras" }
    if ($con.Count -lt 10) { Write-Dicho '    Menos de 10 gestos: no basta para comparar versiones.' }
}
# Con la app delante o nada: un toque a ciegas caeria en otra.
$soloDelante = "dumpsys window displays | grep -q 'mCurrentFocus=.*$App/' || { echo '#fuera'; exit; }; "
# Hace algo en el celular y recoge sus cuadros. Todo en una sola orden: `adb` no estorba a mitad.
function Measure-Gesto([string]$gesto, [int]$vez, [string]$orden, [double]$cola = 0.9) {
    $dicho = @(Invoke-Shell "$($soloDelante)dumpsys gfxinfo $App reset >/dev/null; $orden; sleep $cola; dumpsys gfxinfo $App framestats")
    if ($dicho[0] -eq '#fuera') { throw "la app dejo de estar delante antes de '$gesto': no se toca nada mas" }
    $suyos = @(Read-Cuadros $dicho $gesto $vez)
    $todos = Get-Numero $dicho '^Total frames rendered: (\d+)'
    # Android guarda los ultimos 120: si hubo mas, faltan los primeros.
    if ($todos -gt 120) { $script:sinLeer += $todos - $suyos.Count }
    $vale = Confirm-Carga "$gesto, vez $vez"
    foreach ($c in $suyos) { $c.vale = $vale; $cuadros.Add($c) }
    $peores = $suyos | Measure-Object total_ms, hilo_ms -Maximum
    Add-Fila $gestos ([ordered]@{
            gesto = $gesto; vez = $vez; vale = $vale; cuadros = $suyos.Count; tarde = [int]($suyos | Measure-Object tarde -Sum).Sum
            cuadro_peor_ms = $peores ? $peores[0].Maximum : $null; hilo_peor_ms = $peores ? $peores[1].Maximum : $null; rato_sin_cuadro_ms = $suyos ? (Get-Hueco $suyos) : $null
        })
}
# Un rato seguido, leyendo antes de que Android olvide los cuadros (120 a 60 por segundo son 2 s).
# Por reloj y no por vueltas: con el celular lleno, cada lectura tarda mas. Va aparte, para poder
# hacer otra cosa mientras.
$script:rato = $null
function Start-Rato([int]$segundos) {
    $orden = "dumpsys gfxinfo $App reset >/dev/null; read u r </proc/uptime; fin=`$((`${u%.*}+$segundos)); " +
        "while :; do sleep 1.5; dumpsys gfxinfo $App framestats | sed -n '/^Total frames/p;/PROFILEDATA/,/PROFILEDATA/p'; read u r </proc/uptime; [ `${u%.*} -ge `$fin ] && break; done"
    $como = [Diagnostics.ProcessStartInfo]::new($adb)
    foreach ($a in '-s', $Serie, 'shell', $orden) { $como.ArgumentList.Add($a) }
    $como.RedirectStandardOutput = $true
    $como.CreateNoWindow = $true
    $script:rato = [Diagnostics.Process]::Start($como)
    $script:ratoDice = $script:rato.StandardOutput.ReadToEndAsync()
}
function Read-Rato([string]$gesto, [int]$vez) {
    $dicho = $script:ratoDice.Result -split "`r?`n"
    $script:rato = $null
    $suyos = @(Read-Cuadros $dicho $gesto $vez)
    $totales = @($dicho | Where-Object { $_ -match '^Total frames rendered: \d+' } | ForEach-Object { [int]($_ -replace '\D') })
    if (-not $totales.Count) { throw "no se pudieron leer los cuadros de '$gesto'" }
    $script:sinLeer += [math]::Max(0, ($totales | Measure-Object -Maximum).Maximum - $suyos.Count)
    $suyos
}
# $true si cuenta.
function Measure-Rato([string]$gesto, [int]$segundos) {
    Start-Rato $segundos
    $suyos = @(Read-Rato $gesto ($script:vuelta + 1))
    $vale = Confirm-Carga $gesto
    foreach ($c in $suyos) { $c.vale = $vale; $cuadros.Add($c) }
    if ($vale) { Write-Rato $gesto $suyos }
    $vale
}

# --- Encontrar que tocar. Solo antes de medir: `uiautomator dump` espera a que la pantalla se quede quieta. ---

function Get-Pantalla {
    $f = '/data/local/tmp/rustwaves-medir.xml'
    $xml = (Invoke-Shell "uiautomator dump $f >/dev/null 2>&1; cat $f; rm -f $f") -join ''
    if ($xml -notmatch '<hierarchy') { throw 'no se pudo leer la pantalla (algo no para de moverse)' }
    foreach ($n in ([xml]($xml -replace '^.*?(?=<\?xml|<hierarchy)', '')).SelectNodes('//node')) {
        if ($n.bounds -notmatch '\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]') { continue }
        $x0, $y0, $x1, $y1 = 1..4 | ForEach-Object { [int]$Matches[$_] }
        [pscustomobject]@{
            Dice = $n.'content-desc'; Texto = $n.text; Baja = $n.scrollable -eq 'true'; Puede = $n.enabled -eq 'true' -and $n.clickable -eq 'true'; De = $n.package
            X = [int](($x0 + $x1) / 2); Y = [int](($y0 + $y1) / 2); Arriba = $y0; Abajo = $y1; Izquierda = $x0; Derecha = $x1
        }
    }
}
function Find-Nodo($pantalla, [string]$patron, [switch]$Texto) {
    $pantalla | Where-Object { $_.De -eq $App -and ($Texto ? $_.Texto -match $patron : $_.Puede -and $_.Dice -match $patron) } | Select-Object -First 1
}
$cerrarHoja = '^(Cerrar( la lista)?|Close( the list)?)$'
# La portada, sin ninguna hoja encima. Sin saber donde se esta, no se toca nada.
function Get-Portada {
    foreach ($i in 1..4) {
        $p = Get-Pantalla
        if (Find-Nodo $p $cerrarHoja) { [void](Invoke-Shell 'input keyevent BACK; sleep 1'); continue }
        if (Find-Nodo $p '^(Ajustes|Settings)') { return $p }
        Start-Sleep -Seconds 1
    }
    throw 'no se encontro la portada de la app: abrela, deja la pantalla encendida y sin hojas'
}
function Open-App { [void](Invoke-Shell "am start -W -n $componente >/dev/null; sleep 1.5") }

# --- Las partes. ---

$arranques = [Collections.Generic.List[object]]::new()
filter Get-Conectada { if ($_.conexion -eq 'conecto') { $_.conectada_ms } elseif ($_.conexion -eq 'no conecto') { 1000 * $esperaConexion } }
function Measure-Abrir {
    Write-Dicho "Abrir la app (am start -W: hasta el primer cuadro)"
    $fiado = @(Invoke-Shell "dumpsys package dexopt | grep -A4 '\[$App\]' | grep -o 'status=[a-z-]*' | head -1") -join ''
    Write-Dicho "  codigo de la app en este celular: $($fiado ? $fiado : 'no se supo') (sin compilar abre mas lento que uno con uso)"
    $clases = @(
        @{ Clase = 'en frio'; Espera = 'COLD'; Antes = "am force-stop $App; sleep 1"; Marca = '' }
        @{ Clase = 'tibia'; Espera = 'WARM'; Antes = 'sleep 0.5'; Marca = '-f 0x10008000' }
        @{ Clase = 'caliente'; Espera = 'HOT'; Antes = 'input keyevent HOME; sleep 1.5'; Marca = '' }
    )
    Open-App
    foreach ($c in $clases | Where-Object { $_.Clase -match $Solo }) {
        foreach ($i in Get-Veces 8) {
            if (-not (Test-Alcanza 8)) { break }
            [void](Invoke-Shell $c.Antes)
            Clear-Pc
            # Recien matada no puede seguir unida, aunque la PC tarde en enterarse.
            $unida = $script:unida -and $c.Espera -ne 'COLD'
            $empieza = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
            $dicho = Invoke-Shell "am start -W $($c.Marca) -n $componente"
            $entro = $script:pc ? (Wait-Conexion $unida) : $null
            $como = ($dicho -match '^LaunchState: ') -replace '^LaunchState: ' | Select-Object -First 1
            $entera = Confirm-Carga "$($c.Clase), vez $i"
            Add-Fila $arranques ([ordered]@{
                    clase = $c.Clase; vez = $i; dice_android = $como; primer_cuadro_ms = Get-Numero $dicho '^TotalTime: (\d+)'; espera_ms = Get-Numero $dicho '^WaitTime: (\d+)'
                    conexion = $entro.Como; conectada_ms = $entro.Ms ? $entro.Ms - $empieza : $null; con_carga_entera = $entera; vale = $entera -and $como -eq $c.Espera
                })
            Start-Sleep -Milliseconds 700
        }
        $suyos = @($arranques | Select-Mias | Where-Object { $_.clase -eq $c.Clase })
        $valen = @($suyos | Where-Object vale)
        Write-Cifras "$($c.Clase), primer cuadro" $valen.primer_cuadro_ms
        if ($script:pc) {
            # La que no llego cuenta con todo lo que se espero: quitarla mejoraria la cifra.
            Write-Cifras "$($c.Clase), hasta conectar con la PC" @($valen | Get-Conectada)
            $no = @($valen | Where-Object conexion -eq 'no conecto').Count
            if ($no) { Write-Dicho "    Ojo: $no de $($valen.Count) no conectaron en $esperaConexion s; cuentan como $esperaConexion s y fue mas" }
            $sigue = @($valen | Where-Object conexion -eq 'no se corto').Count
            if ($sigue) { Write-Dicho "    En $sigue de $($valen.Count) la conexion no se habia cortado: no hubo que conectar y no entran" }
        }
        $otra = @($suyos | Where-Object { $_.con_carga_entera -and -not $_.vale })
        if ($otra) { Write-Dicho "  ($($otra.Count) no cuentan: Android dijo $($otra.dice_android -join ', '))" }
    }
    $lista = Invoke-Shell "logcat -d -b system -t 400 | grep -c 'Fully drawn $App'"
    if ("$lista".Trim() -in '0', '') { Write-Dicho '  La app no avisa cuando ya se puede usar (reportFullyDrawn): lo de arriba es el primer cuadro, no el primero util.' }
    else { Write-Dicho '  La app SI avisa cuando ya se puede usar: falta que este guion lo lea.' }
}

function Set-Voz([bool]$quiere) {
    $boton = Find-Nodo (Get-Portada) ($quiere ? '^(Toca para hablar|Tap to talk)$' : '^(Toca para (silenciar|apagar)|Tap to (mute|turn off))$')
    if (-not $boton) { return $false }
    [void](Invoke-Shell "input tap $($boton.X) $($boton.Y); sleep 1.5")
    $script:donde = $boton
    $true
}
# Con el microfono encendido la pantalla no se queda quieta y no se puede leer: se toca donde estaba.
function Stop-Voz {
    if ($script:donde) { [void](Invoke-Shell "am start -W -n $componente >/dev/null; sleep 1; $($soloDelante)input tap $($script:donde.X) $($script:donde.Y); sleep 1") }
    $script:donde = $null
}
function Write-Voz {
    if (-not $script:pc) { return }
    Send-Pc 'voz'
    $v = Wait-Pc '^voz$' 3
    if (-not $v -or -not (Confirm-Carga 'la voz que llega a la PC')) { return }
    $c = $v.Datos -split ';'
    if ([int]$c[0] -eq 0) { return Write-Dicho '  La voz no llego a la PC de prueba.' }
    Write-Dicho ('  Voz que llego a la PC: {0} tramas; entre una y otra: mitad {1}, 95 % {2}, peor {3} ms; {4} esperas de mas de 40 ms; {5} perdidas' -f $c)
}

function Measure-Portada {
    Write-Dicho 'Cuadros en la portada (total de cada cuadro, de pedido a dibujado)'
    [void](Get-Portada)
    $sin, $con, $como = 'quieta, sin musica en la PC', 'quieta, con musica en la PC', 'quieta, como estaba'
    if ($script:pc) {
        if ($sin -match $Solo -and (Test-Alcanza 20)) { [void](Measure-Rato $sin 15) }
        if ($con -match $Solo -and (Test-Alcanza 22)) {
            Send-Pc 'musica si'
            Start-Sleep -Seconds 2
            [void](Measure-Rato $con 15)
            Send-Pc 'musica no'
            Start-Sleep -Seconds 3
        }
    }
    elseif ($como -match $Solo -and (Test-Alcanza 20)) { [void](Measure-Rato $como 15) }
    if ('hablando' -notmatch $Solo) { return }
    if (-not $puedeHablar) { return Write-Dicho '  Hablando: no se midio (enciende el microfono de verdad: pide -Hablar)' }
    if (-not (Test-Alcanza 28)) { return }
    if (Set-Voz $true) {
        try {
            if ($script:pc) { Send-Pc 'voz'; [void](Wait-Pc '^voz$' 3) }
            if (Measure-Rato 'hablando' 15) { Write-Voz }
        }
        finally { Stop-Voz }
    }
    else { Write-Dicho '  Hablando: no se midio (el boton no estaba para hablar)' }
}

$hojas = [ordered]@{
    'ajustes' = '^(Ajustes|Settings)'; 'como se usa' = '^(C.mo se usa|How to use it)'; 'tu PC' = '^(Tu PC|Your PC|Controlar la PC|Control the PC|Nada suena|Nothing playing)'
    'microfono' = '^(Micr.fono|Microphone),'; 'que escuchas o envias' = '^(Qu. (escuchas|env.as)|What you (hear|send)),'
    'como suena tu voz' = '^(C.mo suena tu voz|How your voice sounds),'; 'donde suena' = '^(D.nde suena|Where it plays),'
}
# Las que ahora se pueden abrir, comprobadas una vez antes de medir.
function Get-Hojas($cuales) {
    foreach ($h in $cuales) {
        $nodo = Find-Nodo (Get-Portada) $hojas[$h]
        if (-not $nodo) { Write-Dicho "  ${h}: no se puede abrir ahora, no se midio"; continue }
        [void](Invoke-Shell "input tap $($nodo.X) $($nodo.Y); sleep 1")
        $abierta = @(Get-Pantalla)
        if (Find-Nodo $abierta $cerrarHoja) { [pscustomobject]@{ Nombre = $h; X = $nodo.X; Y = $nodo.Y; Pantalla = $abierta } }
        else { Write-Dicho "  ${h}: al tocar no se abrio una hoja, no se midio" }
    }
    [void](Get-Portada)
}
function Measure-Hojas {
    Write-Dicho 'Cuadros al abrir y cerrar cada hoja'
    $veces = @(Get-Veces 10)
    $suyas = @(Get-Hojas @($hojas.Keys | Where-Object { $_ -match $Solo }))
    if ($suyas.Count -gt 2) { Write-Host "  ($($suyas.Count) hojas, $($veces.Count) veces: unos $([int](3.5 * $suyas.Count * $veces.Count)) s; con -Solo se parte)" }
    Start-Carga
    # Por vueltas: si la carga se acaba a mitad, todas quedan con casi las mismas veces.
    :vueltas foreach ($i in $veces) {
        foreach ($h in $suyas) {
            if (-not (Test-Alcanza 4)) { break vueltas }
            Measure-Gesto "abrir $($h.Nombre)" $i "input tap $($h.X) $($h.Y)" 0.7
            Measure-Gesto "cerrar $($h.Nombre)" $i 'input keyevent BACK' 0.6
        }
    }
    foreach ($h in $suyas) { foreach ($que in 'abrir', 'cerrar') { Write-Gesto "$que $($h.Nombre)" } }
}

function Measure-Listas {
    Write-Dicho 'Cuadros al bajar y subir (arrastres de un cuarto de segundo)'
    $sitios = @(foreach ($h in @(Get-Hojas 'ajustes', 'como se usa')) {
            $abrir = "$($soloDelante)input tap $($h.X) $($h.Y); sleep 1"
            if ($h.Pantalla | Where-Object Baja) { [pscustomobject]@{ Nombre = $h.Nombre; Abrir = $abrir } }
            # Arrastrar una que cabe entera se la llevaria.
            else { Write-Dicho "  $($h.Nombre): cabe entera en esta pantalla, no hay que bajar" }
            if ($h.Nombre -ne 'ajustes') { continue }
            # La pagina de las letras pinta una muestra de cada una.
            $letras = Find-Nodo $h.Pantalla '^(Letras|Text)$' -Texto
            if (-not $letras) { Write-Dicho '  letras: no se vio su entrada en los ajustes, no se midio'; continue }
            $abrir += "; input tap $($letras.X) $($letras.Y); sleep 1"
            [void](Get-Portada)
            [void](Invoke-Shell $abrir)
            if (Get-Pantalla | Where-Object { $_.De -eq $App -and $_.Baja }) { [pscustomobject]@{ Nombre = 'letras'; Abrir = $abrir } }
            else { Write-Dicho '  letras: cabe entera en esta pantalla, no hay que bajar' }
        }) | Where-Object { $_.Nombre -match $Solo }
    [void](Get-Portada)
    Start-Carga
    # Por el margen izquierdo de la hoja: lejos del gesto de volver y de las barras que mueven un ajuste.
    $tam = "$(Invoke-Shell 'wm size')"
    if ($tam -notmatch '(\d+)x(\d+)(?!.*\d+x)') { throw 'no se supo el tamano de la pantalla' }
    $x = [int]([int]$Matches[1] * 0.12); $alto = [int]$Matches[2]
    $abajo = [int]($alto * 0.82); $arriba = [int]($alto * 0.52)
    foreach ($s in $sitios) {
        [void](Invoke-Shell $s.Abrir)
        foreach ($i in Get-Veces 10) {
            if (-not (Test-Alcanza 5)) { break }
            Measure-Gesto "bajar por $($s.Nombre)" $i "input swipe $x $abajo $x $arriba 250" 0.8
            # La vuelta, un poco mas corta: desde arriba del todo se llevaria la hoja.
            Measure-Gesto "subir por $($s.Nombre)" $i "input swipe $x $arriba $x $($abajo - 40) 250" 0.8
        }
        [void](Get-Portada)
    }
    foreach ($s in $sitios) { foreach ($que in 'bajar', 'subir') { Write-Gesto "$que por $($s.Nombre)" } }
}

$envios = [Collections.Generic.List[object]]::new()
function Measure-Archivo {
    if (-not $script:pc) {
        Write-Dicho 'Cuadros mientras pasa un archivo. Empieza el envio a mano ahora: se miden 30 s.'
        Start-Carga
        [void](Measure-Rato 'pasando un archivo, a mano' 30)
        return
    }
    Write-Dicho "Pasar un archivo inventado de $Megas MB de la PC al celular, por la red del emulador"
    [void](Get-Portada)
    Start-Carga
    $mirar = 6
    $pide = 20
    foreach ($i in Get-Veces 3) {
        if (-not (Test-Alcanza $pide)) { break }
        Clear-Pc
        Send-Pc "enviar $Megas"
        if (-not (Wait-Pc '^envio$' 5 'Esperando')) { Write-Dicho '  La PC no pudo ofrecerlo'; break }
        Start-Sleep -Seconds 2
        $boton = Find-Nodo @(Get-Pantalla) '^(Aceptar|Accept|Guardar|Save)' -Texto
        if (-not $boton) { Write-Dicho '  No se encontro el boton de aceptar'; break }
        # Los cuadros llevan la hora del celular y la PC, la suya: cuanto hay entre las dos.
        $antes = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        $hora = Get-Numero (Invoke-Shell "dumpsys gfxinfo $App | grep '^Uptime:'") '^Uptime: (\d+)'
        $entre = $hora - ($antes + [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()) / 2
        # El gasto, desde justo antes de aceptar hasta que la PC dice que acabo: el archivo entero y
        # nada mas. Quieta gasta menos del 1 %, asi que lo que sobre a los lados no se nota.
        $a = Get-Foto
        [void](Invoke-Shell "input tap $($boton.X) $($boton.Y)")
        $empieza = Wait-Pc '^envio$' 15 'Pasando'
        if (-not $empieza) { Write-Dicho '  Se acepto pero no empezo'; break }
        Start-Rato $mirar
        $fin = Wait-Pc '^envio$' 60 'Fin'
        $b = Get-Foto
        if (-not $fin) { Write-Dicho '  No acabo en un minuto'; break }
        $entera = Confirm-Carga "pasar el archivo, vez $i"
        $s = ($fin.Ms - $empieza.Ms) / 1000
        $pide = 10 + 1.5 * $s
        $bien = $fin.Datos -match 'Fin\(Listo\)'
        $gasto = ($b.App - $a.App) / 100
        # Los cuadros, solo mientras pasaba.
        $suyos = @(Read-Rato 'pasando el archivo' $i | Where-Object { $_.pedido_ns / 1e6 -ge $empieza.Ms + $entre -and $_.fin_ns / 1e6 -le $fin.Ms + $entre })
        foreach ($c in $suyos) { $c.vale = $entera -and $bien; $cuadros.Add($c) }
        Add-Fila $envios ([ordered]@{
                vez = $i; megas = $Megas; segundos = $s; mb_por_s = $Megas / $s; app_s = $gasto; app_s_por_100mb = 100 * $gasto / $Megas; app_nucleo_pct = 100 * $gasto / ($b.Hora - $a.Hora)
                bien = $bien; vale = $entera -and $bien
            })
        if (-not $bien) { Write-Dicho "  Acabo mal: $($fin.Datos)" }
        elseif ($entera) { Write-Rato "pasando el archivo, vez $i" $suyos }
        [void](Invoke-Shell 'sleep 1')
        [void](Get-Portada)
    }
    $valen = @($envios | Select-Mias | Where-Object vale)
    Write-Cifras 'tardo' $valen.segundos 's'
    Write-Cifras 'velocidad' $valen.mb_por_s 'MB/s' -Menos
    # Lleva una parte fija (abrir la barra, estas lecturas): solo se compara con los mismos -Megas.
    Write-Cifras 'procesador de la app por 100 MB' $valen.app_s_por_100mb 's'
    # Lo recibido es inventado y es nuestro.
    [void](Invoke-Shell 'rm -f /sdcard/Download/RustWaves/inventado*.dat')
}

$usos = [Collections.Generic.List[object]]::new()
$memorias = [Collections.Generic.List[object]]::new()
function Measure-Reposo {
    $tramo = 4
    $veces = @(Get-Veces 3)
    Write-Dicho "Memoria, procesador y despertares ($($veces.Count) tramos de $tramo s cada uno)"
    function Watch-Estado([string]$estado) {
        if ($estado -notmatch $Solo) { return }
        if ($estado -match '^hablando' -and $script:pc) { Send-Pc 'voz'; [void](Wait-Pc '^voz$' 3) }
        $todos = @{}; $antes = Get-Foto
        foreach ($i in $veces) {
            if (-not (Test-Alcanza ($tramo + 2))) { break }
            Start-Sleep -Seconds $tramo
            $ahora = Get-Foto
            if (-not $antes.Vive -or -not $ahora.Vive) { Write-Dicho "  ${estado}: Android cerro la app"; break }
            if (-not (Confirm-Carga "$estado, tramo $i")) { break }
            $s = $ahora.Hora - $antes.Hora
            $despertares = 0
            foreach ($h in $ahora.Hilos.Keys) {
                if (-not $antes.Hilos.ContainsKey($h)) { continue }
                $d = $ahora.Despiertos[$h] - $antes.Despiertos[$h]
                $despertares += $d
                $n = $ahora.Nombres[$h]
                if (-not $todos[$n]) { $todos[$n] = @{ Cpu = 0.0; Veces = 0.0 } }
                $todos[$n].Cpu += $ahora.Hilos[$h] - $antes.Hilos[$h]; $todos[$n].Veces += $d
            }
            Add-Fila $usos ([ordered]@{
                    estado = $estado; vez = $i; segundos = $s; app_nucleo_pct = ($ahora.App - $antes.App) / $s; despertares_s = $despertares / $s
                })
            $antes = $ahora
        }
        $suyos = @($usos | Select-Mias | Where-Object estado -eq $estado)
        if (-not $suyos) { return }
        Write-Cifras "${estado}: procesador" $suyos.app_nucleo_pct '% de un nucleo'
        Write-Cifras "${estado}: despertares" $suyos.despertares_s 'por segundo'
        $s = ($suyos | Where-Object turno -eq $script:turno | Measure-Object segundos -Sum).Sum
        $quienes = $todos.GetEnumerator() | Sort-Object { $_.Value.Veces } -Descending | Select-Object -First 4 |
            ForEach-Object { '{0} {1:0.0}/s y {2:0.0} %' -f $_.Key, ($_.Value.Veces / $s), ($_.Value.Cpu / $s) }
        Write-Dicho "    los que mas: $($quienes -join '; ')"
        if ($estado -match '^hablando') { Write-Voz }
        # Al final: `meminfo` detiene un momento a la app y se notaria en lo de arriba.
        foreach ($i in 1..3) {
            $mem = @(Invoke-Shell "dumpsys meminfo $App")
            if (-not ($mem -match 'TOTAL PSS')) { break }
            Add-Fila $memorias ([ordered]@{
                    estado = $estado; vez = $i; pss_mb = (Get-Numero $mem 'TOTAL PSS:\s+(\d+)') / 1024; rss_mb = (Get-Numero $mem 'TOTAL RSS:\s+(\d+)') / 1024
                    java_mb = (Get-Numero $mem 'Java Heap:\s+(\d+)') / 1024; nativa_mb = (Get-Numero $mem 'Native Heap:\s+(\d+)\s') / 1024; graficos_mb = (Get-Numero $mem 'Graphics:\s+(\d+)') / 1024
                })
        }
        Write-Cifras "${estado}: memoria (PSS)" @($memorias | Select-Mias | Where-Object estado -eq $estado).pss_mb 'MB'
    }
    [void](Get-Portada)
    Start-Carga
    Watch-Estado 'quieta a la vista'
    if ($puedeHablar) {
        if ((Test-Alcanza 20) -and (Set-Voz $true)) {
            try {
                Watch-Estado 'hablando a la vista'
                [void](Invoke-Shell 'input keyevent HOME; sleep 2')
                Watch-Estado 'hablando, fuera de la vista'
            }
            finally { Stop-Voz }
        }
    }
    else { Write-Dicho '  Hablando: no se midio (enciende el microfono de verdad: pide -Hablar)' }
    [void](Invoke-Shell 'input keyevent HOME; sleep 5')
    Watch-Estado 'callada, fuera de la vista'
    Open-App
}

# --- Dos versiones, una contra la otra. ---

function Compare-Apks {
    $medidas = [Collections.Generic.List[object]]::new()
    function Add-Medida($de, [string]$que, $valor) {
        if ($null -ne $valor) { $medidas.Add([pscustomobject]@{ Que = $que; Apk = $de.apk; Turno = $de.turno; Valor = [double]$valor }) }
    }
    foreach ($m in $arranques | Where-Object vale) { Add-Medida $m "$($m.clase), primer cuadro (ms)" $m.primer_cuadro_ms; Add-Medida $m "$($m.clase), conectar (ms)" ($m | Get-Conectada) }
    foreach ($m in $gestos | Where-Object vale) { Add-Medida $m "$($m.gesto): peor cuadro (ms)" $m.cuadro_peor_ms; Add-Medida $m "$($m.gesto): rato sin cuadro (ms)" $m.rato_sin_cuadro_ms }
    foreach ($m in $cuadros | Where-Object { $_.vale -and $_.gesto -notin $gestos.gesto }) { Add-Medida $m "$($m.gesto): cada cuadro (ms)" $m.total_ms }
    foreach ($m in $envios | Where-Object vale) { Add-Medida $m 'archivo: tardo (s)' $m.segundos; Add-Medida $m 'archivo: procesador por 100 MB (s)' $m.app_s_por_100mb }
    foreach ($m in $usos) { Add-Medida $m "$($m.estado): procesador (%)" $m.app_nucleo_pct; Add-Medida $m "$($m.estado): despertares (por s)" $m.despertares_s }
    foreach ($m in $memorias) { Add-Medida $m "$($m.estado): memoria (MB)" $m.pss_mb }
    Write-Dicho ''
    Write-Dicho 'A contra B: mitad / 95 % / peor (cuantas). Ruido: lo que cambio la mitad de una misma version entre sus dos turnos.'
    Write-Dicho 'Una diferencia mas chica que el ruido no dice nada.'
    foreach ($g in $medidas | Group-Object Que) {
        $a, $b = foreach ($cual in 'A', 'B') {
            $suyas = @($g.Group | Where-Object Apk -eq $cual)
            $o = @($suyas.Valor | Sort-Object)
            $turnos = @($suyas | Group-Object Turno | ForEach-Object { Get-En @($_.Group.Valor | Sort-Object) 50 })
            [pscustomobject]@{
                Mitad = $o ? (Get-En $o 50) : $null; Ruido = $turnos.Count -eq 2 ? [math]::Abs($turnos[1] - $turnos[0]) : $null
                Dice = $o ? ('{0:0.0} / {1:0.0} / {2:0.0} ({3})' -f (Get-En $o 50), (Get-En $o 95), $o[-1], $o.Count) : 'nada'
            }
        }
        $dice = '  {0,-46} A {1,-32} B {2,-32}' -f $g.Name, $a.Dice, $b.Dice
        if ($null -ne $a.Mitad -and $null -ne $b.Mitad) {
            $dice += ' B - A: {0:+0.0;-0.0;0.0}' -f ($b.Mitad - $a.Mitad)
            $dice += $null -ne $a.Ruido -and $null -ne $b.Ruido ? ('; ruido {0:0.0}' -f [math]::Max($a.Ruido, $b.Ruido)) : '; ruido sin saber'
        }
        Write-Dicho $dice
    }
}

# --- Preparar, medir y dejarlo todo como estaba. ---

# Deja puesta la app que toca ($null: la que ya esta), emparejada, y dice cual es.
$script:emparejada = $false
$dichas = @{}
function Set-App([string]$ruta) {
    if ($ruta) {
        $huella = (Get-FileHash -LiteralPath $ruta).Hash
        $puesta = Invoke-Shell "sha256sum `$(pm path $App | head -1 | cut -d: -f2) 2>/dev/null"
        if ("$puesta" -notmatch "(?i)^$huella") {
            $dicho = & $adb -s $Serie install -r $ruta 2>&1
            if ($LASTEXITCODE -ne 0) { throw "no se instalo: $dicho" }
        }
        if ($deMentira) {
            foreach ($p in 'RECORD_AUDIO', 'POST_NOTIFICATIONS', 'ACCESS_LOCAL_NETWORK', 'BLUETOOTH_CONNECT') { [void](Invoke-Shell "pm grant $App android.permission.$p") }
        }
    }
    $paquete = @(Invoke-Shell "dumpsys package $App")
    $version = $paquete -match 'versionName=' -replace '.*versionName=' | Select-Object -First 1
    if (-not $version) { throw "$App no esta instalada en $Serie" }
    if ($script:pc) {
        $dentro = $null
        # Al cambiar de version se conserva el emparejamiento. Las de antes de la 0.9.0 no saben
        # emparejarse con esta PC: para compararlas, primero la nueva.
        if ($script:emparejada) { Clear-Pc; Open-App; $dentro = $script:unida ? $true : (Wait-Pc '^conectado$' $esperaConexion) }
        # El primer emparejamiento recien instalada falla a veces.
        for ($i = 0; -not $dentro -and $i -lt 4; $i++) {
            Send-Pc 'emparejar'
            $codigo = (Wait-Pc '^codigo$' 3).Datos
            [void](Invoke-Shell "am force-stop $App; am start -W -n $componente --es medir '$codigo'")
            # Hace de persona: escribe en la PC el numero que ensena la app.
            for ($j = 0; $j -lt 8 -and -not $dentro; $j++) {
                $cifras = Get-Pantalla | Where-Object { $_.De -eq $App -and $_.Dice -match '^\d, \d, \d, \d$' } | Select-Object -First 1
                if ($cifras) { Send-Pc "numero $($cifras.Dice -replace '\D')"; break }
                $dentro = Wait-Pc '^conectado$' 1
            }
            if (-not $dentro) { $dentro = Wait-Pc '^conectado$' 12 }
        }
        if (-not $dentro) { throw 'la app no se emparejo con la PC de prueba' }
        $script:emparejada = $true
        # Recien emparejada se abre sola la ayuda: al buscar la portada se cierra.
        Start-Sleep -Seconds 3
        [void](Get-Portada)
        # Sin el codigo en el Intent, para que nada lo repita.
        Open-App
    }
    elseif ('Abrir' -ne "$Parte") { Open-App }
    if ($dichas["$ruta"]) { return }
    $dichas["$ruta"] = $true
    $depurable = [bool]($paquete -match 'flags=\[.*DEBUGGABLE')
    Write-Dicho "$($script:cual ? "$($script:cual): " : '')RustWaves $version ($App$($depurable ? ', DEPURABLE: sus cifras no valen' : ''))$($ruta ? ", $(Split-Path -Leaf $ruta)" : ', la que ya estaba')"
    # De la que esta puesta, que es la que se mide.
    $huellas = @(Invoke-Shell "f=`$(pm path $App | head -1 | cut -d: -f2); sha256sum `$f; unzip -p `$f 'lib/*/librustwaves.so' | sha256sum") -replace '\s.*'
    Write-Dicho "  huella de la app $($huellas[0]); de su parte en Rust $($huellas[1])"
    $ficha = "$ruta.txt"
    if ($ruta -and (Test-Path -LiteralPath $ficha)) { foreach ($l in Get-Content -LiteralPath $ficha) { Write-Dicho "  $l" } }
    elseif ($ruta) { Write-Dicho '  No consta de que codigo sale (falta su .txt): vuelvela a armar con celular-armar.ps1' }
}
# Cuanto se uso mientras se media: con carga, solo del tramo en que estuvo entera.
function Write-Durante($a, $b, [double]$segundos) {
    if ($Carga) {
        if (-not $script:cargaB) { return Write-Dicho 'Durante: ninguna medida cupo entera con la carga puesta' }
        $a = $script:cargaA; $b = $script:cargaB
        $segundos = $b.Cel.Hora - $a.Cel.Hora
    }
    $u = Compare-UsoPc $a.Pc $b.Pc
    $todo = [math]::Max(1.0, $b.Cel.Todo - $a.Cel.Todo)
    $uso = 100 * ($b.Cel.Usado - $a.Cel.Usado) / $todo
    Write-Dicho ('Durante ({0:0} s{1}): PC al {2:0} % sin contar el emulador ({3:0} %) ni este guion; celular al {4:0} % en total{5}' -f $segundos, ($Carga ? ' con la carga entera' : ''), $u.Otros,
        $u.Emulador, $uso, ($Carga ? (', y de eso {0:0} puntos son la carga' -f (100 * ($b.Cel.Carga - $a.Cel.Carga) / $todo)) : ''))
    if ($Carga -and $uso -lt 95) { Write-Dicho "Ojo: esto NO es el celular al 100 %$($Carga -lt $nucleos ? ": son $Carga hilos de carga para $nucleos procesadores" : '')." }
}

$abrimos = $false
$adbNuestro = -not (Get-Process -Name adb -ErrorAction SilentlyContinue)
$script:sinLeer = 0
$script:donde = $null
try {
    if ($deMentira -and -not (Get-Emulador)) {
        & (Join-Path $raiz 'scripts\vigilar-memoria.ps1') -Antes 14
        if ($LASTEXITCODE -ne 0) { throw 'no hay memoria libre para el emulador: espera o cierra algo' }
        $pide = "-avd $avd -port $puertoEmulador -read-only -no-snapshot -no-window -no-audio -no-boot-anim -memory 3072"
        if ($Gpu) { $pide += " -gpu $Gpu" }
        New-Item -ItemType Directory -Force -Path $Carpeta | Out-Null
        $abrimos = $true
        Start-Process -FilePath (Join-Path $sdk 'emulator\emulator.exe') -ArgumentList $pide -WindowStyle Hidden `
            -RedirectStandardOutput (Join-Path $Carpeta 'emulador.txt') -RedirectStandardError (Join-Path $Carpeta 'emulador-error.txt')
        & $adb start-server 2>&1 | Out-Null
        $hasta = (Get-Date).AddMinutes(3)
        while ("$(& $adb -s $Serie shell getprop sys.boot_completed 2>$null)".Trim() -ne '1') {
            if ((Get-Date) -gt $hasta) { throw 'el emulador no arranco en 3 minutos' }
            Start-Sleep -Seconds 2
        }
        # Recien encendido no para de trabajar.
        Start-Sleep -Seconds 20
    }
    if ("$(& $adb -s $Serie get-state 2>&1)".Trim() -ne 'device') { throw "$Serie no esta conectado" }
    if ($deMentira) {
        $script:idEmulador = (Get-Emulador | Select-Object -First 1).ProcessId
        # El wifi simulado se atasca en envios largos.
        [void](Invoke-Shell 'svc wifi disable; svc data enable; input keyevent WAKEUP; wm dismiss-keyguard')
    }
    if (($deMentira -or $Instalar) -and -not $Apk) { throw 'falta la app de medir: .\laboratorio\medir\celular-armar.ps1' }
    if ("$(Invoke-Shell 'dumpsys power | grep mWakefulness=')" -notmatch 'Awake') { throw 'la pantalla esta apagada: enciendela y desbloquea el celular' }
    if (-not $deMentira -and (@(Invoke-Shell "dumpsys activity services $App") -match 'isForeground=true')) {
        throw 'la app se esta usando (habla, oye o envia): no se corta. Apagalo y vuelve a correr esto.'
    }
    $puedeHablar = $deMentira -or $Hablar

    if ($deMentira) { Open-Pc }
    $nucleos = [int]"$(Invoke-Shell 'nproc')"
    New-Item -ItemType Directory -Force -Path $Salida | Out-Null
    $modelo = (Invoke-Shell 'getprop ro.product.model; getprop ro.build.version.release; nproc; getprop ro.product.cpu.abi; settings get global animator_duration_scale; dumpsys battery | grep -E "level|temperature"') -join ' | '
    $gl = "$(Invoke-Shell 'dumpsys SurfaceFlinger | grep "^GLES:"')"
    Write-Dicho "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')"
    Write-Dicho "Celular: $modelo"
    Write-Dicho "Dibuja: $gl"
    Write-Dicho "PC: $([Environment]::ProcessorCount) hilos. Carga dentro del celular: $($Carga ? "$Carga hilos, $CargaSegundos s como mucho" : 'ninguna')"

    $turnos = $Apk.Count -eq 2 ? (0, 1, 1, 0) : (, 0)
    $llevaba = 0, 0
    $compilaba = $false
    foreach ($t in $turnos) {
        $script:vuelta = $llevaba[$t]++
        if ($Apk.Count -eq 2) {
            $script:cual = 'A', 'B' | Select-Object -Index $t
            Write-Dicho ''
            Write-Dicho "--- Turno $($script:turno) de 4: $($script:cual) ---"
        }
        Set-App ($Apk ? $Apk[$t] : $null)

        $pcA = Get-UsoPc; $celA = Get-Foto
        Start-Sleep -Seconds 3
        $pcB = Get-UsoPc; $celB = Get-Foto
        $compilaba = $compilaba -or (Test-Compila)
        $u = Compare-UsoPc $pcA $pcB
        Write-Dicho ('Antes: PC al {0:0} % sin contar el emulador ({1:0} %) ni este guion; celular al {2:0.0} % sin contar la app' -f $u.Otros, $u.Emulador,
            (100 * ($celB.Usado - $celA.Usado - ($celB.App - $celA.App)) / [math]::Max(1.0,$celB.Todo - $celA.Todo)))

        foreach ($p in $Parte) {
            Write-Dicho ''
            $script:cargaA = $script:cargaB = $null
            $a = Get-FotoCarga
            $reloj = [Diagnostics.Stopwatch]::StartNew()
            try {
                # Las que primero buscan que tocar la encienden despues.
                if ($p -in 'Abrir', 'Portada') { Start-Carga }
                & "Measure-$p"
                $b = Get-FotoCarga
            }
            finally { Stop-Carga }
            Write-Durante $a $b $reloj.Elapsed.TotalSeconds
        }
        $compilaba = $compilaba -or (Test-Compila)
        $script:turno++
    }
    if ($Apk.Count -eq 2) { Compare-Apks }
    Write-Dicho ''
    if ($script:sinLeer) { Write-Dicho "Ojo: $($script:sinLeer) cuadros dibujados no se alcanzaron a leer." }
    Write-Dicho "Alguien compilaba en la PC: $($compilaba ? 'SI, las cifras no valen para comparar' : 'no')"
    if ($deMentira) { Write-Dicho 'Emulador: sirve para comparar versiones, no dice cuanto tarda un celular de verdad.' }
}
finally {
    # Lo medido hasta aqui se guarda tambien si algo fallo a mitad.
    if (Test-Path -LiteralPath $Salida) {
        foreach ($par in @{ n = 'cuadros'; v = $cuadros }, @{ n = 'gestos'; v = $gestos },@{ n = 'arranques'; v = $arranques }, @{ n = 'envios'; v = $envios }, @{ n = 'uso'; v = $usos }, @{ n = 'memoria'; v = $memorias }) {
            if ($par.v.Count) { $par.v | Export-Csv -LiteralPath (Join-Path $Salida "$($par.n).csv") -Encoding utf8 }
        }
        Set-Content -LiteralPath (Join-Path $Salida 'resumen.txt') -Value $lineas -Encoding utf8BOM
        "En $Salida"
    }
    if ($script:rato -and -not $script:rato.HasExited) { $script:rato.Kill() }
    if ($script:donde) { try { Stop-Voz } catch { 'Ojo: comprueba que el microfono quedo apagado' } }
    if ($script:pc) {
        try { Send-Pc 'salir'; [void]$script:pc.WaitForExit(3000) } catch { }
        if (-not $script:pc.HasExited) { $script:pc.Kill() }
        Remove-Item -LiteralPath $script:datosPc -Recurse -Force -ErrorAction SilentlyContinue
    }
    if ($Instalar -and -not $deMentira) { "La app de medir quedo en el celular: '$adb' -s $Serie uninstall $App la quita" }
    if ($abrimos -and -not $Dejar) {
        Close-Emulador
        if ($adbNuestro) { & $adb kill-server 2>$null }
    }
    elseif ($deMentira -and (Get-Emulador)) { "El emulador $Serie sigue abierto: -Apagar lo cierra" }
}
exit 0
