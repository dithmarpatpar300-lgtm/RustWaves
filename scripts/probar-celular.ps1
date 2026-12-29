# Compila las pruebas del celular (android\app\src\test) y las corre. Son
# programas sueltos, sin JUnit ni emulador: cada uno acaba en «bien» o falla.
#   .\scripts\probar-celular.ps1            todas
#   .\scripts\probar-celular.ps1 Captura    solo las que empiezan asi
param([string]$Cual = '')
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'entorno.ps1')
$java = Join-Path $env:JAVA_HOME 'bin\java.exe'
$android = Join-Path $raiz 'android'

Push-Location $android
try {
    $salida = & .\gradlew.bat --no-daemon --offline compileDebugKotlin 2>&1 | ForEach-Object { "$_" }
    if ($LASTEXITCODE) { $salida | Select-String '^e:|BUILD' | ForEach-Object Line; throw 'la app no compila' }
} finally { Pop-Location }

$app = Join-Path $android 'app\build\intermediates\built_in_kotlinc\debug\compileDebugKotlin\classes'
if (-not (Test-Path -LiteralPath $app)) { throw "no esta la app compilada en $app" }
$libs = (Get-ChildItem (Join-Path $raiz '.entorno\gradle-dist') -Recurse -Filter 'kotlin-compiler-embeddable*.jar' | Select-Object -First 1).DirectoryName
$base = @(Get-ChildItem $libs -Filter 'kotlin-stdlib*.jar' | ForEach-Object FullName)
$base += (Get-ChildItem (Join-Path $env:ANDROID_HOME 'platforms') -Recurse -Filter 'android.jar' | Select-Object -Last 1).FullName
$pruebas = @(Get-ChildItem (Join-Path $android 'app\src\test\java\pe\rustwaves') -Filter '*Prueba.kt' | Where-Object { $_.BaseName -like "$Cual*" })
if (-not $pruebas) { throw "ninguna prueba empieza por $Cual" }

# La de emparejar trae su propio `Nativo` y otros de mentira, que taparian los
# de verdad a las demas: se compila aparte.
$clases = Join-Path $env:TEMP 'rustwaves-pruebas-celular'
Remove-Item -LiteralPath $clases -Recurse -Force -ErrorAction SilentlyContinue
try {
    $dichos = $pruebas | Group-Object { if ($_.BaseName -eq 'EmparejarPrueba') { 'emparejar' } else { 'juntas' } } | ForEach-Object {
        $suyas = Join-Path $clases $_.Name
        # friend-paths: las pruebas ven lo `internal` de la app, como si fueran de ella.
        & $java -cp "$libs\*" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler -no-stdlib -no-reflect -nowarn "-Xfriend-paths=$app" `
            -cp (($base + $app) -join ';') -d $suyas $_.Group.FullName 2>&1 | Where-Object { "$_" -notmatch '^WARNING:' } | Out-Host
        if ($LASTEXITCODE) { throw 'las pruebas no compilan' }
        $_.Group | ForEach-Object { [pscustomobject]@{ Nombre = $_.BaseName; Ruta = (@($suyas, $app) + $base + "$libs\*") -join ';' } }
    } | ForEach-Object -ThrottleLimit 4 -Parallel {
        $dicho = & $using:java -cp $_.Ruta "pe.rustwaves.$($_.Nombre)Kt" 2>&1 | ForEach-Object { "$_" }
        [pscustomobject]@{ Nombre = $_.Nombre; Mal = [bool]$LASTEXITCODE; Dicho = $dicho | Select-Object -Last 8 }
    } | Sort-Object Nombre
} finally { Remove-Item -LiteralPath $clases -Recurse -Force -ErrorAction SilentlyContinue }

foreach ($d in $dichos) { if ($d.Mal) { "MAL   $($d.Nombre)"; $d.Dicho } else { "bien  $($d.Nombre)" } }
$mal = @($dichos | Where-Object Mal)
if ($mal) { throw "fallaron: $($mal.Nombre -join ', ')" }
"$(@($dichos).Count) pruebas bien"
