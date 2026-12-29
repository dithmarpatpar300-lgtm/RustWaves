# Libera disco borrando solo lo que se vuelve a crear.
#   .\scripts\limpiar.ps1 -Simular   dice que borraria y cuanto pesa
#   .\scripts\limpiar.ps1            compilaciones y temporales (se rearma compilando)
#   .\scripts\limpiar.ps1 -Todo      ademas las herramientas bajadas (se rearma bajandolas)
#   -Cortafuegos                     ademas las reglas del cortafuegos de esta carpeta (pide administrador)
# Nunca toca: el codigo, git, dist\ (los instaladores) ni .entorno\android
# (la llave con que se firma la app: sin ella no se puede actualizar la del celular).
param([switch]$Simular, [switch]$Todo, [switch]$Cortafuegos)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot

$rutas = @('target', 'android\build', 'android\app\build', 'android\.gradle', 'android\.kotlin',
    'android\app\src\main\jniLibs')
if ($Todo) {
    $rutas += @('android-ndk', 'android-cmake', 'cmake', 'gradle', 'gradle-dist', 'cargo', 'vbcable', 'descarga' |
        ForEach-Object { ".entorno\$_" })
    $rutas += '.venv'
}
$rutas = @($rutas | ForEach-Object { Join-Path $raiz $_ })
# Temporales de las pruebas, solo los de nombre propio.
$rutas += @(Get-ChildItem -LiteralPath $env:TEMP -Force -Filter 'rustwaves-*' | ForEach-Object FullName)
$rutas += @('rw-cargo.lock', 'rw-cargo.toml', 'rw-pc.toml' | ForEach-Object { Join-Path $env:TEMP $_ })

# Cuanto pesa, y si por dentro hay un enlace a otra parte.
function Get-Peso([string]$ruta) {
    $bytes = [long]0
    $enlace = $false
    $pila = New-Object System.Collections.Generic.Stack[object]
    $pila.Push((Get-Item -LiteralPath $ruta -Force))
    while ($pila.Count) {
        $uno = $pila.Pop()
        if ($uno.Attributes -band [IO.FileAttributes]::ReparsePoint) { $enlace = $true; continue }
        if ($uno.PSIsContainer) { foreach ($h in Get-ChildItem -LiteralPath $uno.FullName -Force) { $pila.Push($h) } }
        else { $bytes += $uno.Length }
    }
    [pscustomobject]@{ Bytes = $bytes; Enlace = $enlace }
}

# Lo que corre desde el proyecto, o lo usa (el demonio de Gradle es un java de fuera).
$abiertos = @(Get-CimInstance Win32_Process | Where-Object {
        $_.ExecutablePath -like "$raiz\*" -or ($_.Name -eq 'java.exe' -and $_.CommandLine -like "*$raiz\.entorno\*")
    } | ForEach-Object { "$($_.Name) ($($_.ProcessId))" })
if ($abiertos) {
    $aviso = "Cierra antes: $($abiertos -join ', ')"
    if ($Simular) { $aviso } else { throw $aviso }
}

# Las huellas de lo armado y su programa: firmar-version.ps1 los pide, y solo se rehacen empaquetando otra vez.
$guardado = @('target\paquete\armado.txt', 'target\paquete\release\rustwaves.exe' | ForEach-Object { Join-Path $raiz $_ } |
    Where-Object { Test-Path -LiteralPath $_ } | ForEach-Object { [pscustomobject]@{ Ruta = $_; Bytes = [IO.File]::ReadAllBytes($_) } })

$total = [long]0
foreach ($ruta in $rutas) {
    if (-not (Test-Path -LiteralPath $ruta)) { continue }
    $peso = Get-Peso $ruta
    if ($peso.Enlace) { "SE DEJA (tiene un enlace a otra carpeta): $ruta"; continue }
    '{0,8:N0} MB  {1}' -f ($peso.Bytes / 1MB), $ruta
    if (-not $Simular) { Remove-Item -LiteralPath $ruta -Recurse -Force }
    $total += $peso.Bytes
}
foreach ($g in $guardado) {
    if (-not $Simular) {
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $g.Ruta) | Out-Null
        [IO.File]::WriteAllBytes($g.Ruta, $g.Bytes)
    }
    "Se conserva: $($g.Ruta)"
}
'{0}: {1:N1} GB' -f $(if ($Simular) { 'Liberaria' } else { 'Liberado' }), ($total / 1GB)

if ($Cortafuegos) {
    # Las de target\ y dist\ salen de probar; la del programa instalado es de Archivos de programa y no se toca.
    $filtros = @(Get-NetFirewallApplicationFilter | Where-Object { $_.Program -like "$raiz\*" })
    $sobran = @($filtros | Get-NetFirewallRule)
    if (-not $sobran) { 'Cortafuegos: no hay reglas de esta carpeta' }
    foreach ($f in $filtros) { "Regla: $($f.Program)" }
    if ($sobran -and -not $Simular) {
        $sobran | Remove-NetFirewallRule
        "Reglas quitadas: $($sobran.Count)"
    }
}

# Las temporales a mano piden su acta antes de borrarse.
$tmp = 'D:\RustWaves-tmp'
if ((Test-Path -LiteralPath $tmp) -and (Get-ChildItem -LiteralPath $tmp -Force)) { "Revisar a mano (piden acta): $tmp" }
$disco = (Get-Item -LiteralPath $raiz).PSDrive
'Libres en {0}: {1:N1} GB' -f $disco.Name, ((Get-PSDrive $disco.Name).Free / 1GB)
if ($Simular) { 'Simulacion: no se borro nada' }
