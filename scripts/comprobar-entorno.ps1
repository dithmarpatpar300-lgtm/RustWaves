# Solo lectura: dice que hay y que falta para construir RustWaves. No instala nada.
. (Join-Path $PSScriptRoot 'entorno.ps1')
function Show-Item([string]$nombre, [bool]$ok, [string]$detalle) {
    '{0,-28} {1,-5} {2}' -f $nombre, $(if ($ok) { 'OK' } else { 'FALTA' }), $detalle
}
$r = (rustc --version 2>$null)
Show-Item 'Rust' ([bool]$r) "$r"
Show-Item 'Java (Android Studio)' ([bool]$env:JAVA_HOME) "$env:JAVA_HOME"
Show-Item 'SDK de Android' (Test-Path -LiteralPath $env:ANDROID_HOME) $env:ANDROID_HOME
$ndk = Join-Path (Split-Path -Parent $PSScriptRoot) '.entorno\android-ndk\source.properties'
Show-Item 'NDK de Android' (Test-Path -LiteralPath $ndk) 'Rust en el celular (scripts\instalar-android.ps1)'
Show-Item 'adb' (Test-Path -LiteralPath (Join-Path $env:ANDROID_HOME 'platform-tools\adb.exe')) 'instalar y ver registros'
$destinos = @(rustup target list --installed 2>$null)
Show-Item 'Rust para Android (arm64)' ($destinos -contains 'aarch64-linux-android') 'aarch64-linux-android'
Show-Item 'CMake' ([bool](Get-Command cmake -ErrorAction SilentlyContinue)) 'compila Opus'
$sonido = @(Get-CimInstance Win32_SoundDevice -ErrorAction SilentlyContinue | Where-Object { $_.Name -match 'CABLE|VB-Audio|VoiceMeeter' })
Show-Item 'Cable virtual de audio' ($sonido.Count -gt 0) (($sonido | ForEach-Object { $_.Name }) -join ', ')
exit 0
