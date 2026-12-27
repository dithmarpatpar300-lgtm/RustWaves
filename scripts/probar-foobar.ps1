# Prueba que la cancion de foobar2000 se mueve a donde se pide, con una copia
# portatil y pistas de silencio: no toca el foobar2000 de nadie. Unos 20 s.
#   .\scripts\probar-foobar.ps1
#   .\scripts\probar-foobar.ps1 -Simular   # dice lo que haria
param([string]$De = 'C:\Program Files\foobar2000', [switch]$Simular)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
$copia = "D:\RustWaves-tmp\$(Get-Date -Format 'yyyy-MM-dd')-foobar-$PID"
if ($Simular) { "copiaria $De a $copia, lo abriria minimizado con silencio, moveria la cancion y lo borraria"; exit 0 }
if (Test-Path -LiteralPath $copia) { throw "ya existe $copia" }
. (Join-Path $PSScriptRoot 'entorno.ps1')
Set-Location $raiz
cargo test -p pc --lib --no-run 2>&1 | Select-String '^error|Finished' | ForEach-Object Line
Copy-Item -LiteralPath $De -Destination $copia -Recurse
$foobar = $null
try {
    New-Item "$copia\portable_mode_enabled" -ItemType File | Out-Null
    foreach ($s in 60, 287) {
        $n = 8000 * 2 * $s
        $w = [IO.BinaryWriter]::new([IO.File]::Create("$copia\$s.wav"))
        $texto = { param($t) $w.Write([Text.Encoding]::ASCII.GetBytes($t)) }
        & $texto 'RIFF'; $w.Write([int](36 + $n)); & $texto 'WAVEfmt '; $w.Write(16)
        $w.Write([int16]1); $w.Write([int16]1); $w.Write(8000); $w.Write(16000); $w.Write([int16]2); $w.Write([int16]16)
        & $texto 'data'; $w.Write([int]$n); $w.Write([byte[]]::new($n)); $w.Close()
    }
    foreach ($s in 60, 287) {
        $foobar = Start-Process "$copia\foobar2000.exe" -ArgumentList '/play', "`"$copia\$s.wav`"" -PassThru -WindowStyle Minimized
        Start-Sleep 4
        $env:FOOBAR = "$($foobar.Id)"
        "pista de $s s"
        cargo test -p pc --lib -- --ignored --nocapture de_verdad_va_a_donde_se_le_pide 2>&1 |
            Select-String '->|leer:|^error|panicked|sin |test result' | ForEach-Object Line
        [void]$foobar.CloseMainWindow()
        if (-not $foobar.WaitForExit(3000)) { $foobar.Kill(); $foobar.WaitForExit() }
    }
}
finally {
    if ($foobar -and -not $foobar.HasExited) { $foobar.Kill(); $foobar.WaitForExit() }
    Start-Sleep -Milliseconds 300
    Remove-Item -LiteralPath $copia -Recurse
    "borrada $copia`: $(-not (Test-Path -LiteralPath $copia))"
}
