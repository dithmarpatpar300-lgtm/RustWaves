# Firma la app del celular con tu llave y la deja en dist\rustwaves.apk.
# Antes: scripts\compilar-movil.ps1 -Apk -Release
#   .\scripts\firmar-apk.ps1 -Simular   # dice lo que haria
# La primera vez crea la llave. La contraseña la pide Java en esta consola: no
# se guarda en ningun archivo. Sin la llave o sin la contraseña no se puede
# actualizar la app ya instalada: guarda copia de las dos fuera de esta PC.
param([switch]$Simular)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'entorno.ps1')
$raiz = Split-Path -Parent $PSScriptRoot
$entrada = Join-Path $raiz 'android\app\build\outputs\apk\release\app-release-unsigned.apk'
$dist = Join-Path $raiz 'dist'
$salida = Join-Path $dist 'rustwaves.apk'
# Fuera del proyecto: ninguna limpieza la alcanza.
$llave = Join-Path $env:USERPROFILE 'RustWaves-firma\rustwaves.jks'

if (-not (Test-Path -LiteralPath $entrada)) { throw 'falta la app sin firmar: .\scripts\compilar-movil.ps1 -Apk -Release' }
$firmador = Get-ChildItem -LiteralPath (Join-Path $env:ANDROID_HOME 'build-tools') -Directory |
    Sort-Object { [version]$_.Name } | Select-Object -Last 1 | ForEach-Object { Join-Path $_.FullName 'apksigner.bat' }
$keytool = Join-Path $env:JAVA_HOME 'bin\keytool.exe'

if ($Simular) {
    if (Test-Path -LiteralPath $llave) { "Llave: ya esta en $llave" } else { "Crearia la llave en $llave" }
    "Firmaria $entrada"
    "Dejaria $salida y su huella en SHA256SUMS.txt"
    exit 0
}

if (-not (Test-Path -LiteralPath $llave)) {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $llave) | Out-Null
    'Se crea la llave de firma. Escribe una contraseña nueva (6 caracteres o mas), dos veces.'
    & $keytool -genkeypair -keystore $llave -alias rustwaves -keyalg RSA -keysize 4096 -validity 10000 -dname 'CN=RustWaves'
    if ($LASTEXITCODE -ne 0) { throw 'no se creo la llave' }
}

New-Item -ItemType Directory -Force -Path $dist | Out-Null
'Escribe la contraseña de la llave.'
& $firmador sign --ks $llave --ks-key-alias rustwaves --v4-signing-enabled false --out $salida $entrada
if ($LASTEXITCODE -ne 0) { throw 'no se pudo firmar' }
& $firmador verify --print-certs $salida
if ($LASTEXITCODE -ne 0) { throw 'la firma no se comprueba' }

$sumas = Join-Path $dist 'SHA256SUMS.txt'
$lineas = @()
if (Test-Path -LiteralPath $sumas) { $lineas = @(Get-Content -LiteralPath $sumas | Where-Object { $_ -notmatch '\srustwaves\.apk$' }) }
$lineas += '{0}  rustwaves.apk' -f (Get-FileHash -LiteralPath $salida -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -LiteralPath $sumas -Value $lineas -Encoding ascii
# Un version.txt firmado antes anunciaria la app anterior.
Remove-Item -LiteralPath (Join-Path $dist 'version.txt') -Force -ErrorAction SilentlyContinue
"Listo: $salida"
"Llave: $llave  (guarda una copia fuera de esta PC)"
