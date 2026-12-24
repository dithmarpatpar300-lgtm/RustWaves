# Baja CMake portatil (publicado por Kitware) a .entorno\cmake, comprobando su
# huella. No toca el sistema: para quitarlo basta borrar esa carpeta.
param([switch]$Simular)
$ErrorActionPreference = 'Stop'
# Version y huella fijas. Para subir de version, cambiar las dos a la vez.
$Version = '4.5.2'
$esperada = '146CB18047DB605762C0AC1297FC52236D6D03AC0B866A40BBD680534D96D01D'
$raiz = Split-Path -Parent $PSScriptRoot
$destino = Join-Path $raiz '.entorno\cmake'
if (Test-Path (Join-Path $destino 'bin\cmake.exe')) { "Ya esta: $destino"; exit 0 }
$nombre = "cmake-$Version-windows-x86_64.zip"
$base = "https://github.com/Kitware/CMake/releases/download/v$Version"
if ($Simular) { "Bajaria $base/$nombre a $destino"; exit 0 }

$tmp = Join-Path $raiz '.entorno\descarga'
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$zip = Join-Path $tmp $nombre
Invoke-WebRequest "$base/$nombre" -OutFile $zip -UserAgent 'generic-client'
$real = (Get-FileHash $zip -Algorithm SHA256).Hash
if ($real -ne $esperada) { throw "La huella no coincide: no se instala." }
Expand-Archive -Path $zip -DestinationPath $tmp
Move-Item (Join-Path $tmp "cmake-$Version-windows-x86_64") $destino
Remove-Item -LiteralPath $tmp -Recurse -Force
"CMake $Version en $destino (huella $real)"
