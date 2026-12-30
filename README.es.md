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

<p align="center">
  <a href="https://www.producthunt.com/products/rustwaves"><picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1382916&theme=dark">
    <img src="https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1382916&theme=light" width="250" height="54" alt="RustWaves en Product Hunt">
  </picture></a>
</p>

<p align="center"><a href="README.md">English</a> · <b>Español</b></p>

<p align="center">
  <a href="#descargar">Descargar</a> ·
  <a href="#usar">Usar</a> ·
  <a href="#el-sonido-de-tu-pc-en-el-celular">Parlante</a> ·
  <a href="#el-sonido-de-tu-celular-en-la-pc">Enviar sonido</a> ·
  <a href="#controla-la-música-de-tu-pc">Controlar</a> ·
  <a href="#envía-archivos-fotos-y-enlaces">Archivos</a> ·
  <a href="#si-se-pierde-la-conexión">Reconectar</a> ·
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

Hablas al celular y Discord, WhatsApp, Meet, Zoom o cualquier programa de la PC lo recibe como un micrófono más. También puedes escuchar en el celular lo que suena en tu PC, o en la PC lo que suena en tu celular. Y desde el celular manejas la música de la PC: pausar, cambiar de canción, moverte por ella y subir o bajar el volumen. También al revés: desde la PC pausas la música del celular, cambias de canción y mueves su volumen. Y entre los dos pasas archivos, fotos, enlaces y textos.

<p align="center">
  <img src="docs/imagenes/voz.png" width="72%" alt="Ventana de RustWaves con la voz llegando">
  <img src="docs/imagenes/movil.png" width="21%" alt="La app del celular mandando la voz a la PC, con la música de la PC en un disco">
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

### Celulares probados

| Celular | Qué se probó | PC |
| :--- | :--- | :--- |
| Samsung Galaxy S26 Ultra | Todo: micrófono, parlante, enviar el sonido y pasar archivos | Windows 11 LTSC |
| Honor X6 | Funciona | Windows 11 Pro |
| Samsung Galaxy S25 FE | Micrófono, parlante y enviar el sonido | Windows 11 LTSC |

¿Lo probaste en otro? [Cuéntalo aquí](https://github.com/dithmarpatpar300-lgtm/RustWaves/issues), funcione o no.

## Usar

**Instalar (PC y celular) → Misma red Wi‑Fi → Escanear el QR y escribir el número → Hablar, escuchar o las dos**

1. En la PC, instala con la casilla **VB-CABLE** marcada y reinicia (solo lo necesita el micrófono).
2. En el celular, instala la app, toca **Leer código QR** y lee el que muestra la PC (la primera vez necesita internet). El celular enseña cuatro cifras: escríbelas en la PC.
3. **Para hablar:** toca el micrófono y, en tu programa, elige **CABLE Output**.
4. **Para escuchar la PC en el celular:** toca el parlante en el celular.
5. **Para escuchar el celular en la PC:** en el celular, elige **Enviar** sobre ese mismo botón y tócalo.
6. **Para manejar la música de la PC:** en la PC, enciende **Puede controlar esta PC** en la pestaña **Celulares**; en el celular, toca el disco junto a tu PC.
7. **Para manejar la música del celular:** en el celular, enciende **Manejar mi música** en Ajustes › **Desde la PC**; en la PC, usa los botones de **Parlante**.
8. **Para enviar archivos, fotos o enlaces:** en el celular, toca el disco junto a tu PC o usa **Compartir** en otra app; en la PC, toca **Enviar al celular** o arrástralos a la ventana. Los archivos se aceptan en el otro equipo.

> [!TIP]
> Con el micrófono y el parlante encendidos, usa audífonos en el celular para que no haya eco. ¿Sin wifi? [Conéctalos por cable](#sin-wifi-por-cable-usb).

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/flujo-es-movil.svg">
    <img src="docs/imagenes/flujo-es.svg" width="720" alt="De instalar a usar: misma red Wi-Fi, emparejar una vez con el QR y su número y, ya conectados, encender el micrófono, el parlante o el envío del sonido del celular, qué elige cada uno y qué lo apaga; y enviar archivos, fotos y enlaces en los dos sentidos">
  </picture>
</p>

## El sonido de tu PC en el celular

<p align="center"><img src="docs/imagenes/parlante.png" width="72%" alt="Ventana de RustWaves con el sonido de la PC sonando en el celular"></p>

- **Todo:** todo lo que oirías en la PC, en estéreo. Suena en los dos o, con **Solo el celular**, la PC se calla.
- **Por app:** eliges qué apps van al celular; el resto se queda en la PC. Al apagar, cada app recupera su volumen; si la cerraste antes, la próxima vez que esté abierta con RustWaves en marcha.
- Arranca siempre apagado. Si lo estabas oyendo y la conexión se corta menos de 30 s, sigue solo. Se enciende desde el celular o desde la PC, con la app abierta en el celular.

## El sonido de tu celular en la PC

<p align="center"><img src="docs/imagenes/enviar.png" width="72%" alt="Ventana de RustWaves con el sonido del celular sonando en la PC"></p>

- **Todo o solo las apps que elijas,** en estéreo. Se enciende con **Enviar** en el celular; en la PC eliges el volumen y por dónde suena.
- El celular se queda en silencio y sus teclas de volumen suben y bajan la PC. Para oírlo en los dos, desmarca **Silenciar este celular**.
- Android pide permiso cada vez, con el mismo diálogo que usa para grabar la pantalla. RustWaves solo copia el sonido.
- Es para música y pódcast: llega con algo de retraso, y en un video se nota. Algunas apps no dejan copiar su sonido.
- No va a la vez que escuchar la PC en el celular. El micrófono sí puede seguir encendido.

## Controla la música de tu PC

<p align="center">
  <img src="docs/imagenes/control.png" width="30%" alt="La hoja Tu PC en el celular: la canción, la barra para moverse por ella y los volúmenes">
</p>

- **Un disco junto a tu PC** muestra lo que suena, y su borde sigue la música. Tócalo para abrir los controles; mantenlo apretado para pausar o seguir.
- **Pausa, cambia de canción y muévete por ella** con el dedo. También cambias el volumen de toda la PC o el de un solo programa.
- **La PC decide:** nadie controla nada hasta que enciendes **Puede controlar esta PC** en ese celular. Se quita cuando quieras.
- **En la barra del sistema de Android,** si lo enciendes en los ajustes: ves y manejas la música sin abrir la app. Con el celular bloqueado se ven el título, el artista y la carátula.
- Solo en Windows, y solo con los programas que le cuentan a Windows qué suena. Algunos no dejan moverse por la canción o no dicen cuánto dura.

## Controla la música de tu celular

<p align="center"><img src="docs/imagenes/manejar.png" width="72%" alt="Ventana de RustWaves con la canción que suena en el celular, sus botones y su volumen"></p>

- **Desde la PC,** en **Parlante**: pausa, anterior, siguiente y el volumen del celular. En **Micrófono** quedan a mano pausa y siguiente.
- **En Windows, también sin abrir la ventana:** en el menú del icono junto al reloj, en los controles de música de Windows y con las teclas de música del teclado.
- **El celular decide:** viene apagado y solo se enciende en él, en Ajustes › **Desde la PC** › **Manejar mi música**. Sigue aunque salgas de la app, con un aviso callado para dejar de hacerlo, y se va solo tras 30 min sin la PC. Gasta algo de batería.
- **Qué suena:** con Spotify se ven el título, el artista y por dónde va, si enciendes «Device Broadcast Status» en sus ajustes. Con otras apps, su nombre si lo cuentan (Samsung Music sí, YT Music no). La carátula y mover la canción no: Android pide para eso un permiso, y Play Protect puede bloquear las apps de fuera de la tienda que lo piden: en nuestra prueba lo hizo.
- **Las ondas son de lo que suena de verdad.** Hace falta que RustWaves ya tenga el permiso del micrófono; el micrófono no se enciende.
- **La música la empiezas tú en el celular.** YT Music sin Premium se calla al dejar de verse: ahí solo se mueve el volumen.
- Los dos deben tener la 0.6.5 o una posterior; para ver qué suena, la 0.6.6.

## Envía archivos, fotos y enlaces

<p align="center">
  <img src="docs/imagenes/archivos.png" width="72%" alt="Ventana de RustWaves con la pregunta antes de guardar lo que envía el celular">
  <img src="docs/imagenes/archivos-movil.png" width="21%" alt="La misma pregunta en el celular, cuando envía la PC">
</p>

- **Desde el celular:** toca el disco junto a tu PC y, en **Archivos y enlaces**, elige fotos, archivos, una foto que tomes en el momento o **Lo copiado**. También desde otra app, con **Compartir** › RustWaves.
- **Leer un código:** en esa misma lista, lee un código QR o de barras con el celular y manda lo que dice a la PC. De un wifi va solo la clave, tapada. Leer un código nunca abre nada ni empareja.
- **Desde la PC:** toca **Enviar al celular**, arrastra a la ventana o pulsa Ctrl + V, también con una captura. En Windows, además, desde el menú del icono junto al reloj.
- **Con tus teclas, en Windows:** elige unas en Ajustes › **Atajo de teclado** y envía lo copiado desde cualquier programa. Siempre te enseña qué va a salir antes de enviarlo.
- **¿El celular no está conectado?** Lo que arrastres o elijas lo espera 10 minutos y sale cuando abras RustWaves en él. Espera un envío a la vez y, si cierras RustWaves en la PC, se olvida.
- **Quien recibe decide:** ningún archivo se guarda sin **Aceptar**, y hay 60 s para hacerlo. Queda en **Descargas › RustWaves**, sin reemplazar a otro, y RustWaves nunca lo abre solo. En Windows, **Copiar** deja listas para pegar las fotos, los videos, la música, los PDF y los documentos.
- **Los programas** también pasan, con una advertencia aparte. Lo mismo un tipo de archivo que RustWaves no conoce. Los accesos directos no pasan.
- **Un enlace o un texto corto** no pregunta: se ve en el otro equipo, y tú decides si lo abres o lo copias. No se guarda.
- **El sonido va primero:** si a la vez pasa voz o música, el archivo va más lento.
- Hasta 100 archivos por envío, de 2 GB cada uno y 4 GB en total. Los dos deben tener la 0.7.0 o una posterior; lo nuevo de la 0.8.0 solo pide actualizar el lado donde se usa.

> [!NOTE]
> No es lo mismo que **Enviar**, sobre el botón del parlante: ese manda [el sonido del celular](#el-sonido-de-tu-celular-en-la-pc).

## Si se pierde la conexión

<p align="center">
  <img src="docs/imagenes/buscar.png" width="52%" alt="El celular sin señal con el botón Buscar mi PC, y al volver, la tarjeta que dice qué pasó">
</p>

- **Vuelve solo.** Si el router le dio otra dirección a tu PC, el celular la busca por su nombre en tu red, sin leer el código otra vez. Con **Buscar mi PC** la busca al momento.
- **Te dice qué pasó:** la PC estaba dormida, estuvo apagada, cambió de dirección o cuánto duró el corte. Sin wifi, o en otra red, también lo dice.
- **Buscar nunca enciende el micrófono.** Tras un corte de más de 30 s, tócalo otra vez. Si estabas oyendo la PC, también vuelve sola cuando el corte dura menos de 30 s; si dura más, toca otra vez el parlante.
- Los dos deben tener la 0.6.4 o una posterior, y haberse conectado una vez con ella. Algunas redes, como las de invitados o las de trabajo, no dejan pasar la pregunta.

## Sin wifi: por cable USB

<p align="center"><img src="docs/imagenes/cable.png" width="72%" alt="Ventana de RustWaves con el celular conectado por cable"></p>

- En la PC, abre **?** → **¿No conecta?** → **Conectar por cable**. La página te lleva paso a paso y muestra qué falta.
- La primera vez se lee un código QR y se escribe en la PC el número que enseña el celular. Al volver al wifi, el celular se conecta solo.

> [!WARNING]
> Mientras el celular comparte internet por USB, la PC usa ese internet aunque tenga el suyo, y puede gastar tus datos móviles.

## Con Radixdot, la isla para Windows

Radixdot es una isla dinámica para Windows 11, del mismo autor. Todavía no está publicada; RustWaves ya viene listo para ella. Con los dos programas abiertos, la isla muestra cuándo te oyen y sus ondas siguen tu voz. Desde ahí puedes silenciarte y volver a hablar, pasar el sonido de la PC al celular, parar la música del celular y abrir RustWaves.

La isla nunca puede encender el micrófono. Los dos programas se hablan dentro de tu PC, sin usar la red y sin pasarse sonido. Es opcional: cada uno funciona sin el otro.

## Linux (experimental)

> [!WARNING]
> Probado solo dentro de Windows (WSL, Ubuntu 22.04), donde un celular real se emparejó y su voz llegó al micrófono. Nadie lo ha probado todavía en una PC con Linux de verdad.

- **Lo probado es el micrófono:** la voz del celular llega a tus apps. El parlante y el control de la música de la PC, por ahora, son solo de Windows. El sonido del celular en la PC, los botones para su música y el envío de archivos no se han probado en Linux.
- **Para enviar archivos** se arrastran a la ventana: no hay botón para elegirlos, Ctrl + V ni avisos. Lo que llega no lleva marca ni pasa por un antivirus, y un texto se guarda en vez de copiarse.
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
| 🎵 **Controlar la PC** | Pausa, canción, posición y volumen de la música de la PC, desde el celular (Windows) |
| ⏯️ **Controlar el celular** | Pausa, canción y volumen de la música del celular, desde la PC. En Windows, también con las teclas de música |
| 📁 **Archivos y enlaces** | Archivos, fotos, programas, enlaces y textos, del celular a la PC y al revés. Los archivos se guardan solo si los aceptas |
| 🔌 **Por cable** | Sin wifi, por USB, con una página que te guía |
| 〰️ **Ondas en vivo** | Graves, medios y agudos dibujados con lo que de verdad suena, en las dos pantallas |
| 🎧 **Elegir micrófono** | El del celular, uno con cable o, desde Android 12, el de tus audífonos Bluetooth |
| 📷 **Emparejar** | Un código QR y un número de cuatro cifras, una sola vez |
| 🔁 **Reconexión** | La conexión vuelve sola, también si la PC cambia de dirección, y dice por qué se cortó; tras más de 30 s, toca otra vez el micrófono |
| 🔋 **Baterías** | La del celular, sus audífonos y su reloj se ven en la PC. En Windows avisa si al celular o a los audífonos les queda poca mientras los usas. La de una laptop se ve en el celular |
| 🌙 **Pantalla apagada** | Sigue enviando, con un aviso fijo para silenciar |
| 🕒 **Junto al reloj** | En Windows, la X lo esconde y el sonido sigue; su icono tiene un menú |
| ⌨️ **Atajo** | Ctrl + Alt + M te silencia desde cualquier programa de Windows. Viene apagado: se enciende, o se cambian las teclas, en Ajustes › **Atajo de teclado**. Ahí mismo eliges otras para enviar lo copiado al celular |
| ⚡ **Botón rápido** | Enciende el micrófono desde la barra de Android, sin buscar la app |
| 🩺 **¿No conecta?** | Revisa la red, el firewall y el cable virtual, arregla lo que puede y copia un informe para pedir ayuda |
| 📞 **Llamadas** | Sigues oyendo la PC; tu micrófono hacia ella se apaga y queda bloqueado. Cuando acabe, tócalo para volver |
| 🎛️ **Sonido** | Volumen, captura, igualar la voz (también si hablas lejos) y tres perfiles |
| 🧹 **Filtros y efectos** | Limpiar mientras hablas; corte de graves y agudos, ruido; anti-pitido en captura natural o sin tratar; radio, voz grave, voz aguda y eco |
| 📶 **Enlace** | Calidad y respuesta a elegir |
| 🔤 **Letras** | Fuente, tamaño, grosor y cursiva a tu gusto, también con las fuentes que tengas |
| 🌐 **Idiomas** | Español e inglés, en la PC y en el celular |

## Cómo funciona

La voz, el sonido de la PC, el del celular, el control de la música y los archivos viajan por la misma conexión cifrada.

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

**El control de la música de la PC**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/mando-es-movil.svg">
    <img src="docs/imagenes/mando-es.svg" width="720" alt="El camino de una orden: el celular la manda cifrada; la PC con Windows comprueba que es el celular emparejado y que tiene permiso, y se la pasa al programa que suena">
  </picture>
</p>

**El control de la música del celular**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/manejo-es-movil.svg">
    <img src="docs/imagenes/manejo-es.svg" width="720" alt="El camino de una orden: la PC la manda cifrada; el celular comprueba que es su PC emparejada y que tiene permiso, y manda la tecla a la app de música, como unos audífonos">
  </picture>
</p>

**Un archivo, en los dos sentidos**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/archivos-es-movil.svg">
    <img src="docs/imagenes/archivos-es.svg" width="720" alt="El camino de un archivo: quien envía lo elige y lo confirma, y van solo el nombre y el tamaño; quien recibe tiene 60 segundos para aceptarlo; entonces viaja cifrado y se guarda en Descargas › RustWaves, en Windows con la marca de que vino de fuera, y no se abre solo">
  </picture>
</p>

**Encontrar tu PC tras un corte**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/busca-es-movil.svg">
    <img src="docs/imagenes/busca-es.svg" width="720" alt="Encontrar la PC: el celular prueba las direcciones que recuerda y pregunta por el nombre de la PC en la red local; solo se queda con la que tiene la huella emparejada, y entonces dice qué pasó">
  </picture>
</p>

**El emparejamiento**

<p align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="docs/imagenes/pareo-es-movil.svg">
    <img src="docs/imagenes/pareo-es.svg" width="720" alt="Emparejamiento: la PC muestra un QR, el celular conecta y manda el código, la PC le manda cuatro cifras, tú las escribes en la PC y desde entonces se reconocen por su huella">
  </picture>
</p>

## Seguridad y privacidad

- **El sonido, el control, los archivos y todo lo que se cuentan los dos equipos va cifrado** (TLS 1.3), y solo entran equipos emparejados.
- **Leer el código QR no basta para entrar.** El celular que lo lee enseña un número de cuatro cifras, y solo queda emparejado cuando lo escribes en la PC: hay un minuto y tres intentos. Así, quien le tome una foto al código no entra. Escribe solo el número que ves en tu celular; si no muestra ninguno, pulsa **No es mi celular**. Los dos deben tener la 0.9.0: una PC anterior no pide el número, y un celular anterior no puede emparejarse con una PC nueva.
- **El micrófono solo se enciende con un toque en el celular.** La PC no puede encenderlo.
- **El sonido de la PC solo va a tu celular emparejado** y empieza apagado; solo sigue por su cuenta tras un corte de menos de 30 s, si ya lo oías.
- **El sonido del celular solo se envía cuando tocas el botón del parlante con Enviar elegido,** y solo a tu PC emparejada. La PC no puede encenderlo ni elegir qué se manda; solo pararlo.
- **El celular solo controla la música de la PC si tú lo permites en la PC.** El permiso vale para música y volumen, nada más. Sin permiso, la PC no manda ni los títulos.
- **La PC solo controla la música del celular si tú lo permites en el celular.** Vale para pausa, cambio de canción y volumen, y solo para esa PC. El celular cuenta si algo suena, su volumen, el nombre de la app y, con Spotify, la canción; las ondas son seis cifras, no el sonido. No sale de tu red.
- **Ningún archivo se guarda si no lo aceptas en el equipo que lo recibe.** Después de tres rechazos seguidos, ese equipo no pregunta más durante 10 min. Si no quieres recibir, apágalo en la PC, en **Celulares**, y en el celular, en Ajustes › **Desde la PC**.
- **En Windows, lo que llega queda marcado como venido de fuera,** como lo que bajas de internet; en un disco que no admite esa marca, un programa no se guarda. Los programas, los comprimidos, los documentos con macros y los tipos desconocidos se le entregan a Windows para que tu antivirus los mire. Nada de eso promete que un archivo sea inofensivo: guarda solo lo que esperas.
- **Para encontrar tu PC, el celular pregunta por su nombre en el wifi en el que esté,** también fuera de casa. Esa pregunta no va cifrada: quien esté en ese wifi puede ver el nombre de tu PC. Solo entra la PC emparejada: se comprueba su huella.
- **Los dos se cuentan lo justo, cifrado:** la PC, su nombre, sus direcciones en tu red, cuánto lleva encendida y cuándo durmió; y cada uno, su batería. El celular cuenta también el nombre y la batería de los aparatos que tiene conectados, nunca su dirección: solo si tocas **Ver batería** y, desde Android 12, das el permiso. No sale de tu red.
- **No se graba audio** y la PC no escucha fuera de la red local.
- **Por su cuenta, RustWaves solo usa internet para buscar versiones nuevas:** una vez al día lee un archivo pequeño de GitHub. GitHub ve tu dirección IP, como cuando abres esta página; no se manda nada tuyo. Se apaga en **Ajustes → Acerca de RustWaves → Buscar una vez al día**, en la PC y en el celular.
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

No. El celular y la PC deben estar en el mismo router o unidos por cable USB, y ni el sonido ni los archivos salen de tu red.

</details>

<details><summary><b>¿Cómo se actualiza?</b></summary>

RustWaves avisa cuando hay una versión nueva, y nada se baja ni se instala sin tu toque. En Windows (instalado con `setup-rustwaves.exe`, o portable) y en Android, **Actualizar** la baja, comprueba nuestra firma y la instala. Android pide confirmar, y Play Protect puede avisar que no conoce al desarrollador o bloquearla: si la bloquea, reintenta y elige **Más detalles → Instalar de todas formas**. Las copias instaladas con el `.msi`, y Linux, abren la página de descarga. Desde la 0.4.0 o una anterior, se actualiza a mano una vez.

</details>

<details><summary><b>¿Puedo usar audífonos Bluetooth?</b></summary>

Sí: toca la pastilla que está sobre el micrófono. Por Bluetooth la voz tiene calidad de llamada.

</details>

<details><summary><b>Estoy en una sala de Discord, ¿cómo lo uso?</b></summary>

- **Con Discord en el celular,** sigues oyendo la PC en tus audífonos, junto con la sala.
- **Para oír a tus amigos en la PC,** entra en la sala desde Discord en la PC y elige **CABLE Output** como micrófono (en Linux, **RustWaves**). Si no aparece, instala VB-CABLE. Así ellos suenan en la PC y tú hablas por el celular. La voz de una llamada del celular no se puede enviar a la PC, porque Android no se la da a ninguna app.

</details>

<details><summary><b>No puedo controlar la música de la PC</b></summary>

En la PC, abre **Celulares** y enciende **Puede controlar esta PC** en tu celular. Los dos deben tener la 0.6.0 o una posterior. Si un programa no aparece, es que no le cuenta a Windows qué está sonando.

</details>

<details><summary><b>No puedo controlar la música del celular</b></summary>

En el celular, enciende **Manejar mi música** en Ajustes › **Desde la PC**. Los dos deben tener la 0.6.5 o una posterior. Si tocaste **Dejar de hacerlo**, o pasaron más de 30 min sin la PC, abre la app otra vez. Con YT Music sin Premium, los botones solo funcionan mientras esté a la vista.

</details>

<details><summary><b>No puedo enviar un archivo</b></summary>

Los dos deben tener la 0.7.0 o una posterior. Desde la PC, lo que arrastras o eliges espera 10 minutos a que abras RustWaves en el celular; lo copiado, y lo que envías desde el celular, pide que estén conectados. En el equipo que recibe hay 60 s para aceptar; con la PC bloqueada, contesta que no hay nadie. Si dice que no recibe, enciéndelo en **Celulares** (PC) o en Ajustes › **Desde la PC** (celular). Solo va un envío a la vez. Si se corta, lo que ya llegó se queda, y **Enviar el resto** manda lo que falta. Una carpeta se envía como `.zip`.

</details>

<details><summary><b>¿Qué necesito?</b></summary>

- PC con Windows 11 (Linux x64 es experimental).
- Celular con Android 10 o superior, de 64 bits (Android 12 para audífonos Bluetooth).
- Servicios de Google Play, para leer códigos: el QR de emparejar y los que envíes.
- Los dos en el mismo router o unidos por cable USB, con el puerto UDP 47800.
- [VB-CABLE](https://vb-audio.com/Cable/), en Windows.

</details>

<details><summary><b>¿Cuánto pesa y cuánto consume?</b></summary>

El programa de Windows pesa unos 13 MB. Lecturas sueltas en una sola PC:

| Situación en la PC | Memoria | Procesador |
| :--- | :--- | :--- |
| Ventana abierta, con el celular emparejado (0.6.0) | unos 100 MB | cerca de 3,5 % de un núcleo |
| Escondido junto al reloj, sin celular (0.5.1) | unos 83 MB | casi nada: 16 ms en 10 s |
| Dibujando la voz (0.1.0) | unos 80 MB | de 11 a 13 % de un núcleo |

La conexión, medida con la 0.1.0 y solo el micrófono:

| Situación | Resultado |
| :--- | :--- |
| Uso normal | Casi sin paquetes perdidos ni cortes |
| Pantalla apagada 2 min | Cerca de 0,6 % de cortes; el retraso sube unos 20 a 30 ms |
| Wi-Fi fuera 10 s | Vuelve solo; unos 12 s de silencio |

Desde la 0.7.1, RustWaves va en Windows un paso por delante de los programas normales, para que la ventana conteste aunque la PC esté llena. No se midió si un juego lo nota.

Sin medir: el retraso total de la voz, el aguante de una hora y cuánta batería gasta.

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
| `crates/novedad` | Las versiones y el anuncio firmado de una nueva |
| `crates/paquete` | El instalador de Windows |
| `android/` | Aplicación Android |

</details>

<details><summary><b>¿Qué no hace?</b></summary>

- No envía a la PC las llamadas, los avisos ni las alarmas del celular.
- En Linux no se queda junto al reloj: al cerrar la ventana, el micrófono deja de funcionar. En Windows, la X la esconde y se cierra con clic derecho en su icono.
- Si la PC cambia de dirección en una red que no deja buscarla por su nombre, hay que leer el código otra vez. El celular recuerda las cuatro últimas.
- No controla la música de una PC con Linux.
- No muestra la carátula de lo que suena en el celular, ni deja moverse por la canción. El título, solo con Spotify.
- En la ventana de la PC, los títulos en japonés, chino, coreano o árabe salen como cuadros.
- No envía carpetas, no sigue un archivo cortado a la mitad, no guarda un historial de envíos y no acepta archivos sin preguntar.
- En Linux no hay parlante, y no está probado en una PC real.
- Probado solo en Windows 11 y en [estos celulares](#celulares-probados).

</details>

## Autor y créditos

Hecho por [dithmarpatpar300-lgtm](https://github.com/dithmarpatpar300-lgtm) y publicado bajo la [licencia MIT](LICENSE).

**VB-CABLE** es de VB-Audio ([www.vb-cable.com](https://www.vb-cable.com)) y es *donationware*: toda contribución es bienvenida. Su uso profesional requiere comprar licencias. Las bibliotecas libres que se usan están en [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
