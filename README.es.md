<p align="center"><img src="docs/imagenes/logo.svg" width="96" alt="Logo de RustWaves"></p>

<h1 align="center">RustWaves</h1>

<p align="center"><b>Tu celular como micrófono de la PC, por tu propia red y cifrado.</b><br>
Gratis y de código abierto. Sin cuentas, sin anuncios y sin nube.</p>

<p align="center">
  <a href="https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest"><img src="https://img.shields.io/github/v/release/dithmarpatpar300-lgtm/RustWaves?label=versi%C3%B3n&color=d94300" alt="Última versión"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licencia-MIT-d94300" alt="Licencia MIT"></a>
  <img src="https://img.shields.io/badge/Windows-11-d94300" alt="Windows 11">
  <img src="https://img.shields.io/badge/Android-10%2B-d94300" alt="Android 10 o superior">
  <img src="https://img.shields.io/badge/hecho_en-Rust-d94300" alt="Hecho en Rust">
</p>

<p align="center"><a href="README.md">English</a> · <b>Español</b></p>

<p align="center">
  <a href="#descargar">Descargar</a> ·
  <a href="#usar">Usar</a> ·
  <a href="#cómo-funciona">Cómo funciona</a> ·
  <a href="#seguridad-y-privacidad">Seguridad</a> ·
  <a href="#preguntas">Preguntas</a>
</p>

<p align="center"><img src="docs/imagenes/hilo.svg" width="100%" alt="La voz viaja del celular a la PC"></p>

<p align="center">
  <a href="https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/setup-rustwaves.exe"><img src="docs/imagenes/boton-windows-es.svg" width="272" alt="Descargar para Windows"></a>
  <a href="https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/rustwaves.apk"><img src="docs/imagenes/boton-android-es.svg" width="272" alt="Descargar para Android"></a>
</p>

Hablas al celular y Discord, WhatsApp, Meet, Zoom o cualquier programa de la PC lo recibe como un micrófono más.

<p align="center">
  <img src="docs/imagenes/voz.png" width="72%" alt="Ventana de RustWaves con la voz llegando">
  <img src="docs/imagenes/movil.png" width="21%" alt="La app del celular, lista para hablar">
</p>

## Descargar

| Archivo | Para qué |
| :--- | :--- |
| [setup‑rustwaves.exe](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/setup-rustwaves.exe) | **Windows:** instala y, si quieres, baja VB-CABLE |
| [rustwaves.apk](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/rustwaves.apk) | **Android:** la app del celular |
| [setup‑rustwaves.msi](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/setup-rustwaves.msi) | **Por comandos:** solo el programa; en el firewall permite solo redes privadas |
| [RustWaves‑windows‑x64.zip](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/RustWaves-windows-x64.zip) | **Todo en uno:** el instalador y el paquete VB-CABLE |
| [RustWaves‑portable‑x64.zip](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/RustWaves-portable-x64.zip) | **Portable:** usar RustWaves sin instalarlo, con VB-CABLE aparte |
| [SHA256SUMS.txt](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases/latest/download/SHA256SUMS.txt) | Huellas para comprobar lo descargado |

> [!IMPORTANT]
> Descarga RustWaves solo de [Releases](https://github.com/dithmarpatpar300-lgtm/RustWaves/releases). Los instaladores de Windows no están firmados: si aparece «Windows protegió su PC», compara la huella con `SHA256SUMS.txt` antes de continuar.

## Usar

1. En la PC, instala con la casilla **VB-CABLE** marcada y reinicia.
2. En el celular, instala la app, toca **Leer código QR** y lee el que muestra la PC (la primera vez necesita internet).
3. Toca el micrófono y, en tu programa, elige **CABLE Output**.

> [!TIP]
> Usa audífonos en la PC para que no haya eco.

## Qué hace

| Función | Detalle |
| :--- | :--- |
| 🎙️ **Micrófono en Windows** | En tus programas eliges **CABLE Output** |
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

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/cadena-es-movil.svg">
    <img src="docs/imagenes/cadena-es.svg" width="720" alt="El camino de la voz: el celular la capta, la comprime y la cifra; la PC la descifra, la ordena, la filtra y la entrega a CABLE Input, y tu programa la toma de CABLE Output">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/pareo-es-movil.svg">
    <img src="docs/imagenes/pareo-es.svg" width="720" alt="Emparejamiento: la PC muestra un QR, el celular conecta y manda el código, la PC lo comprueba y desde entonces se reconocen por su huella">
  </picture>
</p>

## Seguridad y privacidad

- **Todo cifrado** (TLS 1.3) y solo entran equipos emparejados.
- **El micrófono solo se enciende con un toque en el celular.** La PC no puede encenderlo.
- **No se graba audio** y la PC no escucha fuera de la red local.
- Las claves se guardan cifradas: por Windows en la PC y con el almacén de claves de Android en el celular.
- Límites conocidos: alguien dentro de tu red podría estorbar el emparejamiento, y el cifrado no es resistente a computadoras cuánticas.

## Preguntas

<details><summary><b>Discord o WhatsApp no me oyen</b></summary>

Elige **CABLE Output** como micrófono en ese programa. Si no aparece, instala VB-CABLE y reinicia la PC.

</details>

<details><summary><b>¿Funciona por internet?</b></summary>

No. El celular y la PC deben estar en el mismo router, y tu voz no sale de tu red.

</details>

<details><summary><b>¿Puedo usar audífonos Bluetooth?</b></summary>

Sí: toca la pastilla que está sobre el micrófono. Por Bluetooth la voz tiene calidad de llamada.

</details>

<details><summary><b>¿Qué necesito?</b></summary>

- PC con Windows 11.
- Celular con Android 10 o superior, de 64 bits (Android 12 para audífonos Bluetooth).
- Servicios de Google Play, para leer el código QR.
- Los dos en el mismo router, con el puerto UDP 47800.
- [VB-CABLE](https://vb-audio.com/Cable/).

</details>

<details><summary><b>¿Cuánto pesa y cuánto consume?</b></summary>

La ventana pesa unos 8 MB, usa unos 80 MB de memoria, entre 11 y 13 % de un núcleo mientras dibuja la voz y cerca de 1 % en reposo (medido el 2026-12-23).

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

- No envía el sonido de la PC al celular.
- La ventana no se queda junto al reloj: al cerrarla, el micrófono deja de funcionar.
- Si cambia la dirección de la PC en la red, hay que emparejar de nuevo.
- Probado solo en Windows 11 y en un modelo de celular.

</details>

## Autor y créditos

Hecho por [dithmarpatpar300-lgtm](https://github.com/dithmarpatpar300-lgtm) y publicado bajo la [licencia MIT](LICENSE).

**VB-CABLE** es de VB-Audio ([www.vb-cable.com](https://www.vb-cable.com)) y es *donationware*: toda contribución es bienvenida. Su uso profesional requiere comprar licencias. Las bibliotecas libres que se usan están en [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
