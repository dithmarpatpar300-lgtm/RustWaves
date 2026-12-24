# RustWaves

[English](README.md) · **Español**

**Tu celular como micrófono de la PC, por tu propia red y cifrado.**

Hablas al celular y Discord, WhatsApp, Meet, Zoom o cualquier programa de la PC lo recibe como un micrófono más. Tu voz no pasa por internet ni por servidores de terceros.

**Versión 0.1.0** · Gratis y de código abierto ([licencia MIT](LICENSE)) · Android + Windows · Hecho en Rust y Kotlin

![Ventana de RustWaves con la voz llegando](docs/imagenes/voz.png)

## Qué hace

| | |
| --- | --- |
| Micrófono en Windows | Entra por el cable virtual VB-CABLE; en tus programas eliges **CABLE Output** |
| Emparejamiento | Se lee un código QR una sola vez |
| Reconexión | Vuelve solo si se corta la wifi o se reinicia la PC |
| Pantalla apagada | Sigue enviando, con una notificación fija para silenciar |
| Llamadas | Si hay una llamada en el celular, se silencia y queda bloqueado |
| Varios celulares | La PC los recuerda; suena uno a la vez |
| Perfiles | **Llamada**, **Grabación** y **Mi ajuste** |
| Sonido | Volumen, captura (limpia, natural o sin tratar), nivelar la voz |
| Filtros | Corte de graves y agudos, ruido de fondo, anti-acople y limitador |
| Efectos | Radio, voz grave, voz aguda y eco |
| Enlace | Calidad (Ahorro, Normal, Alta) y respuesta (Rápida, Media, Estable) |
| Idiomas | Español e inglés, en la PC y en el celular |

Los ajustes del sonido se comparten: cambias uno en la PC o en el celular y se ve en los dos.

![Filtros y protección de la captura](docs/imagenes/filtros.png)

## Cómo funciona

```
Celular                                   PC
micrófono → Opus → cifrado ── wifi ──▶ cifrado → colchón → Opus → filtros → CABLE Input
                                                                                 │
                                        tu aplicación  ◀── CABLE Output ─────────┘
```

- **Enlace:** QUIC con TLS 1.3. El audio viaja en datagramas: uno perdido no frena a los siguientes.
- **Sonido:** Opus a 48 kHz, mono, en tramos de 10 ms.
- **Colchón:** ordena los paquetes y absorbe los tirones de la red; crece solo si la red empeora.
- **Relojes:** el del celular y el de la tarjeta de sonido nunca van iguales; la PC corrige la diferencia para que el retraso no crezca.

## Requisitos

- PC con Windows 11.
- Celular con Android 10 o superior, de 64 bits (arm64).
- Los dos en el mismo router. Se usa el puerto UDP 47800.
- [VB-CABLE](https://vb-audio.com/Cable/); el instalador de RustWaves puede bajarlo e instalarlo.

## Instalar

| Archivo | Qué hace |
| --- | --- |
| `setup-rustwaves.exe` | En la PC: instala RustWaves, permite la red privada y, si quieres, baja e instala VB-CABLE de VB-Audio |
| `setup-rustwaves.msi` | En la PC: solo el programa, para instalar por comandos |
| `rustwaves.apk` | En el celular: la aplicación. Android pide permitir la instalación desde el navegador o el explorador de archivos |

Se descargan de [Releases](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases). Los instaladores de Windows no están firmados: Windows puede avisar «Windows protegió su PC». Comprueba la huella de lo que bajes con `SHA256SUMS.txt`. VB-CABLE es de VB-Audio ([www.vb-cable.com](https://www.vb-cable.com)) y es *donationware*.

## Usar

**Una sola vez**

1. Instala RustWaves con la casilla de VB-CABLE marcada y reinicia. Comprueba que la salida de sonido de Windows sigan siendo tus altavoces.
2. Instala la aplicación en el celular.
3. Abre RustWaves: muestra un código QR.
4. Si instalaste con el `.msi` o compilaste tú y Windows pregunta por el firewall, permite **solo redes privadas**.
5. En el celular toca **Leer código QR** y lee el código. Vence en 2 minutos y sirve una vez. La primera lectura necesita internet (Android descarga el lector).

**Cada vez**

1. Abre el programa en la PC y la aplicación en el celular.
2. Toca el botón del micrófono.
3. En tu aplicación de la PC elige el micrófono **CABLE Output**.

Usa audífonos en la PC para que no se oiga eco.

**Opciones:** `--salida NOMBRE` (otra salida de sonido) e `--ip DIRECCIÓN` (si hay varias redes o una VPN). `rustwaves-consola.exe` hace lo mismo sin ventana; órdenes `emparejar`, `equipos`, `olvidar N` y `salir`, y `--salidas` para listar las salidas. No se abren los dos a la vez.

## Seguridad y privacidad

- Todo va cifrado y solo entran equipos emparejados. El QR lleva la dirección de la PC, la huella de su certificado y un código de un solo uso.
- La PC no escucha fuera de la red local.
- El micrófono **solo se enciende con un toque en el celular**. La PC no puede encenderlo.
- No se guarda audio en ningún sitio.
- La clave de la PC se guarda cifrada por Windows; la del celular, con el almacén seguro de Android.
- Límite conocido: alguien dentro de tu red podría estorbar el emparejamiento. El cifrado no es resistente a computadoras cuánticas.

Los datos de la PC están en `%LOCALAPPDATA%\RustWaves`. Para olvidar un celular: **Celulares** → **Olvidar**.

## Rendimiento medido

Con un celular por wifi y la PC por cable (`laboratorio/mediciones/`):

| Situación | Resultado |
| --- | --- |
| Uso normal | Casi sin paquetes perdidos ni cortes |
| Pantalla apagada 2 min | Cerca de 0,6 % de cortes; el retraso sube unos 20 a 30 ms |
| Wifi fuera 10 s | Vuelve solo; unos 12 s de silencio |

La ventana pesa unos 8 MB, usa unos 80 MB de memoria, entre 11 y 13 % de un núcleo mientras dibuja la voz y cerca de 1 % en reposo (medido el 2026-12-23).

**Sin medir:** el retraso total de la voz y el aguante de una hora.

## Alcance

El objetivo de RustWaves, usar el celular como micrófono, está cumplido en la 0.1.0. No hay funciones nuevas planeadas.

Límites conocidos:

- La ventana no se queda junto al reloj: al cerrarla, el micrófono deja de funcionar.
- Si cambia la dirección de la PC en la red, hay que emparejar de nuevo.
- Probado solo en Windows 11 y en un modelo de celular.
- No envía sonido de la PC al celular.

## Compilar

Necesitas Rust (la versión la fija `rust-toolchain.toml`), CMake (`scripts\instalar-cmake.ps1`) y Android Studio con su SDK; `scripts\instalar-android.ps1` añade el NDK y lo demás. `scripts\comprobar-entorno.ps1` dice qué falta.

```powershell
. .\scripts\entorno.ps1
```

```powershell
cargo build --release --locked -p pc
```

```powershell
.\scripts\compilar-movil.ps1 -Apk
```

El programa de la PC queda en `target\release\rustwaves.exe` y la aplicación de pruebas en `android\app\build\outputs\apk\debug\app-debug.apk`.

Para armar los archivos de una versión (quedan en `dist\`):

```powershell
.\scripts\empaquetar.ps1
```

```powershell
.\scripts\compilar-movil.ps1 -Apk -Release
```

```powershell
.\scripts\firmar-apk.ps1
```

La última firma la aplicación con tu propia llave; la primera vez la crea y te pide una contraseña.

## Estructura

| Carpeta | Contiene |
| --- | --- |
| `crates/enlace` | Emparejamiento y conexión cifrada |
| `crates/audio` | Compresión, colchón y relojes |
| `crates/pc` | Programa de Windows |
| `crates/movil` | El lado del celular, usado desde Kotlin |
| `android/` | Aplicación Android |
| `laboratorio/` | Banco de pruebas y mediciones |
| `scripts/` | Preparar el entorno, compilar y armar los instaladores |

## Autor, licencia y créditos

Hecho por [dithmarpatpar300-lgtm](https://github.com/dithmarpatpar300-lgtm). Se publica bajo la [licencia MIT](LICENSE): puedes usarlo, copiarlo y modificarlo libremente, sin garantía.

- **VB-CABLE** es de VB-Audio ([www.vb-cable.com](https://www.vb-cable.com)). Es *donationware*: toda contribución es bienvenida. No va incluido en este proyecto. Su uso profesional requiere comprar licencias.
- Usa, entre otras, las bibliotecas libres `quinn`, `rustls`, `cpal`, `egui` y `libopus`, y el lector de códigos de Google en Android. Cada una conserva su licencia: ver [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
