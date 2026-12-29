# Arma lo que necesita celular.ps1 para medir con una PC de mentira:
#   - la app de una version, como se publica (release, no depurable), con otro nombre
#     (pe.rustwaves.medir) y una sola linea de mas que empareja sin camara. Se firma con
#     la llave de pruebas de Android, nunca con la de publicar.
#   - pc-de-prueba.exe, la otra punta: sin ventana, sin sonido y sin tocar el disco.
#
#   .\laboratorio\medir\celular-armar.ps1 -Simular
#   .\laboratorio\medir\celular-armar.ps1                      # lo ultimo guardado en git
#   .\laboratorio\medir\celular-armar.ps1 -Version v0.7.0      # otra version, para comparar
#
# La parte en Rust sale de -Nativo: un .apk ya armado o un librustwaves.so. Por omision es la
# publicada (dist\rustwaves.apk), y solo si el Rust de -Version es el mismo que el de esa
# etiqueta: si cambio, hay que compilarla (scripts\compilar-movil.ps1) y darla. De un .so suelto
# no se puede saber de que codigo sale: quien lo da responde por el.
# Lo que lleva queda en el nombre del .apk y en su .txt, que celular.ps1 copia al resumen.
# No toca android\ ni target\: trabaja en una copia dentro de -Carpeta. Compila de a uno:
# espera su turno. Tarda de 2 a 5 minutos la primera vez.
param(
    [string]$Version = 'HEAD',
    [string]$Nativo,
    [ValidateSet('Todo', 'App', 'Pc')][string]$Que = 'Todo',
    [string]$Carpeta = 'D:\RustWaves-tmp\2026-12-28-coordinador-medir-071\celular',
    [switch]$Simular)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$turno = 'D:\RustWaves-tmp\compila.turno'

function Invoke-Orden([string]$programa, [string[]]$argumentos) {
    & $programa @argumentos
    if ($LASTEXITCODE -ne 0) { throw "$programa $argumentos fallo" }
}
function Set-Texto([string]$ruta, [string]$patron, [string]$nuevo) {
    $texto = [IO.File]::ReadAllText($ruta)
    if ([regex]::Matches($texto, $patron).Count -ne 1) { throw "no se encontro una sola vez '$patron' en $ruta" }
    [IO.File]::WriteAllText($ruta, ([regex]$patron).Replace($texto, $nuevo.Replace('$', '$$')))
}

$corto = git -C $raiz rev-parse --short "$Version^{commit}"
if ($LASTEXITCODE -ne 0) { throw "git no conoce $Version" }
$gradle = (git -C $raiz show "${corto}:android/app/build.gradle.kts") -join "`n"
if ($gradle -notmatch 'versionName = "([^"]+)"') { throw 'no se encontro la version de la app' }
$numero = $Matches[1]
if ($Que -ne 'Pc') {
    if ($Nativo) { $origen = "dada con -Nativo, sin comprobar que sea de este codigo: $Nativo" }
    else {
        $Nativo = Join-Path $raiz 'dist\rustwaves.apk'
        $etiqueta = "v$numero"
        git -C $raiz rev-parse --verify --quiet "$etiqueta^{commit}" | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "la $numero no esta publicada: compila la parte en Rust de $corto y dala con -Nativo" }
        # Los numeros de version pueden ser iguales y el codigo no.
        git -C $raiz diff --quiet $etiqueta $corto -- crates Cargo.toml Cargo.lock
        if ($LASTEXITCODE -ne 0) { throw "el Rust de $corto no es el de ${etiqueta}: compilalo y dalo con -Nativo, o se mediria el viejo" }
        $origen = "la publicada, y el Rust de $corto es el mismo que el de $etiqueta"
    }
    if (-not (Test-Path -LiteralPath $Nativo)) { throw "falta $Nativo (di otro con -Nativo)" }
    if ($Nativo -like '*.apk') {
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $paquete = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $Nativo).ProviderPath)
        try {
            $abierto = $paquete.GetEntry('lib/arm64-v8a/librustwaves.so').Open()
            try { $huella = (Get-FileHash -InputStream $abierto).Hash.ToLower() } finally { $abierto.Dispose() }
        }
        finally { $paquete.Dispose() }
    }
    else { $huella = (Get-FileHash -LiteralPath $Nativo).Hash.ToLower() }
    # Con la huella en el nombre, dos partes en Rust del mismo codigo no se pisan.
    $salida = Join-Path $Carpeta "rustwaves-medir-$numero-$corto-$($huella.Substring(0, 8)).apk"
}
$pc = Join-Path $Carpeta 'pc-de-prueba.exe'
if ($Simular) {
    if ($Que -ne 'Pc') { "Armaria $salida, la $numero de $corto, con la parte en Rust de $Nativo ($origen)" }
    if ($Que -ne 'App') { "Compilaria $pc" }
    exit 0
}

. (Join-Path $raiz 'scripts\entorno.ps1')
New-Item -ItemType Directory -Force -Path $Carpeta | Out-Null
$tools = Get-ChildItem -LiteralPath (Join-Path $env:ANDROID_HOME 'build-tools') -Directory |
    Sort-Object { [version]$_.Name } | Select-Object -Last 1 -ExpandProperty FullName

$mio = $false
while (-not $mio) {
    try { New-Item -ItemType Directory -Path $turno -ErrorAction Stop | Out-Null; $mio = $true }
    catch { if (-not (Test-Path -LiteralPath $turno)) { throw }; Start-Sleep -Seconds 2 }
}
try {
    if ($Que -ne 'App') {
        $env:CARGO_TARGET_DIR = Join-Path $Carpeta 'objetivo'
        # No es lo que se mide: basta con que sea release.
        Invoke-Orden 'cargo' @('build', '--release', '-j', '4', '--locked', '--manifest-path', (Join-Path $PSScriptRoot 'pc-de-prueba\Cargo.toml'))
        Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\pc-de-prueba.exe') -Destination $pc -Force
        "Listo: $pc"
    }
    if ($Que -ne 'Pc') {
        $fuente = Join-Path $Carpeta "fuente-$corto"
        if (-not (Test-Path -LiteralPath $fuente)) {
            New-Item -ItemType Directory -Force -Path $fuente | Out-Null
            $zip = "$fuente.zip"
            Invoke-Orden 'git' @('-C', $raiz, 'archive', '--format=zip', "--output=$zip", $corto, 'android')
            Expand-Archive -LiteralPath $zip -DestinationPath $fuente
            Remove-Item -LiteralPath $zip
            $app = Join-Path $fuente 'android\app'
            # Lo unico que cambia: el nombre, para que conviva con la de verdad, y la linea que empareja.
            Set-Texto "$app\build.gradle.kts" 'applicationId = "pe\.rustwaves"' "applicationId = `"pe.rustwaves.medir`""
            Set-Texto "$app\src\main\AndroidManifest.xml" 'android:label="RustWaves"\s+android:theme' "android:label=`"RustWaves medir`"`n        android:theme"
            Set-Texto "$app\src\main\java\pe\rustwaves\Pantalla.kt" 'private fun recibir\(pide: Intent\) \{' `
                "private fun recibir(pide: Intent) {`n        pide.getStringExtra(`"medir`")?.let { return Enlace.emparejar(this, it) }"
        }
        $libs = Join-Path $fuente 'android\app\src\main\jniLibs\arm64-v8a'
        New-Item -ItemType Directory -Force -Path $libs | Out-Null
        $so = Join-Path $libs 'librustwaves.so'
        if ($Nativo -like '*.apk') {
            $dice = & (Join-Path $tools 'aapt2.exe') dump badging $Nativo | Select-Object -First 1
            if ($dice -notmatch "versionName='$([regex]::Escape($numero))'") { throw "$Nativo no es la ${numero}: $dice" }
            $paquete = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $Nativo).ProviderPath)
            try { [IO.Compression.ZipFileExtensions]::ExtractToFile($paquete.GetEntry('lib/arm64-v8a/librustwaves.so'), $so, $true) }
            finally { $paquete.Dispose() }
        }
        else { Copy-Item -LiteralPath $Nativo -Destination $so -Force }

        Push-Location -LiteralPath (Join-Path $fuente 'android')
        try { Invoke-Orden '.\gradlew.bat' @('--no-daemon', '--offline', '-q', 'assembleRelease') } finally { Pop-Location }
        $firma = @('sign', '--ks', (Join-Path $env:ANDROID_USER_HOME 'debug.keystore'), '--ks-pass', 'pass:android',
            '--ks-key-alias', 'androiddebugkey', '--v4-signing-enabled', 'false', '--out', $salida,
            (Join-Path $fuente 'android\app\build\outputs\apk\release\app-release-unsigned.apk'))
        Invoke-Orden (Join-Path $tools 'apksigner.bat') $firma
        Set-Content -LiteralPath "$salida.txt" -Encoding utf8 -Value "codigo de Android: $corto ($Version al armarla)", "parte en Rust ${huella}: $origen"
        "Listo: $salida"
    }
}
finally {
    Remove-Item -LiteralPath $turno -ErrorAction SilentlyContinue
    Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
}
exit 0
