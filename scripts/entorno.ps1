# Entorno aislado de RustWaves. Cargar con punto:  . .\scripts\entorno.ps1
# Cambia variables solo en este proceso: no toca el usuario ni el sistema.
$raiz = Split-Path -Parent $PSScriptRoot
$local = Join-Path $raiz '.entorno'
foreach ($s in 'cargo', 'gradle', 'android') { New-Item -ItemType Directory -Force -Path (Join-Path $local $s) | Out-Null }

$env:CARGO_HOME = Join-Path $local 'cargo'
$env:GRADLE_USER_HOME = Join-Path $local 'gradle'
$env:ANDROID_USER_HOME = Join-Path $local 'android'
# Si el SDK no esta ahi (otra maquina, compilacion automatica), se respeta el que venga.
$sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk'
if (Test-Path -LiteralPath $sdk) { $env:ANDROID_HOME = $sdk }
$jbr = 'C:\Program Files\Android\Android Studio\jbr'
if (Test-Path -LiteralPath $jbr) { $env:JAVA_HOME = $jbr }
# Que rustup no descargue nada por su cuenta: instalar lo decide la persona.
$env:RUSTUP_AUTO_INSTALL = '0'
$env:RUSTWAVES_TMP ='D:\RustWaves-tmp'
# CMake portatil (scripts\instalar-cmake.ps1).
$cmake = Join-Path $local 'cmake\bin'
if ((Test-Path -LiteralPath $cmake) -and ($env:Path -notlike "*$cmake*")) { $env:Path = "$cmake;$env:Path" }
