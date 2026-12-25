# Cuida la memoria de la PC mientras trabajan los agentes.
#   -Antes N : dice si hay N GB libres para empezar algo pesado (salida 0, si; 1, no).
#   -Seguir  : mira cada 15 s. Si queda poca memoria o hay demasiados programas de
#              trabajo, cierra solo los de D:\RustWaves-tmp (navegadores sin ventana
#              y emulador de solo lectura) y termina con salida 2.
# Nunca toca un programa que no sea de ese trabajo.
param(
    [double]$Antes = 0,
    [switch]$Seguir,
    [double]$MinLibre = 6,
    [int]$MaxNavegadores = 16,
    [int]$Minutos = 90,
    [switch]$Simular
)
$ErrorActionPreference = 'Stop'
$marca = 'RustWaves-tmp[\\/]'

function Get-Libre { [math]::Round((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1MB, 1) }

function Get-Trabajo {
    Get-CimInstance Win32_Process | Where-Object {
        ($_.Name -in 'chrome.exe', 'msedge.exe' -and $_.CommandLine -match $marca) -or
        ($_.Name -match '^qemu-system' -and $_.CommandLine -match '-read-only')
    }
}

if ($Antes -gt 0) {
    $libre = Get-Libre
    $emulador = @(Get-Trabajo | Where-Object Name -match '^qemu').Count
    "Libres: $libre GB (se piden $Antes). Emuladores de trabajo abiertos: $emulador."
    exit [int]($libre -lt $Antes)
}

if (-not $Seguir) { "Usa -Antes GB o -Seguir."; exit 1 }

$fin = (Get-Date).AddMinutes($Minutos)
$menor = 999.0
$mayor = 0
while ((Get-Date) -lt $fin) {
    $libre = Get-Libre
    $suyos = @(Get-Trabajo)
    $navegadores = @($suyos | Where-Object Name -notmatch '^qemu').Count
    $menor = [math]::Min($menor, $libre)
    $mayor = [math]::Max($mayor, $navegadores)
    if ($libre -lt $MinLibre -or $navegadores -gt $MaxNavegadores) {
        "$(Get-Date -Format HH:mm:ss) FRENO: $libre GB libres, $navegadores procesos de navegador, $($suyos.Count) programas de trabajo."
        foreach ($p in $suyos) {
            if ($Simular) { "Cerraria $($p.ProcessId) $($p.Name)" }
            else { Stop-Process -Id $p.ProcessId -Force -Confirm:$false -ErrorAction SilentlyContinue }
        }
        exit 2
    }
    Start-Sleep -Seconds 15
}
"Fin sin frenos. Lo menos libre: $menor GB. Lo mas abierto: $mayor procesos de navegador."
