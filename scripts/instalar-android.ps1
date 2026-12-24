# Instala en .entorno (sin tocar el sistema) el NDK, Ninja y Gradle, desde las
# fuentes oficiales y comprobando la suma de cada uno. Agrega el objetivo de
# Rust para el celular. Con -Simular solo dice lo que haria.
param([switch]$Simular)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'entorno.ps1')
$local = Join-Path (Split-Path -Parent $PSScriptRoot) '.entorno'
$google = 'https://dl.google.com/android/repository'

$paquetes = @(
    @{ Nombre = 'NDK 28.2.13676358'; Url = "$google/android-ndk-r28c-windows.zip"; Algo = 'SHA1'
       Suma = '086bba43ff2f5eb0e387b15c8278bb4e0d89ba1d'; Destino = 'android-ndk'; Testigo = 'source.properties' }
    @{ Nombre = 'CMake 4.1.2 del SDK (Ninja)'; Url = "$google/cmake-4.1.2-windows.zip"; Algo = 'SHA1'
       Suma = '06bc3fe29aa49297dcc11a2ffe3a999445df05ae'; Destino = 'android-cmake'; Testigo = 'bin\ninja.exe' }
    @{ Nombre = 'Gradle 9.6.0'; Url = 'https://services.gradle.org/distributions/gradle-9.6.0-bin.zip'; Algo = 'SHA256'
       Suma = 'bbaeb2fef8710818cf0e261201dab964c572f92b942812df0c3620d62a529a01'; Destino = 'gradle-dist'; Testigo = 'bin\gradle.bat' }
)

foreach ($p in $paquetes) {
    $destino = Join-Path $local $p.Destino
    if (Test-Path -LiteralPath (Join-Path $destino $p.Testigo)) { "$($p.Nombre): ya esta"; continue }
    if ($Simular) { "$($p.Nombre): bajaria $($p.Url) a $destino"; continue }
    $zip = Join-Path $local ([IO.Path]::GetFileName($p.Url))
    $temporal = "$destino.tmp"
    "$($p.Nombre): bajando..."
    curl.exe -sSfL -o $zip $p.Url
    if ($LASTEXITCODE -ne 0) { throw "no se pudo bajar $($p.Url)" }
    $suma = (Get-FileHash -LiteralPath $zip -Algorithm $p.Algo).Hash
    if ($suma -ne $p.Suma) { Remove-Item -LiteralPath $zip; throw "$($p.Nombre): la suma no coincide ($suma)" }
    if (Test-Path -LiteralPath $temporal) { Remove-Item -LiteralPath $temporal -Recurse -Force }
    New-Item -ItemType Directory -Path $temporal | Out-Null
    tar.exe -xf $zip -C $temporal
    if ($LASTEXITCODE -ne 0) { throw "no se pudo descomprimir $zip" }
    # Algunos vienen dentro de una carpeta unica y otros sueltos.
    $dentro = @(Get-ChildItem -LiteralPath $temporal)
    $origen = if ($dentro.Count -eq 1 -and $dentro[0].PSIsContainer) { $dentro[0].FullName } else { $temporal }
    Move-Item -LiteralPath $origen -Destination $destino
    if (Test-Path -LiteralPath $temporal) { Remove-Item -LiteralPath $temporal -Recurse -Force }
    Remove-Item -LiteralPath $zip
    "$($p.Nombre): instalado"
}

if (@(rustup target list --installed) -contains 'aarch64-linux-android') { 'Rust arm64: ya esta' }
elseif ($Simular) { 'Rust arm64: haria rustup target add aarch64-linux-android' }
else {
    rustup target add aarch64-linux-android
    if ($LASTEXITCODE -ne 0) { throw 'rustup no pudo agregar el objetivo' }
}
