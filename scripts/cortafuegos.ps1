# Deja las reglas del cortafuegos de rustwaves.exe solo para redes privadas.
# No crea reglas nuevas. Cambiar pide administrador; con -Simular solo dice lo que haria.
param([switch]$Simular)
$ErrorActionPreference = 'Stop'
$programa = Join-Path (Split-Path -Parent $PSScriptRoot) 'target\release\rustwaves.exe'

$reglas = @(Get-NetFirewallApplicationFilter | Where-Object { $_.Program -eq $programa } |
    Get-NetFirewallRule | Where-Object { $_.Direction -eq 'Inbound' -and $_.Action -eq 'Allow' })
if (-not $reglas) { "No hay reglas de entrada para $programa"; return }

$sobran = @($reglas | Where-Object { "$($_.Profile)" -ne 'Private' })
if (-not $sobran) { "Ya estaban solo en redes privadas ($($reglas.Count) reglas)"; return }
foreach ($r in $sobran) { "$($r.DisplayName): $($r.Profile) -> Private" }
if ($Simular) { 'Simulacion: no se cambio nada'; return }

$sobran | Set-NetFirewallRule -Profile Private
"Cambiadas: $($sobran.Count)"
