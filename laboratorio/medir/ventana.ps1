# Mide la ventana de verdad: una copia de prueba con datos inventados, a la vista.
#   .\laboratorio\medir\ventana.ps1 -Simular                    # que haria y cuanto tarda; no abre nada
#   .\laboratorio\medir\ventana.ps1 -Parte gestos               # rueda, golpe, mouse, pestanas, ajustes y teclas
#   .\laboratorio\medir\ventana.ps1 -Parte arranque             # de lanzarlo al primer cuadro
#   .\laboratorio\medir\ventana.ps1 -Parte consumo-quieta       # en reposo a la vista, y escondida
#   .\laboratorio\medir\ventana.ps1 -Parte consumo-viva         # hablando, con musica y enviando
#   .\laboratorio\medir\ventana.ps1 -Parte todo                 # las cuatro tandas, una tras otra
#   -Solo rueda,teclas        solo esos gestos, o esos estados del consumo
#   -Antes a.exe -Ahora b.exe compara dos, alternandolos (antes, ahora, ahora, antes)
#   -Carga 14                 llena el procesador mientras mide, en un proceso aparte que muere solo
# La copia es el ejemplo `muestra` con su modo de medir. Se compila antes:
#   cargo build --release --locked -j 4 -p pc --example muestra
# No mueve el mouse ni toca el teclado, el portapapeles, el sonido ni el RustWaves
# abierto: los gestos son mensajes puestos en la cola de la ventana de la copia.
param(
    [ValidateSet('gestos', 'arranque', 'consumo-quieta', 'consumo-viva', 'todo')][string]$Parte = 'gestos',
    [string[]]$Solo,
    [string]$Exe, [string]$Antes, [string]$Ahora,
    # Con dos ejecutables, dos vueltas por omision.
    [ValidateRange(0, 10)][int]$Vueltas = 0,
    # Lo que dura cada estado del consumo.
    [ValidateRange(2, 60)][int]$Segundos = 20,
    # Para repasar el medidor: con 0.2, la quinta parte de las repeticiones.
    [ValidateRange(0.05, 3)][double]$Repite = 1,
    [ValidateRange(0, 64)][int]$Carga = 0,
    [ValidateRange(1, 60)][int]$CargaSegundos = 60,
    [string]$Salida = 'D:\RustWaves-tmp\2026-12-28-coordinador-medir-071\ventana',
    [switch]$Simular)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$cultura = [Globalization.CultureInfo]::InvariantCulture

# --- Que se mide ---

# Cuanto tarda cada uno es a ojo, para el aviso y para el tope de la carga.
$GESTOS = [ordered]@{
    rueda    = @{ Veces = 40; Estado = 'otrafuente'; Pestana = 'voz'; CadaUna = 0.17 }
    golpe    = @{ Veces = 5; Estado = 'otrafuente'; Pestana = 'voz'; CadaUna = 1.0 }
    mouse    = @{ Veces = 40; Estado = 'hablando'; Pestana = 'voz'; CadaUna = 0.17 }
    pestanas = @{ Veces = 6; Estado = 'hablando'; Pestana = 'voz'; CadaUna = 1.3 }
    ajustes  = @{ Veces = 8; Estado = 'hablando'; Pestana = 'voz'; CadaUna = 1.3 }
    teclas   = @{ Veces = 30; Estado = 'otrafuente'; Pestana = 'voz'; CadaUna = 0.2 }
}
$ESTADOS = [ordered]@{
    reposo           = @{ Tanda = 'consumo-quieta'; Que = 'consumo'; Estado = 'apagado'; Pestana = 'voz' }
    escondida        = @{ Tanda = 'consumo-quieta'; Que = 'escondida'; Estado = 'apagado'; Pestana = 'voz' }
    hablando         = @{ Tanda = 'consumo-viva'; Que = 'consumo'; Estado = 'hablando'; Pestana = 'voz' }
    musica           = @{ Tanda = 'consumo-viva'; Que = 'consumo'; Estado = 'llega'; Pestana = 'parlante' }
    enviando         = @{ Tanda = 'consumo-viva'; Que = 'consumo'; Estado = 'pieenviando'; Pestana = 'voz' }
    # Solo si se pide con -Solo.
    escondidahablando = @{ Tanda = ''; Que = 'escondida'; Estado = 'hablando'; Pestana = 'voz' }
}
$FRIOS = 5
$REPETIDOS = 15
# De abrir la copia a que empiece a medir, y cerrarla.
$ABRIR = 4.7

if ($Antes -or $Ahora) {
    if (-not ($Antes -and $Ahora) -or $Exe) { throw 'Para comparar hacen falta -Antes y -Ahora, sin -Exe' }
    $copias = @(@{ Nombre = 'antes'; Exe = $Antes }, @{ Nombre = 'ahora'; Exe = $Ahora })
}
else {
    if (-not $Exe) { $Exe = Join-Path $raiz 'target\release\examples\muestra.exe' }
    $copias = @(@{ Nombre = 'unica'; Exe = $Exe })
}
if ($Vueltas -eq 0) { $Vueltas = $copias.Count }
$tandas = if ($Parte -eq 'todo') { 'gestos', 'arranque', 'consumo-quieta', 'consumo-viva' } else { , $Parte }
# Con `pwsh -File`, una lista llega como un solo texto con comas.
if ($Solo) { $Solo = @($Solo | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ }) }

function Get-Veces([int]$n) { [int][math]::Max(2, [math]::Round($n * $Repite)) }
function Get-Pasos([string]$tanda) {
    if ($tanda -eq 'gestos') { @($GESTOS.Keys | Where-Object { -not $Solo -or $Solo -contains $_ }) }
    elseif ($tanda -eq 'arranque') { 'frio', 'repetido' | Where-Object { -not $Solo -or $Solo -contains $_ } }
    elseif ($Solo) { @($ESTADOS.Keys | Where-Object { $Solo -contains $_ }) }
    else { @($ESTADOS.Keys | Where-Object { $ESTADOS[$_].Tanda -eq $tanda }) }
}
function Get-Dura([string]$tanda, [string]$paso) {
    if ($tanda -eq 'gestos') { $ABRIR + $GESTOS[$paso].CadaUna * (Get-Veces $GESTOS[$paso].Veces) }
    elseif ($tanda -eq 'arranque') { 1.3 * (Get-Veces $(if ($paso -eq 'frio') { $FRIOS } else { $REPETIDOS })) }
    else { $ABRIR + 5 + $Segundos }
}
foreach ($t in $tandas) {
    if (-not @(Get-Pasos $t)) { throw "En $t no hay nada de eso: $($Solo -join ', ')" }
}

function Get-Ocupados {
    @(Get-Process -Name 'cargo', 'rustc', 'link', 'java', 'emulator', 'qemu-system*' -ErrorAction SilentlyContinue |
            Group-Object ProcessName | ForEach-Object { "$($_.Name) x$($_.Count)" })
}
$problemas = foreach ($c in $copias) {
    if (-not (Test-Path -LiteralPath $c.Exe)) { "no esta $($c.Exe): falta compilar el ejemplo muestra"; continue }
    $c.Exe = (Resolve-Path -LiteralPath $c.Exe).ProviderPath
    # Una muestra sin el modo de medir se quedaria abierta: se conoce por su titulo.
    $dentro = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($c.Exe))
    if (-not $dentro.Contains('copia que mide')) { "$($c.Exe) no tiene el modo de medir" }
}

if ($Simular) {
    foreach ($t in $tandas) {
        $pasos = @(Get-Pasos $t)
        $dura = ($pasos | ForEach-Object { Get-Dura $t $_ } | Measure-Object -Sum).Sum * $copias.Count * $Vueltas
        "Tanda ${t}: $($pasos -join ', '); $($copias.Count) ejecutable(s), $Vueltas vuelta(s), unos $([math]::Ceiling($dura)) s"
    }
    if ($Carga) { "Con $Carga hilos calculando mientras se mide, en un proceso aparte, $CargaSegundos s como mucho cada vez" }
    else { 'Sin carga' }
    foreach ($c in $copias) { "Ejecutable $($c.Nombre): $($c.Exe)" }
    "Los resultados irian en $Salida"
    if ($o = Get-Ocupados) { "Ahora mismo trabajan: $($o -join ', ')" }
    $problemas | ForEach-Object { "No empezaria: $_" }
    'Simulacion: no se abrio ni se midio nada'
    exit 0
}
if ($problemas) { throw "No se mide: $($problemas -join '; ')" }

# --- Con que se mide ---

if (-not ('RustWaves.Cuenta' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
namespace RustWaves {
    public class Foto {
        public long Reloj, Privada, Residente;
        public ulong Ciclos, CiclosVentana, CiclosVoz;
        public int Hilos;
        public Dictionary<long, uint> Turnos = new Dictionary<long, uint>();
    }
    public static class Cuenta {
        [DllImport("kernel32.dll")] static extern bool GetSystemTimes(out long libre, out long nucleo, out long usuario);
        [DllImport("kernel32.dll", SetLastError = true)] static extern bool QueryProcessCycleTime(IntPtr p, out ulong ciclos);
        [DllImport("kernel32.dll", SetLastError = true)] static extern bool QueryThreadCycleTime(IntPtr h, out ulong ciclos);
        [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenThread(uint para, bool hereda, uint id);
        [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
        [DllImport("ntdll.dll")] static extern int NtQuerySystemInformation(int que, IntPtr donde, int cabe, out int hace);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateJobObjectW(IntPtr s, string n);
        [DllImport("kernel32.dll", SetLastError = true)] static extern bool SetInformationJobObject(IntPtr j, int que, IntPtr dato, int mide);
        [DllImport("kernel32.dll", SetLastError = true)] static extern bool AssignProcessToJobObject(IntPtr j, IntPtr p);

        // Libre y total de todo el equipo, en unidades de 100 ns.
        public static long[] Equipo() {
            long l, n, u;
            GetSystemTimes(out l, out n, out u);
            return new long[] { l, n + u };
        }

        // Un grupo que muere entero cuando muere quien lo abrio, aunque lo corten.
        public static IntPtr Grupo() {
            IntPtr j = CreateJobObjectW(IntPtr.Zero, null);
            int mide = 144;
            IntPtr dato = Marshal.AllocHGlobal(mide);
            for (int i = 0; i < mide; i++) Marshal.WriteByte(dato, i, 0);
            Marshal.WriteInt32(dato, 16, 0x2000); // JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            bool bien = SetInformationJobObject(j, 9, dato, mide);
            Marshal.FreeHGlobal(dato);
            if (!bien) throw new System.ComponentModel.Win32Exception();
            return j;
        }
        public static bool Agrupar(IntPtr j, IntPtr p) { return AssignProcessToJobObject(j, p); }

        static ulong Hilo(uint id) {
            IntPtr h = OpenThread(0x0800, false, id); // THREAD_QUERY_LIMITED_INFORMATION
            if (h == IntPtr.Zero) return 0;
            ulong c = 0;
            QueryThreadCycleTime(h, out c);
            CloseHandle(h);
            return c;
        }

        // Lo gastado hasta ahora por el proceso, y cuantas veces ha entrado cada hilo a trabajar.
        public static Foto Sacar(IntPtr proceso, int pid, uint ventana, uint voz) {
            Foto f = new Foto();
            int cabe = 1 << 20, hace;
            IntPtr todo = Marshal.AllocHGlobal(cabe);
            try {
                int dice;
                while ((dice = NtQuerySystemInformation(5, todo, cabe, out hace)) == unchecked((int)0xC0000004)) {
                    Marshal.FreeHGlobal(todo);
                    cabe = Math.Max(cabe * 2, hace + 65536);
                    todo = Marshal.AllocHGlobal(cabe);
                }
                if (dice != 0) throw new Exception("NtQuerySystemInformation: " + dice.ToString("X"));
                f.Reloj = Stopwatch.GetTimestamp();
                if (!QueryProcessCycleTime(proceso, out f.Ciclos)) throw new System.ComponentModel.Win32Exception();
                f.CiclosVentana = Hilo(ventana);
                f.CiclosVoz = Hilo(voz);
                IntPtr p = todo;
                while (true) {
                    if (Marshal.ReadInt64(p, 80) == pid) {
                        f.Hilos = Marshal.ReadInt32(p, 4);
                        f.Residente = Marshal.ReadInt64(p, 144);
                        f.Privada = Marshal.ReadInt64(p, 200);
                        for (int i = 0; i < f.Hilos; i++) {
                            int h = 256 + 80 * i;
                            f.Turnos[Marshal.ReadInt64(p, h + 48)] = (uint)Marshal.ReadInt32(p, h + 64);
                        }
                        return f;
                    }
                    int sigue = Marshal.ReadInt32(p, 0);
                    if (sigue == 0) throw new Exception("el proceso ya no esta");
                    p = new IntPtr(p.ToInt64() + sigue);
                }
            } finally { Marshal.FreeHGlobal(todo); }
        }
    }
}
'@
}

$marca = Get-Date -Format 'yyyy-MM-dd-HHmmss'
$destino = Join-Path $Salida "$marca-$Parte$(if ($Carga) { "-carga$Carga" })"
New-Item -ItemType Directory -Force -Path $destino | Out-Null
$grupo = [RustWaves.Cuenta]::Grupo()
$yo = [Diagnostics.Process]::GetCurrentProcess()
$suya = $yo.PriorityClass
# Los que abre salen con prioridad normal: Windows no hereda la alta.
$yo.PriorityClass = 'High'
$hz = [Diagnostics.Stopwatch]::Frequency
$abiertos = [Collections.Generic.List[Diagnostics.Process]]::new()
$script:calcula = $null
$script:calculaHasta = [datetime]::MinValue
$script:calculaHastaReloj = 0L
$condiciones = [Collections.Generic.List[object]]::new()
$avisos = [Collections.Generic.List[string]]::new()
$versiones = @{}

function Open-Copia([string]$exe, [string]$argumentos) {
    $orden = [Diagnostics.ProcessStartInfo]::new($exe, $argumentos)
    $orden.UseShellExecute = $false
    $orden.WorkingDirectory = $destino
    $p = [Diagnostics.Process]::Start($orden)
    $abiertos.Add($p)
    if (-not [RustWaves.Cuenta]::Agrupar($grupo, $p.Handle)) { $avisos.Add('una copia quedo fuera del grupo: si se corta el guion, se cierra sola a los 90 s') }
    $p
}
function Close-Copia($p) {
    if (-not $p) { return }
    if (-not $p.HasExited) { $p.Kill(); [void]$p.WaitForExit(5000) }
    [void]$abiertos.Remove($p)
}
function Start-Carga([double]$hace_falta) {
    if (-not $Carga) { return }
    $s = [int][math]::Min($CargaSegundos, [math]::Ceiling($hace_falta))
    # Desde antes de lanzarla: acaba un poco despues de lo que se apunta, nunca antes.
    $script:calculaHasta = (Get-Date).AddSeconds($s)
    $script:calculaHastaReloj = [Diagnostics.Stopwatch]::GetTimestamp() + $s * $hz
    $script:calcula = Open-Copia $copias[0].Exe "medir carga $Carga $s"
    Start-Sleep -Milliseconds 400
}
# Si lo que acabo en ese momento del reloj tuvo la carga puesta hasta el final.
function Get-ConCarga([long]$acabo) {
    if (-not $Carga) { '' } elseif ($acabo -le $script:calculaHastaReloj) { 'si' } else { 'no' }
}
function Stop-Carga {
    if ($script:calcula) { Close-Copia $script:calcula }
    $script:calcula = $null
}
# Lo que gasta la prueba misma: la copia, la carga y este guion, en unidades de 100 ns.
function Get-Propio($copia) {
    $yo.Refresh()
    $n = $yo.TotalProcessorTime.Ticks
    foreach ($p in $copia, $script:calcula) {
        if ($p) { try { if (-not $p.HasExited) { $p.Refresh() }; $n += $p.TotalProcessorTime.Ticks } catch { } }
    }
    $n
}
function Get-Uso($a, $b, [long]$propio) {
    $total = $b[1] - $a[1]
    if ($total -le 0) { return 0.0 }
    [math]::Max(0.0, 100.0 * ($total - ($b[0] - $a[0]) - $propio) / $total)
}
# Lo que trabaja el equipo antes de abrir nada.
function Measure-Antes {
    $a, $m = [RustWaves.Cuenta]::Equipo(), (Get-Propio $null)
    Start-Sleep -Milliseconds 1000
    Get-Uso $a ([RustWaves.Cuenta]::Equipo()) ((Get-Propio $null) - $m)
}
function Read-Resumen([string]$carpeta) {
    $r = @{}
    $archivo = Join-Path $carpeta 'resumen.txt'
    if (-not (Test-Path -LiteralPath $archivo)) { throw 'la copia se cerro sin dejar sus cifras' }
    foreach ($l in Get-Content -LiteralPath $archivo) { $k, $v = $l.Split('=', 2); $r[$k] = $v }
    $r
}
# Abre una copia, la deja terminar y anota en que condiciones midio. `$mientras`
# recibe el proceso, si hay que mirarlo desde fuera.
function Invoke-Copia($c, [string]$tanda, [string]$paso, [int]$vuelta, [string]$carpeta, [string]$que, [string]$estado, [string]$pestana,
    [double]$dura, [string]$exe = $c.Exe, [scriptblock]$mientras, [switch]$CargaPuesta) {
    New-Item -ItemType Directory -Force -Path $carpeta | Out-Null
    foreach ($a in 'resumen.txt', 'gestos.csv', 'cuadros.csv', 'empieza.txt') { Remove-Item -LiteralPath (Join-Path $carpeta $a) -ErrorAction SilentlyContinue }
    $antes = if ($CargaPuesta) { $null } else { Measure-Antes }
    if (-not $CargaPuesta) { Start-Carga ($dura + 6) }
    $p = $null
    try {
        $a, $propio = [RustWaves.Cuenta]::Equipo(), (Get-Propio $null)
        $t0 = [Diagnostics.Stopwatch]::GetTimestamp()
        $p = Open-Copia $exe "medir $que `"$carpeta`" $estado $pestana es"
        $extra = if ($mientras) { & $mientras $p $carpeta }
        if (-not $p.WaitForExit(95000)) { throw 'la copia no termino' }
        $fin = Get-Date
        $b = [RustWaves.Cuenta]::Equipo()
        $durante = Get-Uso $a $b ((Get-Propio $p) - $propio)
        $todo = Get-Uso $a $b 0
        if ($p.ExitCode -ne 0) { throw "la copia salio con $($p.ExitCode)" }
        $r = Read-Resumen $carpeta
        $versiones[$c.Nombre] = $r.version
        $cubre = if (-not $Carga) { '' } elseif ($script:calculaHasta -ge $fin) { 'toda' } else { 'solo una parte' }
        if ([int]$r.perdidos) { $avisos.Add("$($c.Nombre), ${paso}: $($r.perdidos) de $($r.mandados) mensajes no acabaron en un cuadro en 3 s") }
        if ([int]$r.ajenos) { $avisos.Add("$($c.Nombre), ${paso}: $($r.ajenos) mensajes del mouse de verdad paso por encima; no se atendieron") }
        if ($r.prioridad_alta -ne 'true') { $avisos.Add("$($c.Nombre), ${paso}: quien mide no pudo subir su prioridad") }
        $condiciones.Add([pscustomobject]@{
                ejecutable = $c.Nombre; tanda = $tanda; paso = $paso; vuelta = $vuelta; hora = $fin.ToString('HH:mm:ss')
                otros_antes_pct = if ($null -ne $antes) { $antes.ToString('F1', $cultura) } else { '' }
                otros_durante_pct = $durante.ToString('F1', $cultura); todo_durante_pct = $todo.ToString('F1', $cultura)
                carga = $Carga; carga_cubre = $cubre; mandados = $r.mandados; perdidos = $r.perdidos; ajenos = $r.ajenos
                movidos = $r.movidos; ruedas = $r.ruedas; botones = $r.botones; letras = $r.letras; teclado = $r.teclado
            })
        @{ Resumen = $r; Lanzado = $t0; Extra = $extra; Cubre = $cubre }
    }
    finally {
        Close-Copia $p
        if (-not $CargaPuesta) { Stop-Carga }
    }
}

# Los ordenados: la mitad de las veces, el 95 % y el peor.
function Get-Tres([double[]]$v) {
    $o = @($v | Sort-Object)
    if ($o.Count -eq 0) { return }
    $en = { param($p) $o[[math]::Max(0, [math]::Ceiling($p * $o.Count) - 1)] }
    [pscustomobject]@{ Mitad = (& $en 0.5); P95 = (& $en 0.95); Peor = $o[-1]; Veces = $o.Count }
}
function ConvertTo-Numero([string]$s) { [double]::Parse($s, $cultura) }
function Format-Numero($n, [string]$f = 'F1') { if ($null -eq $n) { '-' } else { ([double]$n).ToString($f, $cultura) } }

# PowerShell no distingue mayusculas: no puede llamarse como la tabla $GESTOS.
$tocados = [Collections.Generic.List[object]]::new()
$arranques = [Collections.Generic.List[object]]::new()
$consumos = [Collections.Generic.List[object]]::new()
$chip = 'HKEY_LOCAL_MACHINE\HARDWARE\DESCRIPTION\System\CentralProcessor\0'
$mhz = [Microsoft.Win32.Registry]::GetValue($chip, '~MHz', 0)
$chip = [Microsoft.Win32.Registry]::GetValue($chip, 'ProcessorNameString', 'no se sabe').Trim()
$total = [Diagnostics.Stopwatch]::StartNew()
$ocupadosAntes = Get-Ocupados

function Measure-Gesto($c, [string]$paso, [int]$vuelta) {
    $g = $GESTOS[$paso]
    $carpeta = Join-Path $destino "$($c.Nombre)-$vuelta-$paso"
    $m = Invoke-Copia $c 'gestos' $paso $vuelta $carpeta "${paso}:$(Get-Veces $g.Veces)" $g.Estado $g.Pestana (Get-Dura 'gestos' $paso)
    foreach ($f in Import-Csv -LiteralPath (Join-Path $carpeta 'gestos.csv')) {
        $con = if (-not $f.enviado) {
            # Una copia de antes, que no dice cuando lo envio: o todo el paso, o nada.
            if (-not $Carga) { '' } elseif ($m.Cubre -eq 'toda') { 'si' } else { 'no' }
        }
        else {
            # Hasta su cuadro y lo que se movio despues; de un perdido, lo que se le espero.
            $ms = if ($f.total_ms) { (ConvertTo-Numero $f.total_ms) + (ConvertTo-Numero $f.despues_ms) } else { 3000 }
            Get-ConCarga ([long]$f.enviado + $ms * $hz / 1000)
        }
        $tocados.Add(($f | Select-Object @{ n = 'ejecutable'; e = { $c.Nombre } }, @{ n = 'vuelta'; e = { $vuelta } }, *, @{ n = 'con_carga'; e = { $con } }))
    }
}
function Measure-Arranque($c, [string]$paso, [int]$vuelta) {
    $veces = Get-Veces $(if ($paso -eq 'frio') { $FRIOS } else { $REPETIDOS })
    $antes = Measure-Antes
    Start-Carga ((Get-Dura 'arranque' $paso) * 2 + 5)
    try {
        # La primera de las repetidas calienta y no cuenta.
        foreach ($n in $(if ($paso -eq 'frio') { 1..$veces } else { 0..$veces })) {
            if ($Carga -and ($script:calculaHasta - (Get-Date)).TotalSeconds -lt 2) {
                $avisos.Add("$($c.Nombre), arranque ${paso}: la carga llego a su tope y quedaron $($veces - $n + 1) sin medir")
                break
            }
            $carpeta = Join-Path $destino "$($c.Nombre)-$vuelta-$paso$(if ($paso -eq 'frio') { "-$n" })"
            $exe = $c.Exe
            if ($paso -eq 'frio') {
                # Un archivo que Windows no ha visto y unos datos vacios.
                New-Item -ItemType Directory -Force -Path $carpeta | Out-Null
                # Con su nombre dentro: ahi va que arreglos lleva la copia (`lleva`, en muestra.rs).
                $exe = Join-Path $carpeta "$([IO.Path]::GetFileNameWithoutExtension($c.Exe))-$n.exe"
                Copy-Item -LiteralPath $c.Exe -Destination $exe
            }
            $m = Invoke-Copia $c 'arranque' $paso $vuelta $carpeta 'arranque' 'hablando' 'voz' 0 $exe -CargaPuesta
            if ($paso -eq 'frio') { Remove-Item -LiteralPath $exe -ErrorAction SilentlyContinue }
            if ($n -eq 0) { continue }
            $r = $m.Resumen
            $nace = [long]$r.nacio
            $ms = { param($k) (([long]$r[$k] - $nace) * 1000.0 / $hz).ToString('F2', $cultura) }
            $arranques.Add([pscustomobject]@{
                    ejecutable = $c.Nombre; vuelta = $vuelta; como = $paso; n = $n
                    lanzar_a_nacer_ms = (($nace - $m.Lanzado) * 1000.0 / $hz).ToString('F2', $cultura)
                    principal_ms = (& $ms 'principal'); ventana_creada_ms = (& $ms 'creada'); mostrada_ms = (& $ms 'mostrada')
                    primer_cuadro_ms = (& $ms 'primero'); util_ms = $(if ([long]$r.util) { & $ms 'util' } else { '' })
                    con_carga = Get-ConCarga ([math]::Max([long]$r.primero, [long]$r.util))
                })
        }
    }
    finally { Stop-Carga }
    $condiciones | Where-Object { $_.tanda -eq 'arranque' -and $_.paso -eq $paso -and -not $_.otros_antes_pct } |
        ForEach-Object { $_.otros_antes_pct = $antes.ToString('F1', $cultura) }
}
function Measure-Consumo($c, [string]$tanda, [string]$paso, [int]$vuelta) {
    $e = $ESTADOS[$paso]
    $carpeta = Join-Path $destino "$($c.Nombre)-$vuelta-$paso"
    $m = Invoke-Copia $c $tanda $paso $vuelta $carpeta "$($e.Que):$Segundos" $e.Estado $e.Pestana ($ABRIR + 5 + $Segundos) -mientras {
        param($p, $en)
        $aviso = Join-Path $en 'empieza.txt'
        $tope = (Get-Date).AddSeconds(30)
        while (-not (Test-Path -LiteralPath $aviso)) {
            if ($p.HasExited -or (Get-Date) -gt $tope) { throw 'la copia no llego a empezar' }
            Start-Sleep -Milliseconds 50
        }
        $ventana, $voz = (Get-Content -LiteralPath $aviso).Split(' ')
        $a = [RustWaves.Cuenta]::Sacar($p.Handle, $p.Id, $ventana, $voz)
        Start-Sleep -Seconds $Segundos
        $b = [RustWaves.Cuenta]::Sacar($p.Handle, $p.Id, $ventana, $voz)
        @{ A = $a; B = $b; Ventana = [long]$ventana; Voz = [long]$voz }
    }
    $a, $b = $m.Extra.A, $m.Extra.B
    $s = ($b.Reloj - $a.Reloj) / $hz
    # Cada vez que un hilo entra a trabajar. De uno nacido en medio, todas; de uno muerto, ninguna.
    $turnos = { param($id) $n = 0L; foreach ($k in $b.Turnos.Keys) {
            if ($null -eq $id -or $k -eq $id) { $n += [long]$b.Turnos[$k] - $(if ($a.Turnos.ContainsKey($k)) { [long]$a.Turnos[$k] } else { 0L }) } }
        $n / $s }
    $cuadros = @(Import-Csv -LiteralPath (Join-Path $carpeta 'cuadros.csv') |
            Where-Object { [long]$_.entra -ge $a.Reloj -and [long]$_.entra -lt $b.Reloj })
    $n = { param($v) ([double]$v).ToString('F3', $cultura) }
    $consumos.Add([pscustomobject]@{
            ejecutable = $c.Nombre; vuelta = $vuelta; estado = $paso; segundos = (& $n $s)
            privada_mb = (& $n ($b.Privada / 1MB)); privada_al_empezar_mb = (& $n ($a.Privada / 1MB)); residente_mb = (& $n ($b.Residente / 1MB))
            hilos = $b.Hilos
            megaciclos_s = (& $n (($b.Ciclos - $a.Ciclos) / 1e6 / $s))
            megaciclos_ventana_s = (& $n (($b.CiclosVentana - $a.CiclosVentana) / 1e6 / $s))
            megaciclos_voz_inventada_s = (& $n (($b.CiclosVoz - $a.CiclosVoz) / 1e6 / $s))
            cuadros_s = (& $n ($cuadros.Count / $s))
            despertares_s = (& $n (& $turnos $null)); despertares_ventana_s = (& $n (& $turnos $m.Extra.Ventana))
            despertares_voz_inventada_s = (& $n (& $turnos $m.Extra.Voz))
            con_carga = Get-ConCarga $b.Reloj
        })
}

# --- Medir ---

$fallo = $null
try {
    foreach ($t in $tandas) {
        foreach ($paso in @(Get-Pasos $t)) {
            foreach ($vuelta in 1..$Vueltas) {
                # Antes, ahora; ahora, antes: lo que vaya cambiando en la PC toca a los dos.
                $orden = @($copias)
                if ($vuelta % 2 -eq 0) { [array]::Reverse($orden) }
                foreach ($c in $orden) {
                    Write-Host ('{0,4:N0} s  {1}, {2}, {3}, vuelta {4}' -f $total.Elapsed.TotalSeconds, $t, $paso, $c.Nombre, $vuelta)
                    try {
                        if ($t -eq 'gestos') { Measure-Gesto $c $paso $vuelta }
                        elseif ($t -eq 'arranque') { Measure-Arranque $c $paso $vuelta }
                        else { Measure-Consumo $c $t $paso $vuelta }
                    }
                    catch { $avisos.Add("$($c.Nombre), $paso, vuelta ${vuelta}: sin medir, $($_.Exception.Message)") }
                }
            }
        }
    }
}
catch { $fallo = $_ }
finally {
    foreach ($p in @($abiertos)) { try { Close-Copia $p } catch { } }
    $yo.PriorityClass = $suya
    # Los datos inventados de cada copia, que no hacen falta. Las cifras se quedan.
    Get-ChildItem -LiteralPath $destino -Directory | ForEach-Object {
        Remove-Item -LiteralPath (Join-Path $_.FullName 'datos') -Recurse -Force -ErrorAction SilentlyContinue
    }
}
if ($fallo) { throw $fallo }

# --- Contarlo ---

foreach ($par in @('gestos', $tocados),@('arranque', $arranques), @('consumo', $consumos), @('condiciones', $condiciones)) {
    if ($par[1].Count) { $par[1] | ConvertTo-Csv | Where-Object { $_ -notlike '#TYPE*' } | Set-Content -LiteralPath (Join-Path $destino "$($par[0]).csv") -Encoding utf8 }
}
$ocupados = @($ocupadosAntes) + @(Get-Ocupados) | Where-Object { $_ } | Select-Object -Unique
$usos = { param($k) $t = Get-Tres @($condiciones | Where-Object { $_.$k } | ForEach-Object { ConvertTo-Numero $_.$k })
    if ($t) { "$(Format-Numero $t.Mitad 'F0') % (mitad), $(Format-Numero $t.Peor 'F0') % (lo mas)" } else { 'sin medir' } }
$informe = [Collections.Generic.List[string]]::new()
$informe.Add("Ventana de RustWaves, $(Get-Date -Format 'yyyy-MM-dd HH:mm'), $(Format-Numero $total.Elapsed.TotalSeconds 'F0') s")
foreach ($c in $copias) {
    $huella = (Get-FileHash -LiteralPath $c.Exe -Algorithm SHA256).Hash.Substring(0, 12)
    $informe.Add("Ejecutable $($c.Nombre): version $($versiones[$c.Nombre]), $huella, $($c.Exe)")
}
$informe.Add("Equipo: $chip,$([Environment]::ProcessorCount) hilos")
$informe.Add("Procesador que usaban los demas: antes $(& $usos 'otros_antes_pct'); durante $(& $usos 'otros_durante_pct')")
$informe.Add("Carga pedida: $(if ($Carga) { "$Carga hilos; con ella, el equipo iba al $(& $usos 'todo_durante_pct')" } else { 'ninguna' })")
$informe.Add("Compilaba o emulaba alguien: $(if ($ocupados) { $ocupados -join ', ' } else { 'nadie, al empezar ni al acabar' })")

# Lo que siguio despues de acabarse la carga se queda en lo crudo, con_carga = no, y no cuenta.
foreach ($par in @('gestos', $tocados), @('arranques', $arranques), @('medidas de consumo', $consumos)) {
    foreach ($g in $par[1] | Group-Object ejecutable) {
        $fuera = @($g.Group | Where-Object con_carga -eq 'no').Count
        if ($fuera) { $avisos.Add("$($g.Name): la carga se acabo antes que la medida; $fuera de $($g.Count) $($par[0]) quedan fuera de las cifras") }
    }
}

$filas = foreach ($g in $tocados | Group-Object gesto, ejecutable) {
    $valen = @($g.Group | Where-Object con_carga -ne 'no')
    $buenos = @($valen | Where-Object total_ms)
    $t = Get-Tres @($buenos | ForEach-Object { ConvertTo-Numero $_.total_ms })
    $w = Get-Tres @($buenos | Where-Object trabajo_ms | ForEach-Object { ConvertTo-Numero $_.trabajo_ms })
    $d = Get-Tres @($buenos | Where-Object peor_despues_ms | ForEach-Object { ConvertTo-Numero $_.peor_despues_ms })
    # Lo que sigue moviendose hasta el gesto siguiente: a cuantos cuadros por segundo.
    $van = Get-Tres @($buenos | Where-Object { $_.despues_ms -and (ConvertTo-Numero $_.despues_ms) -gt 0 } |
            ForEach-Object { 1000 * (ConvertTo-Numero $_.cuadros_despues) / (ConvertTo-Numero $_.despues_ms) })
    [pscustomobject]@{
        Gesto = $g.Group[0].gesto; Exe = $g.Group[0].ejecutable
        Mitad = Format-Numero $t.Mitad; P95 = Format-Numero $t.P95; Peor = Format-Numero $t.Peor
        Veces = $buenos.Count; Perdidos = $valen.Count - $buenos.Count; 'Sin carga ya' = $g.Count - $valen.Count
        'Trabajo mitad' = Format-Numero $w.Mitad; 'Trabajo p95' = Format-Numero $w.P95; 'Trabajo peor' = Format-Numero $w.Peor
        'Despues, cuadros/s' = Format-Numero $van.Mitad 'F0'; 'peor cuadro' = Format-Numero $d.Peor
    }
}
if ($filas) {
    $informe.Add('')
    $informe.Add('Del gesto puesto en la cola al cuadro terminado, en ms (Trabajo: cpu_usage de ese cuadro, sin la espera de la pantalla)')
    $informe.Add(($filas | Format-Table -Property * -AutoSize | Out-String -Width 220).Trim())
}
$filas = foreach ($g in $arranques | Group-Object como, ejecutable) {
    $valen = @($g.Group | Where-Object con_carga -ne 'no')
    foreach ($k in 'lanzar_a_nacer_ms', 'principal_ms', 'ventana_creada_ms', 'mostrada_ms', 'primer_cuadro_ms', 'util_ms') {
        # En lo crudo, lo demas cuenta desde que nace: aqui se le suma lo que tardo en nacer.
        $t = Get-Tres @($valen | Where-Object $k | ForEach-Object {
                (ConvertTo-Numero $_.$k) + $(if ($k -eq 'lanzar_a_nacer_ms') { 0 } else { ConvertTo-Numero $_.lanzar_a_nacer_ms }) })
        [pscustomobject]@{
            Arranque = $g.Group[0].como; Exe = $g.Group[0].ejecutable
            Hasta = if ($k -eq 'lanzar_a_nacer_ms') { 'que nace' } else { $k -replace '_ms$', '' -replace '_', ' ' }
            Mitad = Format-Numero $t.Mitad; P95 = Format-Numero $t.P95; Peor = Format-Numero $t.Peor; Veces = [int]$t.Veces
        }
    }
}
if ($filas) {
    $informe.Add('')
    $informe.Add('Desde que se lanza, en ms (en frio, el archivo es nuevo para Windows y tarda mas en nacer; en arranque.csv lo demas cuenta desde que nace)')
    $informe.Add(($filas | Format-Table -Property * -AutoSize | Out-String -Width 220).Trim())
}
$filas = foreach ($g in $consumos | Group-Object estado, ejecutable) {
    $valen = @($g.Group | Where-Object con_carga -ne 'no')
    if (-not $valen) { continue }
    $de = { param($k, $f) Format-Numero (Get-Tres @($valen | ForEach-Object { ConvertTo-Numero $_.$k })).Mitad $f }
    $ciclos = Get-Tres @($valen | ForEach-Object { (ConvertTo-Numero $_.megaciclos_s) - (ConvertTo-Numero $_.megaciclos_voz_inventada_s) })
    [pscustomobject]@{
        Estado = $g.Group[0].estado; Exe = $g.Group[0].ejecutable; 'Privada MB' = (& $de 'privada_mb' 'F1'); Hilos = $valen[-1].hilos
        'Mciclos/s' = Format-Numero $ciclos.Mitad 'F2'; '% de un nucleo' = Format-Numero (100 * $ciclos.Mitad / $mhz) 'F2'
        'Ventana Mc/s' = (& $de 'megaciclos_ventana_s' 'F2'); 'Cuadros/s' = (& $de 'cuadros_s' 'F1')
        'Despertares/s' = (& $de 'despertares_s' 'F0'); 'de la ventana' = (& $de 'despertares_ventana_s' 'F0')
        'de la voz inventada' = (& $de 'despertares_voz_inventada_s' 'F0'); Vueltas = $valen.Count
    }
}
if ($filas) {
    $informe.Add('')
    $informe.Add("Consumo durante $Segundos s. Los ciclos van sin los del hilo que inventa la voz; los despertares, con todos")
    $informe.Add(($filas | Format-Table -Property * -AutoSize | Out-String -Width 220).Trim())
}
$informe.Add('')
$avisos | Select-Object -Unique | ForEach-Object { $informe.Add("Aviso: $_") }
$informe.Add("Crudo: $destino")
[IO.File]::WriteAllLines((Join-Path $destino 'informe.txt'), $informe)
$informe
exit 0
