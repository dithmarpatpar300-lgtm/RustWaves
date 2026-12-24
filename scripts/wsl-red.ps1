# Deja WSL visible en la red local, para probar RustWaves de Linux con el celular,
# y lo deshace. Pone la red de WSL en modo espejo y abre solo el puerto UDP 47800.
#   .\scripts\wsl-red.ps1 -Simular
#   .\scripts\wsl-red.ps1            # pide permiso de administrador para el puerto
#   .\scripts\wsl-red.ps1 -Quitar
param([switch]$Quitar, [switch]$Simular)
$ErrorActionPreference = 'Stop'
$config = Join-Path $env:USERPROFILE '.wslconfig'
$copia = "$config.antes-de-rustwaves"
$marca = '# RustWaves: puesto por scripts\wsl-red.ps1'
$regla = 'RustWaves-WSL'
$maquina = '{40E0AC32-46A5-438A-A0B2-2B479E8F2E90}'

function Invoke-ComoAdmin([string]$orden) {
    $p = Start-Process powershell.exe -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList `
        '-NoProfile', '-Command', "`$ErrorActionPreference='Stop'; try { $orden; exit 0 } catch { exit 1 }"
    if ($p.ExitCode -ne 0) { throw 'no se pudo cambiar el cortafuegos de WSL' }
}

function Test-Regla {
    [bool](Get-NetFirewallHyperVRule -Name $regla -ErrorAction SilentlyContinue)
}

$texto = if (Test-Path -LiteralPath $config) { Get-Content -Raw -LiteralPath $config } else { $null }
$nuestro = $texto -and $texto.Contains($marca)

if ($Quitar) {
    if ($Simular) {
        "Quitaria la regla $regla (hay: $(Test-Regla))"
        if ($nuestro) { if (Test-Path -LiteralPath $copia) { "Devolveria $config" } else { "Borraria $config" } }
        else { "$config no lo puso este guion: no se toca" }
        exit 0
    }
    if (Test-Regla) { Invoke-ComoAdmin "Remove-NetFirewallHyperVRule -Name '$regla'" }
    if ($nuestro) {
        if (Test-Path -LiteralPath $copia) { Move-Item -LiteralPath $copia -Destination $config -Force }
        else { Remove-Item -LiteralPath $config }
    }
    wsl.exe --shutdown
    "Quitado. Regla: $(Test-Regla). .wslconfig: $(Test-Path -LiteralPath $config)"
    exit 0
}

$espejo = $texto -and $texto -match '(?im)^\s*networkingMode\s*=\s*mirrored'
if (-not $espejo -and $texto -and $texto -match '(?im)^\s*networkingMode\s*=') {
    throw "$config ya pide otro modo de red: cambialo a mano"
}
if ($Simular) {
    if ($espejo) { 'El modo espejo ya esta puesto' } else { "Pondria networkingMode=mirrored en $config y reiniciaria WSL" }
    if (Test-Regla) { "La regla $regla ya esta" } else { "Crearia la regla $regla (UDP 47800, solo hacia WSL), como administrador" }
    exit 0
}
if (-not (Test-Regla)) {
    Invoke-ComoAdmin ("New-NetFirewallHyperVRule -Name '$regla' -DisplayName 'RustWaves en WSL' -Direction Inbound " +
        "-VMCreatorId '$maquina' -Protocol UDP -LocalPorts 47800")
}
if (-not $espejo) {
    if ($null -ne $texto) { Copy-Item -LiteralPath $config -Destination $copia -Force }
    $nuevo = if ($texto -and $texto -match '(?im)^\s*\[wsl2\]') {
        $texto -replace '(?im)^(\s*\[wsl2\][^\r\n]*)', "`$1`r`n$marca`r`nnetworkingMode=mirrored"
    }
    else { "$texto`r`n[wsl2]`r`n$marca`r`nnetworkingMode=mirrored`r`n".TrimStart() }
    Set-Content -LiteralPath $config -Value $nuevo -Encoding ascii
    wsl.exe --shutdown
}
"Listo. Regla: $(Test-Regla). Modo espejo puesto en $config"
