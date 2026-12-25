# Compila la parte en Rust para el celular (arm64) y, con -Apk, arma la app.
# Antes: scripts\instalar-android.ps1
# Con -Release la app sale sin modo de depuracion y sin firmar (la firma
# scripts\firmar-apk.ps1); sin el, la de pruebas.
param([switch]$Apk, [switch]$Release)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'entorno.ps1')
$raiz = Split-Path -Parent $PSScriptRoot
$local = Join-Path $raiz '.entorno'
$ndk = Join-Path $local 'android-ndk'
$bin = Join-Path $ndk 'toolchains\llvm\prebuilt\windows-x86_64\bin'
if (-not (Test-Path -LiteralPath $bin)) { throw 'falta el NDK: scripts\instalar-android.ps1' }

$env:ANDROID_NDK_HOME = $ndk
$env:ANDROID_PLATFORM = 'android-29'
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = Join-Path $bin 'aarch64-linux-android29-clang.cmd'
$env:CC_aarch64_linux_android = Join-Path $bin 'aarch64-linux-android29-clang.cmd'
$env:CXX_aarch64_linux_android = Join-Path $bin 'aarch64-linux-android29-clang++.cmd'
$env:AR_aarch64_linux_android = Join-Path $bin 'llvm-ar.exe'
# Al final: solo se quiere su Ninja; el CMake es el fijado por el proyecto.
$env:Path = "$env:Path;$(Join-Path $local 'android-cmake\bin')"

Set-Location $raiz
# Lo que se publica nunca lleva la direccion ni las claves de un ensayo.
if ($Release) { Remove-Item Env:RUSTWAVES_ENSAYO_URL, Env:RUSTWAVES_ENSAYO_CLAVES -ErrorAction SilentlyContinue }
cargo build --locked -p movil --release --target aarch64-linux-android
if ($LASTEXITCODE -ne 0) { throw 'no compilo para el celular' }
$destino = Join-Path $raiz 'android\app\src\main\jniLibs\arm64-v8a'
New-Item -ItemType Directory -Force -Path $destino | Out-Null
Copy-Item -LiteralPath (Join-Path $raiz 'target\aarch64-linux-android\release\librustwaves.so') -Destination $destino -Force

if ($Apk) {
    Set-Location (Join-Path $raiz 'android')
    .\gradlew.bat --no-daemon $(if ($Release) { 'assembleRelease' } else { 'assembleDebug' })
    if ($LASTEXITCODE -ne 0) { throw 'no se armo la app' }
}
