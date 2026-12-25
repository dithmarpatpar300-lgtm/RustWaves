# Arma setup-rustwaves.msi con lo que Windows ya trae: Windows Installer y makecab.
# Instala solo el programa y su acceso en el menu Inicio. Lo usa empaquetar.ps1.
#   .\scripts\armar-msi.ps1 -Programa <rustwaves.exe> -Salida <archivo.msi> -Version 0.1.0 -Trabajo <carpeta vacia>
param(
    [Parameter(Mandatory)][string]$Programa,
    [Parameter(Mandatory)][string]$Salida,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$Trabajo
)
$ErrorActionPreference = 'Stop'

# No cambian nunca: con ellas Windows reconoce que es el mismo producto y las mismas piezas.
$familia = '{8B1C6E0A-5F2D-4B77-9C41-2E6D0A7B3F15}'
$piezaPrograma = '{3D9A2C71-0E4B-4A86-8F5C-61B7D2E9A0C4}'
$piezaMarca = '{F4072B9E-6A13-4C58-B0D7-9E21C8A45D36}'

function Invoke-Com($objeto, [string]$metodo, [object[]]$con) {
    # COM no entiende el envoltorio de PowerShell (p. ej. el texto que da Join-Path): se quita.
    if ($con) { $con = [object[]]@(foreach ($c in $con) { if ($c -is [psobject]) { $c.psobject.BaseObject } else { $c } }) }
    $objeto.GetType().InvokeMember($metodo, [System.Reflection.BindingFlags]::InvokeMethod, $null, $objeto, $con)
}
function Set-ComPropiedad($objeto, [string]$nombre, [object[]]$con) {
    [void]$objeto.GetType().InvokeMember($nombre, [System.Reflection.BindingFlags]::SetProperty, $null, $objeto, $con)
}
function New-Guid2 { '{' + [guid]::NewGuid().ToString().ToUpperInvariant() + '}' }

New-Item -ItemType Directory -Force -Path $Trabajo | Out-Null
$clave = 'rustwaves.exe'
Copy-Item -LiteralPath $Programa -Destination (Join-Path $Trabajo $clave) -Force
$cab = Join-Path $Trabajo 'programa.cab'
& "$env:SystemRoot\System32\makecab.exe" /D CompressionType=LZX /D CompressionMemory=21 (Join-Path $Trabajo $clave) $cab | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'makecab no pudo comprimir el programa' }

if (Test-Path -LiteralPath $Salida) { Remove-Item -LiteralPath $Salida -Force }
$instalador = New-Object -ComObject WindowsInstaller.Installer
$base = Invoke-Com $instalador 'OpenDatabase' @($Salida, 3)

function Invoke-Sql([string]$orden) {
    $vista = Invoke-Com $base 'OpenView' @($orden)
    [void](Invoke-Com $vista 'Execute' $null)
    [void](Invoke-Com $vista 'Close' $null)
}
# Las tablas de texto van en la pagina 1252, para los acentos.
Set-Content -LiteralPath (Join-Path $Trabajo '_ForceCodepage.idt') -Value "`r`n`r`n1252`t_ForceCodepage" -Encoding ascii
[void](Invoke-Com $base 'Import' @($Trabajo, '_ForceCodepage.idt'))

function New-Tabla([string]$nombre, [string]$columnas, [string]$llave) {
    Invoke-Sql "CREATE TABLE ``$nombre`` ($columnas PRIMARY KEY $llave)"
}
function Add-Fila([string]$tabla, [System.Collections.Specialized.OrderedDictionary]$valores) {
    $columnas = ($valores.Keys | ForEach-Object { "``$_``" }) -join ', '
    $datos = ($valores.Values | ForEach-Object { if ($_ -is [int]) { "$_" } else { "'$_'" } }) -join ', '
    Invoke-Sql "INSERT INTO ``$tabla`` ($columnas) VALUES ($datos)"
}

New-Tabla 'Property' '`Property` CHAR(72) NOT NULL, `Value` LONGCHAR NOT NULL LOCALIZABLE' '`Property`'
New-Tabla 'Directory' '`Directory` CHAR(72) NOT NULL, `Directory_Parent` CHAR(72), `DefaultDir` CHAR(255) NOT NULL LOCALIZABLE' '`Directory`'
New-Tabla 'Component' '`Component` CHAR(72) NOT NULL, `ComponentId` CHAR(38), `Directory_` CHAR(72) NOT NULL, `Attributes` SHORT NOT NULL, `Condition` CHAR(255), `KeyPath` CHAR(72)' '`Component`'
New-Tabla 'Feature' '`Feature` CHAR(38) NOT NULL, `Feature_Parent` CHAR(38), `Title` CHAR(64) LOCALIZABLE, `Description` CHAR(255) LOCALIZABLE, `Display` SHORT, `Level` SHORT NOT NULL, `Directory_` CHAR(72), `Attributes` SHORT NOT NULL' '`Feature`'
New-Tabla 'FeatureComponents' '`Feature_` CHAR(38) NOT NULL, `Component_` CHAR(72) NOT NULL' '`Feature_`, `Component_`'
New-Tabla 'File' '`File` CHAR(72) NOT NULL, `Component_` CHAR(72) NOT NULL, `FileName` CHAR(255) NOT NULL LOCALIZABLE, `FileSize` LONG NOT NULL, `Version` CHAR(72), `Language` CHAR(20), `Attributes` SHORT, `Sequence` SHORT NOT NULL' '`File`'
New-Tabla 'Media' '`DiskId` SHORT NOT NULL, `LastSequence` SHORT NOT NULL, `DiskPrompt` CHAR(64) LOCALIZABLE, `Cabinet` CHAR(255), `VolumeLabel` CHAR(32), `Source` CHAR(72)' '`DiskId`'
New-Tabla 'Shortcut' '`Shortcut` CHAR(72) NOT NULL, `Directory_` CHAR(72) NOT NULL, `Name` CHAR(128) NOT NULL LOCALIZABLE, `Component_` CHAR(72) NOT NULL, `Target` CHAR(72) NOT NULL, `Arguments` CHAR(255), `Description` CHAR(255) LOCALIZABLE, `Hotkey` SHORT, `Icon_` CHAR(72), `IconIndex` SHORT, `ShowCmd` SHORT, `WkDir` CHAR(72)' '`Shortcut`'
New-Tabla 'Registry' '`Registry` CHAR(72) NOT NULL, `Root` SHORT NOT NULL, `Key` CHAR(255) NOT NULL LOCALIZABLE, `Name` CHAR(255) LOCALIZABLE, `Value` LONGCHAR LOCALIZABLE, `Component_` CHAR(72) NOT NULL' '`Registry`'
New-Tabla 'AppSearch' '`Property` CHAR(72) NOT NULL, `Signature_` CHAR(72) NOT NULL' '`Property`, `Signature_`'
New-Tabla 'RegLocator' '`Signature_` CHAR(72) NOT NULL, `Root` SHORT NOT NULL, `Key` CHAR(255) NOT NULL, `Name` CHAR(255), `Type` SHORT' '`Signature_`'
New-Tabla 'LaunchCondition' '`Condition` CHAR(255) NOT NULL, `Description` CHAR(255) NOT NULL LOCALIZABLE' '`Condition`'
New-Tabla 'Upgrade' '`UpgradeCode` CHAR(38) NOT NULL, `VersionMin` CHAR(20), `VersionMax` CHAR(20), `Language` CHAR(255), `Attributes` LONG NOT NULL, `Remove` CHAR(255), `ActionProperty` CHAR(72) NOT NULL' '`UpgradeCode`, `VersionMin`, `VersionMax`, `Language`, `Attributes`'

# Idioma 0: los mensajes propios de Windows Installer salen en el idioma del sistema.
foreach ($p in @(
        @('ProductCode', (New-Guid2)), @('ProductName', 'RustWaves'), @('ProductVersion', $Version),
        @('Manufacturer', 'RustWaves'), @('ProductLanguage', '0'), @('UpgradeCode', $familia),
        @('ALLUSERS', '1'), @('ARPNOMODIFY', '1'), @('SecureCustomProperties', 'ANTERIOR;POSTERIOR'))) {
    Add-Fila 'Property' ([ordered]@{ Property = $p[0]; Value = $p[1] })
}

Add-Fila 'Directory' ([ordered]@{ Directory = 'TARGETDIR'; DefaultDir = 'SourceDir' })
Add-Fila 'Directory' ([ordered]@{ Directory = 'ProgramFiles64Folder'; Directory_Parent = 'TARGETDIR'; DefaultDir = '.' })
Add-Fila 'Directory' ([ordered]@{ Directory = 'INSTALLFOLDER'; Directory_Parent = 'ProgramFiles64Folder'; DefaultDir = 'RustWav|RustWaves' })
Add-Fila 'Directory' ([ordered]@{ Directory = 'ProgramMenuFolder'; Directory_Parent = 'TARGETDIR'; DefaultDir = '.' })

# 256 = pieza de 64 bits; 4 = su referencia es una clave del registro.
Add-Fila 'Component' ([ordered]@{ Component = 'Programa'; ComponentId = $piezaPrograma; Directory_ = 'INSTALLFOLDER'; Attributes = 256; KeyPath = $clave })
Add-Fila 'Component' ([ordered]@{ Component = 'Marca'; ComponentId = $piezaMarca; Directory_ = 'INSTALLFOLDER'; Attributes = 260; KeyPath = 'Marca' })
Add-Fila 'Feature' ([ordered]@{ Feature = 'Principal'; Title = 'RustWaves'; Display = 1; Level = 1; Directory_ = 'INSTALLFOLDER'; Attributes = 0 })
Add-Fila 'FeatureComponents' ([ordered]@{ Feature_ = 'Principal'; Component_ = 'Programa' })
Add-Fila 'FeatureComponents' ([ordered]@{ Feature_ = 'Principal'; Component_ = 'Marca' })

$tamano = [int](Get-Item -LiteralPath $Programa).Length
Add-Fila 'File' ([ordered]@{ File = $clave; Component_ = 'Programa'; FileName = 'rustwav.exe|rustwaves.exe'; FileSize = $tamano; Attributes = 512; Sequence = 1 })
Add-Fila 'Media' ([ordered]@{ DiskId = 1; LastSequence = 1; Cabinet = '#programa.cab' })
Add-Fila 'Shortcut' ([ordered]@{ Shortcut = 'Inicio'; Directory_ = 'ProgramMenuFolder'; Name = 'RustWav|RustWaves'; Component_ = 'Programa'; Target = "[#$clave]"; WkDir = 'INSTALLFOLDER' })
# Por esta marca, setup-rustwaves.exe sabe que esta instalado con el .msi.
Add-Fila 'Registry' ([ordered]@{ Registry = 'Marca'; Root = 2; Key = 'SOFTWARE\RustWaves'; Name = 'msi'; Value = '#1'; Component_ = 'Marca' })

# Si esta instalado con el .exe, este no entra. 18 = leer el valor tal cual, en la vista de 64 bits.
Add-Fila 'RegLocator' ([ordered]@{ Signature_ = 'PorExe'; Root = 2; Key = 'SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\RustWaves'; Name = 'UninstallString'; Type = 18 })
Add-Fila 'AppSearch' ([ordered]@{ Property = 'PORELEXE'; Signature_ = 'PorExe' })
$aviso = "RustWaves ya est$([char]0xE1) instalado con setup-rustwaves.exe: desinst$([char]0xE1)lalo primero. / Already installed by setup-rustwaves.exe: uninstall it first."
Add-Fila 'LaunchCondition' ([ordered]@{ Condition = 'Installed OR NOT PORELEXE'; Description = $aviso })

# Instalar encima quita antes la version que haya, tambien si es la misma (768 = incluye ambos extremos).
Add-Fila 'Upgrade' ([ordered]@{ UpgradeCode = $familia; VersionMin = '0.0.0'; VersionMax = $Version; Attributes = 768; ActionProperty = 'ANTERIOR' })
# Una version mas nueva solo se detecta (2), y entonces no se instala encima.
Add-Fila 'Upgrade' ([ordered]@{ UpgradeCode = $familia; VersionMin = $Version; Attributes = 2; ActionProperty = 'POSTERIOR' })
$nueva = "Ya hay una versi$([char]0xF3)n m$([char]0xE1)s nueva de RustWaves instalada. / A newer version of RustWaves is already installed."
Add-Fila 'LaunchCondition' ([ordered]@{ Condition = 'Installed OR NOT POSTERIOR'; Description = $nueva })

# La version anterior se quita dentro de la transaccion: si la nueva falla,
# Windows la devuelve.
$secuencias = @{
    InstallExecuteSequence = 'FindRelatedProducts=25 AppSearch=50 LaunchConditions=100 ValidateProductID=700 CostInitialize=800 FileCost=900 CostFinalize=1000 InstallValidate=1400 InstallInitialize=1500 RemoveExistingProducts=1501 ProcessComponents=1600 UnpublishFeatures=1800 RemoveRegistryValues=2600 RemoveShortcuts=3200 RemoveFiles=3500 RemoveFolders=3600 CreateFolders=3700 InstallFiles=4000 CreateShortcuts=4500 WriteRegistryValues=5000 RegisterUser=6000 RegisterProduct=6100 PublishFeatures=6300 PublishProduct=6400 InstallFinalize=6600'
    InstallUISequence      = 'FindRelatedProducts=25 AppSearch=50 LaunchConditions=100 ValidateProductID=700 CostInitialize=800 FileCost=900 CostFinalize=1000 ExecuteAction=1300'
    AdminExecuteSequence   = 'CostInitialize=800 FileCost=900 CostFinalize=1000 InstallValidate=1400 InstallInitialize=1500 InstallAdminPackage=3900 InstallFiles=4000 InstallFinalize=6600'
    AdminUISequence        = 'CostInitialize=800 FileCost=900 CostFinalize=1000 ExecuteAction=1300'
}
foreach ($tabla in $secuencias.Keys) {
    New-Tabla $tabla '`Action` CHAR(72) NOT NULL, `Condition` CHAR(255), `Sequence` SHORT' '`Action`'
    foreach ($paso in $secuencias[$tabla].Split(' ')) {
        $accion, $orden = $paso.Split('=')
        Add-Fila $tabla ([ordered]@{ Action = $accion; Sequence = [int]$orden })
    }
}

$vista = Invoke-Com $base 'OpenView' @('INSERT INTO `_Streams` (`Name`, `Data`) VALUES (?, ?)')
$registro = Invoke-Com $instalador 'CreateRecord' @(2)
Set-ComPropiedad $registro 'StringData' @(1, 'programa.cab')
[void](Invoke-Com $registro 'SetStream' @(2, $cab))
[void](Invoke-Com $vista 'Execute' @(, $registro))
[void](Invoke-Com $vista 'Close' $null)

$resumen = $base.GetType().InvokeMember('SummaryInformation', [System.Reflection.BindingFlags]::GetProperty, $null, $base, @(20))
foreach ($d in @(
        @(1, 1252), @(2, 'Installation Database'), @(3, 'RustWaves'), @(4, 'RustWaves'), @(7, 'x64;0'),
        @(9, (New-Guid2)), @(14, 500), @(15, 2), @(19, 2))) {
    Set-ComPropiedad $resumen 'Property' @($d[0], $d[1])
}
[void](Invoke-Com $resumen 'Persist' $null)
[void](Invoke-Com $base 'Commit' $null)
foreach ($o in $resumen, $vista, $registro, $base, $instalador) { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($o) }
[GC]::Collect()
[GC]::WaitForPendingFinalizers()
