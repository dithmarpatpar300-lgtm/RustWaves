# Arma los dos instaladores en dist\ y anota sus huellas. No instala nada.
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

if ($Simular) {
    "Version $version. Haria:"
    ' 1. Compilar rustwaves.exe (release).'
    ' 2. Comprimirlo y compilar setup-rustwaves.exe con el dentro.'
    ' 3. Armar setup-rustwaves.msi.'
    " 4. Dejar ambos y SHA256SUMS.txt en $dist" + $(if (Test-Path -LiteralPath $dist) { ' (ya existe: se reemplazan).' } else { '.' })
    exit 0
}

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
    $exe = Join-Path $dist 'setup-rustwaves.exe'
    $msi = Join-Path $dist 'setup-rustwaves.msi'
    Copy-Item -LiteralPath (Join-Path $release 'setup-rustwaves.exe') -Destination $exe -Force
    $trabajo = Join-Path $release 'msi'
    & (Join-Path $PSScriptRoot 'armar-msi.ps1') -Programa $programa -Salida $msi -Version $version -Trabajo $trabajo

    $huellas = foreach ($f in $exe, $msi, $programa) {
        '{0}  {1}' -f (Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash.ToLowerInvariant(), (Split-Path -Leaf $f)
    }
    Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt') -Value $huellas -Encoding ascii
    Get-ChildItem -LiteralPath $dist | ForEach-Object { '{0,-22} {1,10:N0} bytes' -f $_.Name, $_.Length }
}
finally { Pop-Location }
