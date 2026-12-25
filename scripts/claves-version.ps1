# Crea las dos claves que firman las versiones (la 1 de siempre y la 2 de
# reserva) y anota sus publicas en el programa. Las contrasenas las escribe
# quien publica. Con claves ya anotadas no crea ni cambia nada.
#   .\scripts\claves-version.ps1            # crea y anota
#   .\scripts\claves-version.ps1 -Simular   # dice lo que haria
# -Prueba crea claves sin contrasena, solo fuera del proyecto y de las buenas.
param([switch]$Simular, [string]$Carpeta, [string]$Destino, [switch]$Prueba)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
$buenas = Join-Path $env:USERPROFILE 'RustWaves-firma'
if ($Prueba) {
    if (-not $Carpeta -or -not $Destino) { throw '-Prueba pide -Carpeta y -Destino aparte' }
    foreach ($r in $Carpeta, $Destino) {
        $entera = [IO.Path]::GetFullPath($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($r)) + '\'
        foreach ($protegida in $raiz, $buenas) {
            if ($entera.StartsWith("$protegida\", [StringComparison]::OrdinalIgnoreCase)) { throw "una prueba no puede usar $r" }
        }
    }
}
if (-not $Carpeta) { $Carpeta = $buenas }
if (-not $Destino) { $Destino = Join-Path $raiz 'crates\novedad\src\claves.rs' }
$openssl = Join-Path $env:ProgramFiles 'Git\ucrt64\bin\openssl.exe'
if (-not (Test-Path -LiteralPath $openssl)) { throw "falta $openssl (viene con Git para Windows)" }

# Cambiar una clave anotada dejaria a las copias instaladas sin poder actualizarse.
if ((Test-Path -LiteralPath $Destino) -and (Get-Content -Raw -LiteralPath $Destino) -match 'CLAVES[^=]*= Some\(') {
    "Ya hay claves anotadas en ${Destino}: no se crea ni se cambia nada."
    'Para estrenar otras hay que dejar CLAVES en None a mano; las copias ya instaladas no las conoceran.'
    exit 0
}
# Con la publica basta para anotar: la privada puede estar guardada en otro sitio.
$faltan = 1, 2 | Where-Object { -not (Test-Path -LiteralPath (Join-Path $Carpeta "version-$_.pem")) -and -not (Test-Path -LiteralPath (Join-Path $Carpeta "version-$_.pub")) }
if ($Simular) {
    "Carpeta: $Carpeta"
    if ($faltan) { "Crearia: " + (($faltan | ForEach-Object { "version-$_.pem" }) -join ', ') } else { 'No crearia ninguna clave: ya estan.' }
    "Anotaria las publicas en $Destino"
    exit 0
}

New-Item -ItemType Directory -Force -Path $Carpeta | Out-Null
foreach ($n in 1, 2) {
    $privada = Join-Path $Carpeta "version-$n.pem"
    $publica = Join-Path $Carpeta "version-$n.pub"
    if ($n -in $faltan) {
        $cifrado = @(); if (-not $Prueba) { $cifrado = @('-aes-256-cbc') }
        Write-Host "Clave $n$(if ($n -eq 2) { ' (la de reserva)' }): escribe una contrasena dos veces."
        Write-Host 'Que sea larga (16 caracteres o mas, por ejemplo cuatro palabras).'
        & $openssl genpkey -algorithm ed25519 @cifrado -out $privada -outpubkey $publica
        if ($LASTEXITCODE -ne 0) { Remove-Item -LiteralPath $privada, $publica -Force -ErrorAction SilentlyContinue; throw "no se creo la clave $n" }
    }
    elseif (-not (Test-Path -LiteralPath $publica)) {
        & $openssl pkey -in $privada -pubout -out $publica
        if ($LASTEXITCODE -ne 0) { throw "no se pudo leer la publica de la clave $n" }
    }
}

# Los 32 bytes de la publica son los ultimos de su forma DER.
$filas = foreach ($n in 1, 2) {
    $base = (Get-Content -LiteralPath (Join-Path $Carpeta "version-$n.pub") | Where-Object { $_ -notmatch '^-' }) -join ''
    $der = [Convert]::FromBase64String($base)
    '    [' + (($der[($der.Length - 32)..($der.Length - 1)] | ForEach-Object { '0x{0:x2}' -f $_ }) -join ', ') + '],'
}
$texto = @(
    '// Las dos claves publicas que firman las versiones. Lo escribe'
    '// scripts\claves-version.ps1; las privadas no salen de la PC de quien publica.'
    '// `None` mientras no se hayan creado: entonces no hay nada que buscar.'
    ''
    '#[rustfmt::skip]'
    'pub static CLAVES: Option<[[u8; 32]; 2]> = Some(['
    $filas
    ']);'
) -join "`n"
[IO.File]::WriteAllText($Destino, "$texto`n")
"Listo: publicas anotadas en $Destino. Guardalas en git y lleva version-2.pem y su contrasena a otro sitio."
