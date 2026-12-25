<p align="center"><img src="docs/imagenes/logo.svg" width="96" alt="Logo de RustWaves"></p>

<h1 align="center">RustWaves</h1>

<p align="center"><b>Tu celular como micrófono y parlante de la PC, por tu propia red y cifrado.</b><br>
Gratis y de código abierto. Sin cuentas, sin anuncios y sin nube.</p>

<p align="center">
  <a href="https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest"><img src="https://img.shields.io/github/v/release/dithmarpatpar300-lgtm/RustWaves?label=versi%C3%B3n&color=d94300" alt="Última versión"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licencia-MIT-d94300" alt="Licencia MIT"></a>
  <img src="https://img.shields.io/badge/Windows-11-d94300" alt="Windows 11">
  <img src="https://img.shields.io/badge/Linux-experimental-d94300" alt="Linux, experimental">
  <img src="https://img.shields.io/badge/Android-10%2B-d94300" alt="Android 10 o superior">
  <img src="https://img.shields.io/badge/hecho_en-Rust-d94300" alt="Hecho en Rust">
</p>

<p align="center"><a href="README.md">English</a> · <b>Español</b></p>

<p align="center">
  <a href="#descargar">Descargar</a> ·
  <a href="#usar">Usar</a> ·
  <a href="#el-sonido-de-tu-pc-en-el-celular">Parlante</a> ·
  <a href="#el-sonido-de-tu-celular-en-la-pc">Enviar</a> ·
  <a href="#cómo-funciona">Cómo funciona</a> ·
  <a href="#seguridad-y-privacidad">Seguridad</a> ·
  <a href="#preguntas">Preguntas</a> ·
  <a href="CHANGELOG.es.md">Novedades</a>
</p>

<p align="center"><img src="docs/imagenes/hilo.svg" width="100%" alt="La voz viaja del celular a la PC"></p>

<p align="center">
  <a href="https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/setup-rustwaves.exe"><img src="docs/imagenes/boton-windows-es.svg" width="272" alt="Descargar para Windows"></a>
  <a href="https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/rustwaves.apk"><img src="docs/imagenes/boton-android-es.svg" width="272" alt="Descargar para Android"></a>
</p>

Hablas al celular y Discord, WhatsApp, Meet, Zoom o cualquier programa de la PC lo recibe como un micrófono más. También puedes escuchar en el celular lo que suena en tu PC, o en la PC lo que suena en tu celular.

<p align="center">
  <img src="docs/imagenes/voz.png" width="72%" alt="Ventana de RustWaves con la voz llegando">
  <img src="docs/imagenes/movil.png" width="21%" alt="La app del celular enviando su sonido a la PC">
</p>

## Descargar

| Archivo | Para qué |
| :--- | :--- |
| [setup‑rustwaves.exe](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/setup-rustwaves.exe) | **Windows:** instala y, si quieres, baja VB-CABLE |
| [rustwaves.apk](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/rustwaves.apk) | **Android:** la app del celular |
| [setup‑rustwaves.msi](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/setup-rustwaves.msi) | **Por comandos:** solo el programa; en el firewall permite solo redes privadas |
| [RustWaves‑windows‑x64.zip](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/RustWaves-windows-x64.zip) | **Todo en uno:** el instalador y el paquete VB-CABLE |
| [RustWaves‑portable‑x64.zip](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/RustWaves-portable-x64.zip) | **Portable:** usar RustWaves sin instalarlo, con VB-CABLE aparte |
| [RustWaves‑linux‑x64.deb](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/RustWaves-linux-x64.deb) | **Linux (experimental):** Ubuntu, Linux Mint, Debian y Pop!_OS |
| [RustWaves‑linux‑x64.tar.gz](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/RustWaves-linux-x64.tar.gz) | **Linux (experimental):** el programa suelto, para usarlo sin instalar |
| [SHA256SUMS.txt](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/SHA256SUMS.txt) | Huellas para comprobar lo descargado |

> [!IMPORTANT]
> Descarga RustWaves solo de [Releases](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases). Los instaladores de Windows no están firmados: si aparece «Windows protegió su PC», compara la huella con `SHA256SUMS.txt` antes de continuar.

## Usar

**Instalar (PC y celular) → Misma red Wi‑Fi → Escanear el QR → Hablar, escuchar o las dos**

1. En la PC, instala con la casilla **VB-CABLE** marcada y reinicia (solo lo necesita el micrófono).
2. En el celular, instala la app, toca **Leer código QR** y lee el que muestra la PC (la primera vez necesita internet).
3. **Para hablar:** toca el micrófono y, en tu programa, elige **CABLE Output**.
4. **Para escuchar la PC en el celular:** toca el parlante en el celular.
5. **Para escuchar el celular en la PC:** en el celular, elige **Enviar** sobre ese mismo botón y tócalo.

> [!TIP]
> Con los dos encendidos, usa audífonos en el celular para que no haya eco.

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/flujo-es-movil.svg">
    <img src="docs/imagenes/flujo-es.svg" width="720" alt="De instalar a usar: misma red Wi-Fi, emparejar con el QR una vez y, ya conectados, encender el micrófono, el parlante o el envío del sonido del celular; qué elige cada uno y qué lo apaga">
  </picture>
</p>

## El sonido de tu PC en el celular

<p align="center"><img src="docs/imagenes/parlante.png" width="72%" alt="Ventana de RustWaves con el sonido de la PC sonando en el celular"></p>

- **Todo:** todo lo que oirías en la PC, en estéreo. Suena en los dos o, con **Solo el celular**, la PC se calla.
- **Por app:** eliges qué apps van al celular; el resto se queda en la PC. Al apagar, cada app recupera su volumen; si la cerraste antes, la próxima vez que esté abierta con RustWaves en marcha.
- Arranca siempre apagado, también al reconectar. Se enciende desde el celular o desde la PC, con la app abierta en el celular.

## El sonido de tu celular en la PC

<p align="center"><img src="docs/imagenes/enviar.png" width="72%" alt="Ventana de RustWaves con el sonido del celular sonando en la PC"></p>

- **Todo o solo las apps que elijas,** en estéreo. Se enciende con **Enviar** en el celular; en la PC eliges el volumen y por dónde suena.
- El celular se queda en silencio y sus teclas de volumen suben y bajan la PC. Para oírlo en los dos, desmarca **Silenciar este celular**.
- Android pide permiso cada vez, con el mismo diálogo que usa para grabar la pantalla. RustWaves solo copia el sonido.
- Es para música y pódcast: llega con algo de retraso, y en un video se nota. Algunas apps no dejan copiar su sonido.
- No va a la vez que escuchar la PC en el celular. El micrófono sí puede seguir encendido.

## Linux (experimental)

> [!WARNING]
> Probado solo dentro de Windows (WSL, Ubuntu 22.04), donde un celular real se emparejó y su voz llegó al micrófono. Nadie lo ha probado todavía en una PC con Linux de verdad.

- **Solo el micrófono:** la voz del celular llega a tus apps. El parlante, por ahora, es solo de Windows, y el sonido del celular en la PC no se ha probado en Linux.
- Sin VB-CABLE: RustWaves crea un micrófono llamado **RustWaves** mientras está abierto. Pide PipeWire o PulseAudio.
- Instala el `.deb` con `sudo apt install ./RustWaves-linux-x64.deb`, o extrae el `.tar.gz` y sigue su `LEEME.txt`.
- Si tienes cortafuegos, abre el puerto UDP 47800 solo a tu red local.
- En Linux la clave no va cifrada: la protege el permiso del archivo.

## Qué hace

| Función | Detalle |
| :--- | :--- |
| 🎙️ **Micrófono en Windows** | En tus programas eliges **CABLE Output** |
| 🔊 **Parlante** | El sonido de la PC en el celular, todo o app por app |
| 📲 **Enviar** | El sonido del celular en la PC, todo o solo las apps que elijas |
| 〰️ **Ondas en vivo** | Graves, medios y agudos dibujados con lo que de verdad suena, en las dos pantallas |
| 🎧 **Elegir micrófono** | El del celular, uno con cable o, desde Android 12, el de tus audífonos Bluetooth |
| 📷 **Emparejar** | Un código QR, una sola vez |
| 🔁 **Reconexión** | La conexión vuelve sola; tras un corte de más de 30 s, toca otra vez el micrófono |
| 🌙 **Pantalla apagada** | Sigue enviando, con un aviso fijo para silenciar |
| 📞 **Llamadas** | Mientras dura una llamada, queda silenciado y bloqueado |
| 🎛️ **Sonido** | Volumen, captura, nivelar la voz y tres perfiles |
| 🧹 **Filtros y efectos** | Corte de graves y agudos, ruido; anti-pitido en captura natural o sin tratar; radio, voz grave, voz aguda y eco |
| 📶 **Enlace** | Calidad y respuesta a elegir |
| 🌐 **Idiomas** | Español e inglés, en la PC y en el celular |

## Cómo funciona

La voz, el sonido de la PC y el del celular viajan por la misma conexión cifrada.

**Tu voz, del celular a la PC**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/cadena-es-movil.svg">
    <img src="docs/imagenes/cadena-es.svg" width="720" alt="El camino de la voz: el celular la capta, la comprime y la cifra; la PC la descifra, la ordena, la filtra y la entrega a CABLE Input, y tu programa la toma de CABLE Output">
  </picture>
</p>

**El sonido de la PC, al celular**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/sonido-es-movil.svg">
    <img src="docs/imagenes/sonido-es.svg" width="720" alt="El camino del sonido: la PC con Windows captura lo que suena, lo comprime en estéreo y lo cifra; el celular lo descifra, lo ordena y lo toca en su altavoz o sus audífonos">
  </picture>
</p>

**El sonido del celular, a la PC**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/envio-es-movil.svg">
    <img src="docs/imagenes/envio-es.svg" width="720" alt="El camino del sonido: el celular copia lo que suena, lo comprime en estéreo y lo cifra; la PC lo descifra, lo ordena y lo toca en los altavoces o audífonos que elijas">
  </picture>
</p>

**El emparejamiento**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/pareo-es-movil.svg">
    <img src="docs/imagenes/pareo-es.svg" width="720" alt="Emparejamiento: la PC muestra un QR, el celular conecta y manda el código, la PC lo comprueba y desde entonces se reconocen por su huella">
  </picture>
</p>

## Seguridad y privacidad

- **Todo cifrado** (TLS 1.3) y solo entran equipos emparejados.
- **El micrófono solo se enciende con un toque en el celular.** La PC no puede encenderlo.
- **El sonido de la PC solo va a tu celular emparejado** y empieza apagado en cada conexión.
- **El sonido del celular solo se envía cuando tocas Enviar,** y solo a tu PC emparejada. La PC no puede encenderlo ni elegir qué se manda; solo pararlo.
- **No se graba audio** y la PC no escucha fuera de la red local.
- **Por su cuenta, RustWaves solo usa internet para buscar versiones nuevas:** una vez al día lee un archivo pequeño de GitHub. GitHub ve tu dirección IP, como cuando abres esta página; no se manda nada tuyo. Se apaga en **Ajustes → Aspecto → Actualizaciones**.
- Las claves se guardan cifradas: por Windows en la PC y con el almacén de claves de Android en el celular. En Linux la clave solo la protege el permiso del archivo.
- Límites conocidos: alguien dentro de tu red podría estorbar el emparejamiento, y el cifrado no es resistente a computadoras cuánticas.

## Preguntas

<details><summary><b>Discord o WhatsApp no me oyen</b></summary>

Elige **CABLE Output** como micrófono en ese programa. Si no aparece, instala VB-CABLE y reinicia la PC.

</details>

<details><summary><b>No oigo nada en el celular</b></summary>

Deja RustWaves abierto en el celular y toca el parlante. Si la PC suena por **CABLE Input**, elige tus altavoces como salida de Windows; si no, tus llamadas oirían todo lo de la PC por tu micrófono.

</details>

<details><summary><b>¿Funciona por internet?</b></summary>

No. El celular y la PC deben estar en el mismo router, y ningún sonido sale de tu red.

</details>

<details><summary><b>¿Cómo se actualiza?</b></summary>

RustWaves avisa cuando hay una versión nueva, y nada se baja ni se instala sin tu toque. En Windows (instalado con `setup-rustwaves.exe`, o portable) y en Android, **Actualizar** la baja, comprueba nuestra firma y la instala. Android pide confirmar, y Play Protect puede avisar que no conoce al desarrollador o bloquearla: si la bloquea, reintenta y elige **Más detalles → Instalar de todas formas**. Las copias instaladas con el `.msi`, y Linux, abren la página de descarga. Desde la 0.4.0 o una anterior, se actualiza a mano una vez.

</details>

<details><summary><b>¿Puedo usar audífonos Bluetooth?</b></summary>

Sí: toca la pastilla que está sobre el micrófono. Por Bluetooth la voz tiene calidad de llamada.

</details>

<details><summary><b>¿Qué necesito?</b></summary>

- PC con Windows 11 (Linux x64 es experimental).
- Celular con Android 10 o superior, de 64 bits (Android 12 para audífonos Bluetooth).
- Servicios de Google Play, para leer el código QR.
- Los dos en el mismo router, con el puerto UDP 47800.
- [VB-CABLE](https://vb-audio.com/Cable/), en Windows.

</details>

<details><summary><b>¿Cuánto pesa y cuánto consume?</b></summary>

La ventana pesa unos 8 MB, usa unos 80 MB de memoria, entre 11 y 13 % de un núcleo mientras dibuja la voz y cerca de 1 % en reposo (medido el 2026-12-23, versión 0.1.0, solo el micrófono).

| Situación | Resultado |
| :--- | :--- |
| Uso normal | Casi sin paquetes perdidos ni cortes |
| Pantalla apagada 2 min | Cerca de 0,6 % de cortes; el retraso sube unos 20 a 30 ms |
| Wi-Fi fuera 10 s | Vuelve solo; unos 12 s de silencio |

Sin medir: el retraso total de la voz y el aguante de una hora.

</details>

<details><summary><b>¿Cómo lo compilo yo?</b></summary>

Necesitas Rust, CMake y Android Studio con su SDK. `scripts\comprobar-entorno.ps1` dice qué falta.

```powershell
. .\scripts\entorno.ps1
```

```powershell
cargo build --release --locked -p pc
```

```powershell
.\scripts\compilar-movil.ps1 -Apk
```

| Carpeta | Contiene |
| :--- | :--- |
| `crates/enlace` | Emparejamiento y conexión cifrada |
| `crates/audio` | Compresión, colchón y relojes |
| `crates/pc` | Programa de Windows |
| `crates/movil` | El lado del celular, usado desde Kotlin |
| `android/` | Aplicación Android |

</details>

<details><summary><b>¿Qué no hace?</b></summary>

- No envía a la PC las llamadas, los avisos ni las alarmas del celular.
- La ventana no se queda junto al reloj: al cerrarla, el micrófono y el parlante dejan de funcionar.
- Si cambia la dirección de la PC en la red, hay que emparejar de nuevo.
- En Linux no hay parlante, y no está probado en una PC real.
- Probado solo en Windows 11 y en un modelo de celular.

</details>

## Autor y créditos

Hecho por [dithmarpatpar300-lgtm](https://github.com/dithmarpatpar300-lgtm) y publicado bajo la [licencia MIT](LICENSE).

**VB-CABLE** es de VB-Audio ([www.vb-cable.com](https://www.vb-cable.com)) y es *donationware*: toda contribución es bienvenida. Su uso profesional requiere comprar licencias. Las bibliotecas libres que se usan están en [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
