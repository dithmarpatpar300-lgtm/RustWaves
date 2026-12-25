# Arma los dos instaladores y los dos .zip en dist\ y anota sus huellas. No instala nada.
#   .\scripts\empaquetar.ps1            # arma
#   .\scripts\empaquetar.ps1 -Simular   # dice lo que haria
param([switch]$Simular)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
$dist = Join-Path $raiz 'dist'
# Carpeta propia: asi se arma aunque haya un RustWaves abierto desde target\release.
$objetivo = Join-Path $raiz 'target\paquete'
$release = Join-Path $objetivo 'release'
$version = ([regex]'(?m)^version = "([^"]+)"').Match((Get-Content -Raw -LiteralPath (Join-Path $raiz 'Cargo.toml'))).Groups[1].Value
if (-not $version) { throw 'no se encontro la version en Cargo.toml' }

# La app de Android lleva la misma version, y su numero de compilacion sube en
# cada una: con uno igual o menor, el celular no la instala.
$gradle = 'android/app/build.gradle.kts'
$app = Get-Content -Raw -LiteralPath (Join-Path $raiz $gradle)
if (([regex]'versionName = "([^"]+)"').Match($app).Groups[1].Value -ne $version) { throw "versionName de $gradle no es $version" }
$codigo = [int]([regex]'versionCode = (\d+)').Match($app).Groups[1].Value
$anterior = & git -C $raiz tag --list 'v*' --sort=-v:refname | Where-Object { $_ -ne "v$version" } | Select-Object -First 1
if ($anterior) {
    $antes = (& git -C $raiz show "${anterior}:$gradle") -join "`n"
    if ($codigo -le [int]([regex]'versionCode = (\d+)').Match($antes).Groups[1].Value) { throw "versionCode no subio desde $anterior" }
}

# Sin claves, o con unas que no estan en git, saldria un programa que nunca
# podria actualizarse.
$claves = 'crates/novedad/src/claves.rs'
$sinClaves = $null
if ((Get-Content -Raw -LiteralPath (Join-Path $raiz $claves)) -notmatch 'CLAVES[^=]*= Some\(') {
    $sinClaves = 'faltan las claves de las versiones: scripts\claves-version.ps1'
}
elseif (& git -C $raiz status --porcelain -- $claves) { $sinClaves = "$claves tiene cambios sin guardar en git" }

# VB-CABLE va dentro de los .zip tal como lo entrega VB-Audio: tiene que ser el
# mismo archivo que el instalador comprueba.
$cable = Join-Path $raiz '.entorno\vbcable\VBCABLE_Driver_Pack46.zip'
$anotada = ([regex]'pub const CABLE: Descarga[\s\S]*?huella: \[([^\]]+)\]').Match(
    (Get-Content -Raw -LiteralPath (Join-Path $raiz 'crates\pc\src\instalar\mod.rs'))).Groups[1].Value
$anotada = -join ([regex]::Matches($anotada, '0x([0-9a-fA-F]{2})') | ForEach-Object { $_.Groups[1].Value })
if ($anotada.Length -ne 64) { throw 'no se encontro la huella de VB-CABLE en instalar/mod.rs' }
if (-not (Test-Path -LiteralPath $cable)) { throw "falta $cable (se baja de https://vb-audio.com/Cable/)" }
if ((Get-FileHash -LiteralPath $cable -Algorithm SHA256).Hash -ne $anotada) { throw "$cable no es el archivo anotado" }

if ($Simular) {
    "Version $version. Haria:"
    if ($sinClaves) { " (hoy no armaria: $sinClaves)" }
    ' 1. Compilar rustwaves.exe (release).'
    ' 2. Comprimirlo y compilar setup-rustwaves.exe con el dentro.'
    ' 3. Armar setup-rustwaves.msi.'
    ' 4. Armar RustWaves-windows-x64.zip y RustWaves-portable-x64.zip con VB-CABLE.'
    " 5. Dejar todo y SHA256SUMS.txt en $dist" + $(if (Test-Path -LiteralPath $dist) { ' (ya existe: se reemplazan).' } else { '.' })
    exit 0
}
if ($sinClaves) { throw $sinClaves }

. (Join-Path $PSScriptRoot 'entorno.ps1')
function Invoke-Cargo([string[]]$argumentos) {
    & cargo @argumentos --target-dir $objetivo
    if ($LASTEXITCODE -ne 0) { throw "cargo $argumentos fallo" }
}
Push-Location -LiteralPath $raiz
try {
    $programa = Join-Path $release 'rustwaves.exe'
    $paquete = Join-Path $release 'rustwaves.paq'
    Remove-Item Env:RUSTWAVES_PAQUETE -ErrorAction SilentlyContinue
    # Lo que se publica nunca lleva la direccion ni las claves de un ensayo.
    Remove-Item Env:RUSTWAVES_ENSAYO_URL, Env:RUSTWAVES_ENSAYO_CLAVES -ErrorAction SilentlyContinue
    Invoke-Cargo build, --release, --locked, -p, pc, --bin, rustwaves
    Invoke-Cargo build, --release, --locked, -p, paquete, --bin, empaquetar
    & (Join-Path $release 'empaquetar.exe') $programa $paquete
    if ($LASTEXITCODE -ne 0) { throw 'no se pudo hacer el paquete' }
    try {
        $env:RUSTWAVES_PAQUETE = $paquete
        Invoke-Cargo build, --release, --locked, -p, paquete, --bin, setup-rustwaves
    }
    finally { Remove-Item Env:RUSTWAVES_PAQUETE -ErrorAction SilentlyContinue }

    New-Item -ItemType Directory -Force -Path $dist | Out-Null
    # Si algo falla a medias, que no queden huellas ni .zip de la vez anterior.
    # Tampoco el version.txt firmado, que ya no corresponderia a lo que sale.
    $armado = Join-Path $objetivo 'armado.txt'
    @('SHA256SUMS.txt', 'version.txt', 'RustWaves-windows-x64.zip', 'RustWaves-portable-x64.zip' |
            ForEach-Object { Join-Path $dist $_ }) + $armado | Where-Object { Test-Path -LiteralPath $_ } |
        ForEach-Object { Remove-Item -LiteralPath $_ -Force }
    $exe = Join-Path $dist 'setup-rustwaves.exe'
    $msi = Join-Path $dist 'setup-rustwaves.msi'
    Copy-Item -LiteralPath (Join-Path $release 'setup-rustwaves.exe') -Destination $exe -Force
    $trabajo = Join-Path $release 'msi'
    & (Join-Path $PSScriptRoot 'armar-msi.ps1') -Programa $programa -Salida $msi -Version $version -Trabajo $trabajo

    # Los .zip: el instalador o el programa suelto, VB-CABLE y como usarlos.
    $zips = foreach ($z in @(
            @{ Nombre = 'RustWaves-windows-x64.zip'; Programa = $exe; Leeme = 'LEEME-instalar.txt' },
            @{ Nombre = 'RustWaves-portable-x64.zip'; Programa = $programa; Leeme = 'LEEME-portable.txt' })) {
        $carpeta = Join-Path $release "zips\$($z.Nombre)"
        if (Test-Path -LiteralPath $carpeta) { Remove-Item -LiteralPath $carpeta -Recurse -Force }
        New-Item -ItemType Directory -Force -Path $carpeta | Out-Null
        Copy-Item -LiteralPath $z.Programa, $cable -Destination $carpeta
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot "paquete\$($z.Leeme)") -Destination (Join-Path $carpeta 'LEEME.txt')
        if ($z.Leeme -eq 'LEEME-portable.txt') {
            Set-Content -LiteralPath (Join-Path $carpeta 'portable.txt') -Value 'RustWaves portable' -Encoding ascii
        }
        $salida = Join-Path $dist $z.Nombre
        Compress-Archive -LiteralPath (Get-ChildItem -LiteralPath $carpeta).FullName -DestinationPath $salida -Force
        $salida
    }

    # La app ya firmada conserva su huella.
    $apk = @(Join-Path $dist 'rustwaves.apk' | Where-Object { Test-Path -LiteralPath $_ })
    $huellas = foreach ($f in @($exe, $msi, $programa) + $zips + $apk) {
        '{0}  {1}' -f (Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash.ToLowerInvariant(), (Split-Path -Leaf $f)
    }
    Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt') -Value $huellas -Encoding ascii
    # Con que se armo: firmar-version.ps1 no firma otra cosa.
    $con = (Get-FileHash -LiteralPath (Join-Path $raiz $claves) -Algorithm SHA256).Hash.ToLower()
    Set-Content -LiteralPath $armado -Value (@("version $version", "claves $con") + $huellas) -Encoding ascii
    Get-ChildItem -LiteralPath $dist | ForEach-Object { '{0,-28} {1,10:N0} bytes' -f $_.Name, $_.Length }
}
finally { Pop-Location }
