# Escribe y firma dist\version.txt, el archivo que anuncia la version, y lo
# comprueba con el mismo codigo y claves que el programa. Va despues de armar
# (empaquetar.ps1) y firmar la app (firmar-apk.ps1), y sube con los demas
# archivos al borrador del Release ANTES de publicarlo (un Release publicado ya
# no cambia).
#   .\scripts\firmar-version.ps1            # con la clave 1
#   .\scripts\firmar-version.ps1 -Clave 2   # con la de reserva
#   .\scripts\firmar-version.ps1 -Simular   # dice lo que haria y lo que falta
# La contrasena de la clave la pide OpenSSL y la escribe quien publica.
# -ClavesDePrueba es para ensayar: pide -Dist, -Carpeta y -Armado aparte.
param([switch]$Simular, [ValidateSet(1, 2)][int]$Clave = 1, [string]$Dist, [string]$Carpeta, [string]$Armado, [string[]]$ClavesDePrueba)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
$buenas = Join-Path $env:USERPROFILE 'RustWaves-firma'
if ($ClavesDePrueba) {
    if (-not $Dist -or -not $Carpeta -or -not $Armado) { throw 'un ensayo pide -Dist, -Carpeta y -Armado aparte' }
    foreach ($r in $Dist, $Carpeta) {
        $entera = [IO.Path]::GetFullPath($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($r)) + '\'
        foreach ($protegida in $raiz, $buenas) {
            if ($entera.StartsWith("$protegida\", [StringComparison]::OrdinalIgnoreCase)) { throw "un ensayo no puede usar $r" }
        }
    }
}
if (-not $Dist) { $Dist = Join-Path $raiz 'dist' }
if (-not $Carpeta) { $Carpeta = $buenas }
if (-not $Armado) { $Armado = Join-Path $raiz 'target\paquete\armado.txt' }
$openssl = Join-Path $env:ProgramFiles 'Git\ucrt64\bin\openssl.exe'
$privada = Join-Path $Carpeta "version-$Clave.pem"
$salida = Join-Path $Dist 'version.txt'
$fuente = Join-Path $raiz 'crates\novedad\src\claves.rs'

$version = ([regex]'(?m)^version = "([^"]+)"').Match((Get-Content -Raw -LiteralPath (Join-Path $raiz 'Cargo.toml'))).Groups[1].Value
$android = ([regex]'versionCode = (\d+)').Match((Get-Content -Raw -LiteralPath (Join-Path $raiz 'android\app\build.gradle.kts'))).Groups[1].Value
if (-not $version -or -not $android) { throw 'no se encontro la version o el versionCode' }
. (Join-Path $PSScriptRoot 'entorno.ps1')

# Lo que la app actualiza sola: el instalador, la portable y Android.
$archivos = 'setup-rustwaves.exe', 'RustWaves-portable-x64.zip', 'rustwaves.apk'
$notas = Get-Content -Encoding UTF8 -LiteralPath (Join-Path $raiz 'docs\releases\notas-version.txt') |
    Where-Object { $_ -match '^(es|en) \S' } | ForEach-Object { "nota $_" }

# Todo tiene que ser de esta version: un Release publicado ya no se corrige.
$problemas = @()
$faltan = $archivos | Where-Object { -not (Test-Path -LiteralPath (Join-Path $Dist $_)) }
if ($faltan) { $problemas += "faltan en ${Dist}: $($faltan -join ', ')" }
if (-not (Test-Path -LiteralPath $privada)) { $problemas += "falta $privada (scripts\claves-version.ps1)" }
if (-not $ClavesDePrueba -and (Get-Content -Raw -LiteralPath $fuente) -notmatch 'CLAVES[^=]*= Some\(') {
    $problemas += 'el programa no tiene claves (scripts\claves-version.ps1)'
}
if (-not (Test-Path -LiteralPath $Armado)) { $problemas += "falta $Armado (scripts\empaquetar.ps1)" }
else {
    $hecho = @(Get-Content -LiteralPath $Armado)
    if ($hecho -notcontains "version $version") { $problemas += "lo armado no es la $version" }
    if ($hecho -notcontains "claves $((Get-FileHash -LiteralPath $fuente -Algorithm SHA256).Hash.ToLower())") {
        $problemas += 'las claves cambiaron despues de armar: vuelve a empaquetar.ps1'
    }
    foreach ($nombre in 'setup-rustwaves.exe', 'RustWaves-portable-x64.zip') {
        $ruta = Join-Path $Dist $nombre
        if ((Test-Path -LiteralPath $ruta) -and $hecho -notcontains "$((Get-FileHash -LiteralPath $ruta -Algorithm SHA256).Hash.ToLower())  $nombre") {
            $problemas += "$nombre no es el que dejo empaquetar.ps1"
        }
    }
}
$apk = Join-Path $Dist 'rustwaves.apk'
if (Test-Path -LiteralPath $apk) {
    $aapt = Get-ChildItem -LiteralPath (Join-Path $env:ANDROID_HOME 'build-tools') -Directory |
        Sort-Object { [version]$_.Name } | Select-Object -Last 1 | ForEach-Object { Join-Path $_.FullName 'aapt2.exe' }
    $app = (& $aapt dump badging $apk 2>$null | Select-Object -First 1)
    if ($app -notmatch "versionCode='$android' versionName='$([regex]::Escape($version))'") {
        $problemas += "rustwaves.apk no es la $version (Android $android): $app"
    }
}

# Lo que se reparte lleva dentro las dos claves con que comprobara la version
# siguiente. Uno armado con otras (un ensayo) no podria actualizarse nunca.
if ($ClavesDePrueba) { $publicas = $ClavesDePrueba }
else {
    $publicas = [regex]::Matches((Get-Content -Raw -LiteralPath $fuente), '\[((?:0x[0-9a-f]{2}, ){31}0x[0-9a-f]{2})\]') |
        ForEach-Object { $_.Groups[1].Value -replace '0x|, ', '' }
}
# Sin las dos, las comprobaciones de abajo darian por bueno cualquier cosa.
if (@($publicas | Where-Object { $_ -match '^[0-9a-f]{64}$' } | Sort-Object -Unique).Count -ne 2) {
    $problemas += "no se leyeron las dos claves de $fuente"
}
# Y la direccion de publicar: un ensayo apunta a otra y no volveria a enterarse.
$direccion = ([regex]'VERSION_TXT: &str =\s*"([^"]+)"').Match(
    (Get-Content -Raw -LiteralPath (Join-Path $raiz 'crates\novedad\src\memoria.rs'))).Groups[1].Value
if (-not $direccion) { $problemas += 'no se leyo la direccion de publicar' }
$latin = [Text.Encoding]::GetEncoding(28591)
function Test-Publicar([byte[]]$contenido) {
    $texto = $latin.GetString($contenido)
    if ($texto.IndexOf($direccion, [StringComparison]::Ordinal) -lt 0) { return $false }
    foreach ($hex in $publicas) {
        $bytes = [byte[]]($hex -split '(..)' -ne '' | ForEach-Object { [Convert]::ToByte($_, 16) })
        if ($texto.IndexOf($latin.GetString($bytes), [StringComparison]::Ordinal) -lt 0) { return $false }
    }
    $true
}

$programa = Join-Path (Split-Path -Parent $Armado) 'release\rustwaves.exe'
if (-not (Test-Path -LiteralPath $programa)) { $problemas += "falta $programa (scripts\empaquetar.ps1)" }
else {
    $huella = "$((Get-FileHash -LiteralPath $programa -Algorithm SHA256).Hash.ToLower())  rustwaves.exe"
    if ((Test-Path -LiteralPath $Armado) -and @(Get-Content -LiteralPath $Armado) -notcontains $huella) {
        $problemas += 'release\rustwaves.exe no es el que dejo empaquetar.ps1'
    }
    if (-not (Test-Publicar ([IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $programa))))) {
        $problemas += 'rustwaves.exe no lleva dentro las claves y la direccion de publicar: vuelve a empaquetar.ps1'
    }
}
if (Test-Path -LiteralPath $apk) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $apk))
    try {
        $nativa = $zip.GetEntry('lib/arm64-v8a/librustwaves.so')
        $contenido = New-Object IO.MemoryStream
        if ($nativa) { $flujo = $nativa.Open(); $flujo.CopyTo($contenido); $flujo.Dispose() }
    }
    finally { $zip.Dispose() }
    if (-not (Test-Publicar $contenido.ToArray())) {
        $problemas += 'rustwaves.apk no lleva dentro las claves y la direccion de publicar: compilar-movil.ps1 -Apk -Release y firmar-apk.ps1'
    }
}

if ($Simular) {
    "Version $version (Android $android), clave $Clave."
    $problemas
    "Haria $salida con: $($archivos -join ', ') y $(@($notas).Count) notas."
    exit 0
}
if ($problemas) { throw ($problemas -join "`n") }

$lineas = @('rustwaves-version 1', "version $version", "fecha $(Get-Date -Format 'yyyy-MM-dd')", "android $android") + @($notas)
$lineas += foreach ($nombre in $archivos) {
    $ruta = Join-Path $Dist $nombre
    "archivo $nombre $((Get-Item -LiteralPath $ruta).Length) $((Get-FileHash -LiteralPath $ruta -Algorithm SHA256).Hash.ToLower())"
}
$cuerpo = ($lineas -join "`n") + "`n"

# Hasta que se compruebe no se llama version.txt, y el anterior ya no vale.
$nuevo = "$salida.nuevo"
$mensaje = [IO.Path]::GetTempFileName()
$firma = [IO.Path]::GetTempFileName()
Remove-Item -LiteralPath $salida -Force -ErrorAction SilentlyContinue
try {
    [IO.File]::WriteAllText($mensaje, "RustWaves version.txt`n$cuerpo")
    & $openssl pkeyutl -sign -rawin -inkey $privada -in $mensaje -out $firma
    if ($LASTEXITCODE -ne 0) { throw 'no se pudo firmar' }
    $hex = -join ([IO.File]::ReadAllBytes($firma) | ForEach-Object { '{0:x2}' -f $_ })
    [IO.File]::WriteAllText($nuevo, "rustwaves-firma 1 $Clave $hex`n$cuerpo")
    Push-Location -LiteralPath $raiz
    try {
        & cargo run --quiet --locked -p novedad --example comprobar -- $nuevo $Dist @ClavesDePrueba
        if ($LASTEXITCODE -ne 0) { throw 'el archivo firmado no pasa la comprobacion' }
    }
    finally { Pop-Location }
    Move-Item -LiteralPath $nuevo -Destination $salida -Force
}
finally { Remove-Item -LiteralPath $mensaje, $firma, $nuevo -Force -ErrorAction SilentlyContinue }
"Listo: $salida"
