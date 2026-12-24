# Rehace THIRD-PARTY-NOTICES.txt con las licencias de lo que va dentro de los
# programas. Lee las bibliotecas ya bajadas; no baja nada. Se corre al cambiar
# Cargo.lock.
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'entorno.ps1')
$raiz = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $raiz

$paquetes = @{}
foreach ($destino in 'x86_64-pc-windows-msvc', 'x86_64-unknown-linux-gnu', 'aarch64-linux-android') {
    $m = cargo metadata --format-version 1 --locked --offline --filter-platform $destino | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'cargo metadata fallo' }
    $usados = @{}
    foreach ($n in $m.resolve.nodes) { $usados[$n.id] = $true }
    foreach ($p in $m.packages) { if ($p.source -and $usados[$p.id]) { $paquetes["$($p.name) $($p.version)"] = $p } }
}

# Cada texto distinto sale una vez, con las bibliotecas que lo traen.
$textos = [ordered]@{}
$sinTexto = @()
foreach ($nombre in ($paquetes.Keys | Sort-Object)) {
    $carpeta = Split-Path -Parent $paquetes[$nombre].manifest_path
    $archivos = @(Get-ChildItem -LiteralPath $carpeta -File -Recurse -Depth 4 | Where-Object {
            $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE|OFL|UFL)' -and $_.Extension -notin '.rs', '.py'
        } | Sort-Object FullName)
    if (-not $archivos) { $sinTexto += $nombre; continue }
    foreach ($a in $archivos) {
        $texto = ([IO.File]::ReadAllText($a.FullName) -replace "`r`n", "`n").Trim()
        if (-not $texto) { continue }
        if (-not $textos.Contains($texto)) { $textos[$texto] = [Collections.Generic.List[string]]::new() }
        if (-not $textos[$texto].Contains($nombre)) { $textos[$texto].Add($nombre) }
    }
}

$raya = '=' * 78
$s = [Text.StringBuilder]::new()
[void]$s.AppendLine('RustWaves uses these open source libraries. Each keeps its own license.')
[void]$s.AppendLine('RustWaves usa estas bibliotecas libres. Cada una conserva su licencia.')
[void]$s.AppendLine("`nRust libraries (name, version, license, source):`n")
foreach ($nombre in ($paquetes.Keys | Sort-Object)) {
    $p = $paquetes[$nombre]
    [void]$s.AppendLine("  $nombre  |  $($p.license)  |  $($p.repository)")
}
[void]$s.AppendLine("`nThe Rust standard library (MIT or Apache-2.0): https://github.com/rust-lang/rust")
[void]$s.AppendLine("`nOn Android, also: com.google.android.gms:play-services-code-scanner 16.1.0 with its")
[void]$s.AppendLine('Google Play services dependencies (Android SDK terms,')
[void]$s.AppendLine('https://developer.android.com/studio/terms) and AndroidX (Apache-2.0).')
if ($sinTexto) {
    [void]$s.AppendLine("`nNo license file in the package (the license in the list applies):`n  $($sinTexto -join "`n  ")")
}
foreach ($texto in $textos.Keys) {
    [void]$s.AppendLine("`n$raya`nFrom: $($textos[$texto] -join ', ')`n$raya`n")
    [void]$s.AppendLine($texto)
}
[IO.File]::WriteAllText((Join-Path $raiz 'THIRD-PARTY-NOTICES.txt'), ($s.ToString() -replace "`r`n", "`n"))
"{0} bibliotecas, {1} textos de licencia, {2} sin archivo" -f $paquetes.Count, $textos.Count, $sinTexto.Count
