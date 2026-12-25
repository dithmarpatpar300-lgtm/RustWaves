# Compara en esta PC las versiones publicadas y la de ahora, con el mismo banco.
#   .\scripts\comparar-versiones.ps1 -Paso Preparar -Simular   # que compilaria
#   .\scripts\comparar-versiones.ps1 -Paso Preparar            # compila; carga la PC varios minutos
#   .\scripts\comparar-versiones.ps1 -Paso Medir -Simular      # si la PC esta lista y cuanto tardaria
#   .\scripts\comparar-versiones.ps1 -Paso Medir               # mide, hasta 10 minutos, y escribe el informe
#   -Solo v0.4.1, dev        solo esas versiones
#   -Carpeta <la de antes>   si se midio otro dia que se preparo
# Medir abre y cierra varias veces la ventana de RustWaves: sin tocar la PC. Sin
# microfono, sin sonido y sin internet, salvo leer el tamano de las descargas.
param(
    [Parameter(Mandatory)][ValidateSet('Preparar', 'Medir')][string]$Paso,
    [string[]]$Solo, [string]$Carpeta, [string]$Ahora = 'dev', [string]$Publico, [switch]$Simular)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'entorno.ps1')
$fecha = Get-Date -Format 'yyyy-MM-dd'
if (-not $Carpeta) { $Carpeta = "$fecha-ensayador-versiones" }
# Entera y siempre dentro de los temporales: aqui se borra y se vuelve a escribir.
$Carpeta = [IO.Path]::GetFullPath([IO.Path]::Combine($env:RUSTWAVES_TMP, $Carpeta))
if (-not $Carpeta.StartsWith("$env:RUSTWAVES_TMP\", 'OrdinalIgnoreCase')) { throw "-Carpeta tiene que estar en $env:RUSTWAVES_TMP" }
if (-not $Publico) { $Publico = Join-Path (Split-Path -Parent $raiz) 'RustWaves-publico' }
if (-not (Test-Path -LiteralPath $Publico)) { $Publico = $raiz }

# Lo que se descargo la gente: los commits del repositorio publico. En el de
# trabajo, la etiqueta v0.2.0 no es lo publicado: le falta la recuperacion de
# paquetes perdidos.
$versiones = @(
    @{ Nombre = 'v0.1.0'; Repo = $Publico; Ref = 'c174247ca86031ceb45a3bfbd221a02a7e41a13d' }
    @{ Nombre = 'v0.2.0'; Repo = $Publico; Ref = 'b3fdc577b86772791a91657ecfff5046010bbe80' }
    @{ Nombre = 'v0.3.0'; Repo = $Publico; Ref = 'b571a81fd40132e7f4335e868a13171375da6493' }
    @{ Nombre = 'v0.4.0'; Repo = $Publico; Ref = '52accaad7ec73e8af3cab310fd37280f5a086d01' }
    @{ Nombre = 'v0.4.1'; Repo = $Publico; Ref = '8640293a73af1df705a2e2f40f1184b66491ed8d' }
    @{ Nombre = $Ahora; Repo = $raiz; Ref = $Ahora }
)
if ($Solo) { $versiones = @($versiones | Where-Object { $Solo -contains $_.Nombre }) }
if (-not $versiones) { throw "ninguna version se llama asi: $($Solo -join ', ')" }

# Parejas con el mismo codigo en lo que se mide: lo que difieran es ruido.
#   v0.1.0 y v0.2.0   en red y colchon; no en perdidas: la 0.2.0 las recupera
#   v0.2.0 y v0.3.0   en todo el sonido; en la ventana solo cambia donde guarda
#   v0.4.0 y v0.4.1   en todo el sonido; no en la ventana: la 0.4.1 busca actualizaciones
# Resolucion: lo menos que distingue el instrumento.
# Peor: cuenta la mas alta de todas las lecturas. El mismo corte sale muy distinto
# segun en que momento pille los reintentos de la red: la mediana seria una moneda
# al aire, y comparar una vuelta con otra tambien.
$igualRed = @(('v0.1.0', 'v0.2.0'), ('v0.2.0', 'v0.3.0'), ('v0.4.0', 'v0.4.1'))
$igualSonido = @(('v0.2.0', 'v0.3.0'), ('v0.4.0', 'v0.4.1'))
$igualVentana = @(('v0.1.0', 'v0.2.0'), ('v0.2.0', 'v0.3.0'))
$medidas = [ordered]@{
    retraso    = @{ Titulo = 'Retraso de la voz, sin el aparato de sonido (ms)'; Igual = $igualRed; Resolucion = 1; Formato = 'N1' }
    corte      = @{ Titulo = 'Tras un corte de 2 s, la voz vuelve en, el peor de seis (ms)'; Igual = $igualRed; Resolucion = 10; Formato = 'N0'; Peor = $true }
    sueltas    = @{ Titulo = 'Pérdidas sueltas que dejan un hueco (%)'; Igual = $igualSonido; Resolucion = 100 / 150; Formato = 'N1' }
    rafagas    = @{ Titulo = 'Pérdidas de 3 seguidas que dejan un hueco (%)'; Igual = $igualSonido; Resolucion = 100 / 150; Formato = 'N1' }
    ventana    = @{ Titulo = 'Abrir la ventana (ms)'; Igual = $igualVentana; Resolucion = 16; Formato = 'N0' }
    memoria    = @{ Titulo = 'Memoria privada en espera (MB)'; Igual = $igualVentana; Resolucion = 0.1; Formato = 'N1' }
    procesador = @{ Titulo = 'Procesador en espera (% de un núcleo)'; Igual = $igualVentana; Resolucion = 0.2; Formato = 'N1' }
}
$TOPE = 600   # segundos, en total

function Get-Exe([string]$version, [string]$programa) { Join-Path $Carpeta "exe\$version\$programa.exe" }
function Get-Commit($v) {
    $c = git -C $v.Repo rev-parse --verify --quiet "$($v.Ref)^{commit}"
    if (-not $c) { throw "no esta $($v.Nombre) ($($v.Ref)) en $($v.Repo)" }
    $c
}
# Con que se hizo cada programa: si no cambio, no se vuelve a compilar.
function Get-Receta($v) {
    $banco = Get-ChildItem -LiteralPath (Join-Path $raiz 'laboratorio\banco') -Recurse -File | Sort-Object FullName |
        ForEach-Object { (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.Substring(0, 12) }
    "$(Get-Commit $v) banco $($banco -join '') $(rustc -V)"
}
function Test-Hecho($v) {
    $marca = Join-Path $Carpeta "exe\$($v.Nombre)\receta.txt"
    (Test-Path -LiteralPath $marca) -and (Get-Content -Raw -LiteralPath $marca).Trim() -eq (Get-Receta $v)
}

if ($Paso -eq 'Preparar') {
    foreach ($v in $versiones) {
        $n = $v.Nombre
        if (Test-Hecho $v) { "${n}: ya esta"; continue }
        # Se fija antes: la rama y el banco pueden cambiar mientras se compila.
        $receta = Get-Receta $v
        $commit = $receta.Split(' ')[0]
        if ($Simular) { "${n}: compilaria $($commit.Substring(0, 7)) de $($v.Repo) con el banco de ahora"; continue }
        $fuente = Join-Path $Carpeta "fuente\$n"
        $destino = Join-Path $Carpeta "exe\$n"
        foreach ($d in $fuente, $destino) {
            if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force }
            New-Item -ItemType Directory -Force -Path $d | Out-Null
        }
        $tar = "$fuente.tar"
        git -C $v.Repo archive --format=tar -o $tar $commit
        if ($LASTEXITCODE -ne 0) { throw "git archive de $n fallo" }
        # -m: con la hora de ahora. Con la del commit, Cargo daria por hecho lo que
        # dejo otra version con el mismo numero (la de ahora y la ultima publicada).
        & (Join-Path $env:SystemRoot 'System32\tar.exe') -xmf $tar -C $fuente
        if ($LASTEXITCODE -ne 0) { throw "no se pudo abrir $tar" }
        Remove-Item -LiteralPath $tar
        # Solo el banco es el de ahora: asi todas se miden con la misma vara.
        Remove-Item -LiteralPath (Join-Path $fuente 'laboratorio\banco') -Recurse -Force
        Copy-Item -LiteralPath (Join-Path $raiz 'laboratorio\banco') -Destination (Join-Path $fuente 'laboratorio') -Recurse
        "${n}: compilando"
        $antes = $env:CARGO_TARGET_DIR
        $env:CARGO_TARGET_DIR = Join-Path $Carpeta 'objetivo'
        Push-Location -LiteralPath $fuente
        try {
            cargo build --release --locked --quiet -p banco -p pc --bin banco --bin rustwaves
            if ($LASTEXITCODE -ne 0) { throw "cargo build de $n fallo" }
        }
        finally { Pop-Location; $env:CARGO_TARGET_DIR = $antes }
        foreach ($p in 'banco', 'rustwaves') {
            Copy-Item -LiteralPath (Join-Path $Carpeta "objetivo\release\$p.exe") -Destination (Get-Exe $n $p)
        }
        Set-Content -LiteralPath (Join-Path $destino 'receta.txt') -Value $receta -Encoding ascii
    }
    if ($Simular) { "Simulacion: no se compilo nada. Iria en $Carpeta" } else { "Listo en $Carpeta. Falta -Paso Medir, con la PC libre" }
    exit 0
}

# --- Medir ---

# Programas que estorban. Nunca se cierran desde aqui: se piden.
function Get-Estorbos {
    $otros = @(Get-Process -Name 'emulator', 'qemu-system*', 'cargo', 'rustc', 'clippy-driver', 'link', 'banco', 'receptor' -ErrorAction SilentlyContinue |
            ForEach-Object { "$($_.ProcessName) ($($_.Id))" })
    if ($otros) { "hay otra prueba en marcha: $($otros -join ', ')" }
    $abierta = @(Get-Process -Name 'rustwaves' -ErrorAction SilentlyContinue | ForEach-Object Id)
    if ($abierta) { "RustWaves esta abierto ($($abierta -join ', ')): cierralo tu" }
}
# Cuanto trabaja el procesador durante esos segundos, en porcentaje.
function Get-Uso([int]$segundos) {
    $leer = { Get-CimInstance Win32_PerfRawData_PerfOS_Processor -Filter "Name='_Total'" }
    $a = & $leer
    Start-Sleep -Seconds $segundos
    $b = & $leer
    100 * (1 - ($b.PercentProcessorTime - $a.PercentProcessorTime) / ($b.Timestamp_Sys100NS - $a.Timestamp_Sys100NS))
}
# La ventana se busca por su clase y su titulo, iguales en todas las versiones:
# MainWindowHandle da antes otra que nadie ve, la que crea la biblioteca de
# ventanas al arrancar.
Add-Type -Namespace RustWaves -Name Ventana -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)]
public static extern IntPtr FindWindow(string clase, string titulo);
[DllImport("user32.dll")]
public static extern bool IsWindowVisible(IntPtr ventana);
'@

# Abre el programa con sus datos aparte y espera su ventana. Devuelve el proceso,
# que hay que cerrar, y lo que tardo.
function Open-Programa([string]$exe, [string]$argumentos, [string]$datos) {
    $orden = New-Object Diagnostics.ProcessStartInfo $exe, $argumentos
    $orden.UseShellExecute = $false
    $orden.EnvironmentVariables['LOCALAPPDATA'] = $datos
    $reloj = [Diagnostics.Stopwatch]::StartNew()
    $p = [Diagnostics.Process]::Start($orden)
    try {
        while (-not [RustWaves.Ventana]::IsWindowVisible([RustWaves.Ventana]::FindWindow('Window Class', 'RustWaves'))) {
            if ($p.HasExited) { throw "$exe se cerro solo" }
            if ($reloj.Elapsed.TotalSeconds -gt 15) { throw "$exe no abrio su ventana" }
            Start-Sleep -Milliseconds 5
        }
    }
    catch { Close-Programa $p; throw }
    @{ Proceso = $p; Ms = $reloj.Elapsed.TotalMilliseconds }
}
function Close-Programa($p) {
    if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }
    $p.Dispose()
}

$problemas = @($versiones | Where-Object { -not (Test-Hecho $_) } | ForEach-Object { "falta preparar $($_.Nombre) (-Paso Preparar)" })
$problemas += @(Get-Estorbos)
$uso = Get-Uso 10
if ($uso -gt 15) { $problemas += "el procesador va al {0:N0} %; hace falta menos de 15" -f $uso }
if ($Simular) {
    "Mediria $($versiones.Nombre -join ', ') en unos $([math]::Ceiling($versiones.Count * 85 / 60)) minutos, con tope de $($TOPE / 60)"
    "Procesador ahora: {0:N0} %" -f $uso
    if ($problemas) { $problemas | ForEach-Object { "No empezaria: $_" } } else { 'La PC esta lista' }
    'Simulacion: no se midio nada'
    exit 0
}
if ($problemas) { throw "No se mide: $($problemas -join '; ')" }

$total = [Diagnostics.Stopwatch]::StartNew()
$cifras = @{}     # "version medida" -> lista de lo medido
$avisos = [Collections.Generic.List[string]]::new()
function Add-Cifra([string]$version, [string]$medida, [double]$valor) {
    $clave = "$version $medida"
    if (-not $cifras.ContainsKey($clave)) { $cifras[$clave] = [Collections.Generic.List[double]]::new() }
    $cifras[$clave].Add($valor)
}
# Corre un paso si aun cabe en el tope; si falla, se anota y se sigue.
function Invoke-Paso([string]$que, [int]$segundos, [scriptblock]$paso) {
    if ($total.Elapsed.TotalSeconds + $segundos -gt $TOPE) { $avisos.Add("${que}: sin medir, no cabia en el tope"); return }
    Write-Host ('{0,4:N0} s  {1}' -f $total.Elapsed.TotalSeconds, $que)
    try { & $paso } catch { $avisos.Add("${que}: sin medir, $($_.Exception.Message)") }
}
# Las lineas «medida;valor;min;max» del banco. Lo que no es un numero es que no volvio.
function Invoke-Banco([string]$version, [string[]]$argumentos) {
    $lineas = @(& (Get-Exe $version 'banco') @argumentos)
    if ($LASTEXITCODE -ne 0) { throw "el banco salio con $LASTEXITCODE" }
    foreach ($l in $lineas -match '^\w+;[^;]+;[^;]+;[^;]+$') {
        $medida, $valores = $l.Split(';')
        # De un corte, las tres sesiones; de lo demas, solo el valor.
        if (-not $medidas[$medida].Peor) { $valores = $valores[0] }
        foreach ($valor in $valores) {
            $n = 0.0
            $entiende = [double]::TryParse($valor, [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$n)
            Add-Cifra $version $medida $(if ($entiende) { $n } else { [double]::PositiveInfinity })
        }
    }
}
function Get-Mediana([double[]]$v) {
    $o = @($v | Sort-Object)
    ($o[[math]::Floor(($o.Count - 1) / 2)] + $o[[math]::Floor($o.Count / 2)]) / 2
}

$nombres = @($versiones.Nombre)
$alReves = @($nombres); [array]::Reverse($alReves)
foreach ($n in $nombres) { Invoke-Paso "$n, perdidas" 5 { Invoke-Banco $n '--oido' } }
$vuelta = 0
foreach ($orden in $nombres, $alReves) {
    $vuelta++
    foreach ($n in $orden) {
        Invoke-Paso "$n, retraso, vuelta $vuelta" 17 { Invoke-Banco $n '--mudo', '--segundos', '15' }
        Invoke-Paso "$n, corte, vuelta $vuelta" 12 { Invoke-Banco $n '--corte', '2000' }
    }
    if ($vuelta -eq 2) { break }
    foreach ($n in $nombres) {
        Invoke-Paso "$n, ventana" 30 {
            # Datos vacios, solo para este programa, y sin buscar actualizaciones.
            $datos = Join-Path $Carpeta "datos\$n"
            if (Test-Path -LiteralPath $datos) { Remove-Item -LiteralPath $datos -Recurse -Force }
            New-Item -ItemType Directory -Force -Path (Join-Path $datos 'RustWaves') | Out-Null
            Set-Content -LiteralPath (Join-Path $datos 'RustWaves\novedades.txt') -Value 'buscar_sola no' -Encoding ascii
            foreach ($vez in 1..5) {
                $abierto = Open-Programa (Get-Exe $n 'rustwaves') '--ip 127.0.0.1 --salida ninguna-banco' $datos
                $p = $abierto.Proceso
                try {
                    # La primera crea su clave y calienta el disco: no cuenta.
                    if ($vez -gt 1) { Add-Cifra $n 'ventana' $abierto.Ms }
                    if ($vez -lt 5) { Start-Sleep -Milliseconds 500; continue }
                    Start-Sleep -Seconds 5
                    $p.Refresh()
                    $antes = $p.TotalProcessorTime.TotalMilliseconds
                    $reloj = [Diagnostics.Stopwatch]::StartNew()
                    Start-Sleep -Seconds 10
                    $p.Refresh()
                    Add-Cifra $n 'procesador' (100 * ($p.TotalProcessorTime.TotalMilliseconds - $antes) / $reloj.Elapsed.TotalMilliseconds)
                    Add-Cifra $n 'memoria' ($p.PrivateMemorySize64 / 1MB)
                }
                finally { Close-Programa $p }
            }
        }
    }
}
Get-Estorbos | ForEach-Object { $avisos.Add("Al terminar, ${_}: las ultimas cifras pueden no valer") }

# Lo que pesa cada descarga. Solo lee.
$descargas = @{}
$archivos = 'setup-rustwaves.exe', 'rustwaves.apk'
try {
    $origen = (git -C $Publico remote get-url origin) -replace '^.*github\.com[:/]', '' -replace '\.git$', ''
    $salida = gh api "repos/$origen/releases" --jq '.[] | .tag_name as $t | .assets[] | [$t, .name, .size] | @tsv'
    if ($LASTEXITCODE -ne 0) { throw "gh salio con $LASTEXITCODE" }
    foreach ($l in $salida) { $t, $a, $b = $l.Split("`t"); $descargas["$t $a"] = [long]$b }
}
catch { $avisos.Add("Descargas: sin medir, $($_.Exception.Message)") }

# --- Informe ---

function Get-Distancia([double]$a, [double]$b) { if ($a -eq $b) { 0.0 } else { [math]::Abs($a - $b) } }
function Get-Valor([string]$version, [string]$medida) {
    $lista = $cifras["$version $medida"]
    if ($null -eq $lista) { return }
    if ($medidas[$medida].Peor) { ($lista | Measure-Object -Maximum).Maximum } else { Get-Mediana $lista.ToArray() }
}
# La mayor diferencia entre programas que deberian dar igual, o entre vueltas de
# uno mismo; nunca menos que lo que distingue el instrumento. Sin ninguna pareja
# medida no se sabe, y no se juzga.
function Get-Ruido([string]$medida) {
    $m = $medidas[$medida]
    $ruido = [double]$m.Resolucion
    $hay = $false
    foreach ($par in $m.Igual) {
        $a, $b = (Get-Valor $par[0] $medida), (Get-Valor $par[1] $medida)
        if ($null -ne $a -and $null -ne $b) { $hay = $true; $ruido = [math]::Max($ruido, (Get-Distancia $a $b)) }
    }
    if (-not $hay) { return }
    foreach ($n in $nombres) {
        $lista = $cifras["$n $medida"]
        if ($null -ne $lista -and -not $m.Peor) {
            $o = @($lista | Sort-Object)
            $ruido = [math]::Max($ruido, (Get-Distancia $o[0] $o[-1]))
        }
    }
    $ruido
}
function Format-Cifra($valor, [string]$formato) {
    if ($null -eq $valor) { 'sin medir' }
    elseif ([double]::IsInfinity($valor)) { 'no volvió en 5 s' }
    else { $valor.ToString($formato, $es) }
}
$es = [Globalization.CultureInfo]::GetCultureInfo('es-ES')
$so = Get-CimInstance Win32_OperatingSystem
$tabla = foreach ($k in $medidas.Keys) {
    $celdas = $nombres | ForEach-Object { Format-Cifra (Get-Valor $_ $k) $medidas[$k].Formato }
    "| $($medidas[$k].Titulo) | $($celdas -join ' | ') |"
}
$pesos = foreach ($a in $archivos) {
    $celdas = $nombres | ForEach-Object {
        $b = $descargas["$_ $a"]
        if ($b) { ($b / 1MB).ToString('N2', $es) } elseif ($_ -eq $Ahora) { 'sin publicar' } else { 'sin medir' }
    }
    "| Descarga de $a (MB) | $($celdas -join ' | ') |"
}
$cambios = foreach ($k in $medidas.Keys) {
    $ruido = Get-Ruido $k
    $celdas = for ($i = 1; $i -lt $nombres.Count; $i++) {
        $a, $b = (Get-Valor $nombres[$i - 1] $k), (Get-Valor $nombres[$i] $k)
        if ($null -eq $a -or $null -eq $b) { 'sin medir' }
        elseif ($null -eq $ruido) { 'sin control de ruido' }
        elseif (-not ((Get-Distancia $a $b) -gt 2 * $ruido)) { 'sin cambio medible' }
        elseif ($b -lt $a) { 'mejoró' }
        else { 'empeoró' }
    }
    $dice = if ($null -eq $ruido -or [double]::IsInfinity($ruido)) { 'no se sabe' } else { $ruido.ToString('N1', $es) }
    "| $($medidas[$k].Titulo) | $dice | $($celdas -join ' | ') |"
}
$huellas = foreach ($v in $versiones) {
    $h = 'banco', 'rustwaves' | ForEach-Object { (Get-FileHash -LiteralPath (Get-Exe $v.Nombre $_) -Algorithm SHA256).Hash.Substring(0, 16) }
    $commit = (Get-Content -Raw -LiteralPath (Join-Path $Carpeta "exe\$($v.Nombre)\receta.txt")).Substring(0, 7)
    "| $($v.Nombre) | ``$commit`` | ``$($h[0])`` | ``$($h[1])`` |"
}
$crudas = foreach ($k in $medidas.Keys) {
    foreach ($n in $nombres) {
        $lista = $cifras["$n $k"]
        if ($null -ne $lista) { "- $k, ${n}: $(($lista | ForEach-Object { Format-Cifra $_ $medidas[$k].Formato }) -join ' · ')" }
    }
}
$pares = for ($i = 1; $i -lt $nombres.Count; $i++) { "$($nombres[$i - 1]) → $($nombres[$i])" }

$texto = @"
# Comparación de versiones, $fecha

Lo escribió ``scripts/comparar-versiones.ps1``. En todas las filas, menos es mejor.

| | $($nombres -join ' | ') |
| --- |$(' --- |' * $nombres.Count)
$(@($tabla) + @($pesos) -join "`n")

## Qué cambió

«Mejoró» o «empeoró» solo si la diferencia pasa del doble del ruido: la mayor diferencia entre versiones con el mismo
código en esa medida, entre vueltas de una misma versión, o lo menos que distingue el instrumento.

| | Ruido |$(($pares | ForEach-Object { " $_ |" }) -join '')
| --- | --- |$(' --- |' * @($pares).Count)
$($cambios -join "`n")

## Equipo y condiciones

- $((Get-CimInstance Win32_Processor | Select-Object -First 1).Name.Trim()), $($so.Caption.Trim()) ($($so.Version)), $(rustc -V).
- Procesador al {USO} % antes de empezar. Duró {DURO} minutos.
- Todas compiladas aquí en *release* con el mismo Rust y el mismo banco. No son los archivos que se descargan.
- **Retraso:** 15 s por ``127.0.0.1``, sin contar los 5 primeros; dos vueltas, la segunda en orden inverso.
- **Corte:** 2 s sin red entre el celular y la PC simulados, solo con la voz; tres sesiones por vuelta y dos vueltas. Cuenta
  desde que vuelve la red hasta que suena la primera trama generada después. El mismo corte sale muy distinto según el
  momento en que pille los reintentos de la red: por eso va el peor de los seis, y su ruido no mira las vueltas.
- **Pérdidas:** 30 s de voz sintética, se pierde el 5 %. Hueco: la trama queda a más de 6 dB de lo que sonaría sin
  pérdidas. Sale siempre igual.
- **Ventana:** mediana de 4 aperturas, tras descartar la primera. Memoria y procesador, 10 s en espera, sin celular.

| Versión | Commit | Huella del banco | Huella del programa |
| --- | --- | --- | --- |
$($huellas -join "`n")

## Lo que no se midió

- Un celular, un wifi y un oído de verdad; el retraso del aparato de sonido; la batería.
- El sonido de la PC en el celular y el del celular en la PC.
$(($avisos | ForEach-Object { "- $_" }) -join "`n")

## Cada lectura

$($crudas -join "`n")
"@
$texto = $texto.Replace('{USO}', $uso.ToString('N0', $es)).Replace('{DURO}', $total.Elapsed.TotalMinutes.ToString('N1', $es)).Replace("`r`n", "`n")
$informe = Join-Path $raiz "laboratorio\mediciones\$fecha-versiones.md"
if (Test-Path -LiteralPath $informe) { $informe = $informe.Replace('.md', "-$(Get-Date -Format 'HHmm').md") }
[IO.File]::WriteAllText($informe, "$($texto.Trim())`n")
"Escrito $informe"
