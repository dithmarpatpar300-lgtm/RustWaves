<h1 align="center">Historial de cambios</h1>

<p align="center"><a href="CHANGELOG.md">English</a> · <b>Español</b></p>

Qué cambió en cada versión de [RustWaves](README.es.md), qué se midió y qué sigue sin probar. La más nueva va primero.

Las cinco primeras versiones salieron el mismo día, el 2026-12-24, la 0.5.0 un día después, la 0.6.0 y la 0.6.1 dos días después, la 0.6.2, la 0.6.3, la 0.6.4 y la 0.6.6 tres, la 0.7.0 cuatro, la 0.7.1 y la 0.8.0 cinco, y la 0.9.0 seis. Ninguna tuvo semanas de uso antes de la siguiente. Las horas son UTC−5.

## 0.9.0 · 2026-12-30

Leer el código ya no basta para emparejarse.

**Nuevo**

- **El número al emparejar.** Al leer el código QR, el celular enseña cuatro cifras y tú las escribes en la PC. Hasta entonces no entra: ni voz, ni sonido, ni control, ni archivos. Antes, quien leyera el código en los 2 minutos que está a la vista quedaba emparejado, también con una foto. Hay un minuto y tres intentos.
- **«No es mi celular».** Si la PC pregunta y tu celular no muestra ningún número, otra persona leyó el código: púlsalo y no entra.
- **Avisos que dicen qué pasó.** Si la PC no te deja entrar, se acaba el tiempo, se corta la conexión o el código ya no sirve, el celular lo dice y te dice qué hacer.

**Cambia**

- **Para que se pida el número, los dos necesitan la 0.9.0.** Con la PC nueva, un celular con una versión anterior no se puede emparejar, y la PC lo dice; con una PC anterior, el celular nuevo se empareja sin número. Los que ya estaban emparejados siguen igual, sin escribir nada.
- Al esconder la ventana de la PC se anula el código que estuviera a la vista.
- El texto de los botones claros de la PC se lee más limpio, sobre todo con otra fuente.

**Mira tu lista**

- El número solo protege desde ahora. En la PC, abre **Celulares** y olvida cualquiera que no conozcas.

**Todavía no**

- El número no ayuda si escribes el que te dicta otra persona: escribe solo el que ves en tu celular.
- Si pasas a otra app mientras el celular enseña el número, Android puede cortar la conexión, y hay que leer el código nuevo.
- Se probó en una PC con Windows 11 y un Galaxy S26 Ultra, y en un emulador de Android. En Linux solo se corrieron las pruebas del código.

## 0.8.0 · 2026-12-29

Enviar cuesta menos pasos.

**Nuevo**

- **Copiar lo que llega (Windows).** Cuando la PC guarda lo que envió el celular, **Copiar** lo deja listo para pegarlo en otro programa. Sale con fotos, videos, música, PDF y documentos. No sale con programas, comprimidos, documentos que puedan traer macros (también .doc, .xls y .ppt) ni tipos que RustWaves no conoce; con uno de esos en el envío, no sale para ninguno.
- **Leer un código (celular).** En **Archivos y enlaces**: lee un código QR o de barras y, tras confirmarlo, lo manda a la PC. De un wifi solo va la clave, tapada; los códigos de verificación en dos pasos también van tapados. El QR con que se empareja una PC no se envía ni empareja desde ahí.
- **Teclas para enviar lo copiado (Windows).** Las eliges en Ajustes › **Atajo de teclado**; vienen sin poner. Desde cualquier programa abren la confirmación de siempre: nada sale hasta que la aceptas. Si la ventana estaba escondida o minimizada, después vuelve a estarlo.
- **El envío espera al celular.** Lo que arrastras o eliges con el celular sin conectar espera 10 minutos y sale cuando abres RustWaves en él. Solo va a ese celular, espera uno a la vez y no se guarda en el disco: al cerrar RustWaves se olvida, y antes te lo pregunta.

**Cambia**

- Ctrl + C, Ctrl + V y Ctrl + X ya no se pueden elegir como atajo para silenciarte: dejarían de copiar y pegar en toda la PC.

**Todavía no**

- En Linux no están **Copiar** ni las teclas.
- Lo copiado con Ctrl + V o con las teclas no espera al celular: pide que esté conectado.
- Se probó en una PC con Windows 11 y un Galaxy S26 Ultra, y en un emulador de Android. Cómo pega cada programa lo que deja **Copiar** depende de ese programa.

## 0.7.1 · 2026-12-29

La ventana no se atasca con la PC llena, y el celular gasta menos.

**Mejorado**

- **En Windows, la ventana responde con el procesador al 100 %.** RustWaves va un paso por delante de los programas normales, y en las animaciones dibuja como mucho unos 200 cuadros por segundo. En una copia de prueba, el cuadro más lento de una animación bajó de 122 a 7 ms.
- **Con el micrófono encendido, sin hablar y con la app a la vista, la app del celular gasta menos de la mitad:** solo se redibuja cuando algo cambia. En un emulador bajó de 35 a 14,5 % de un núcleo. Mientras hablas, la diferencia es menor y no se midió. Con la app fuera de la vista gasta lo mismo que antes.
- **La voz llega más pareja con el celular cargado:** enviarla tiene ahora prioridad de sonido. En un emulador al 100 %, las esperas de más de 40 ms bajaron de 13 a 1 en 44 s.
- **Apagar el micrófono corta la voz en el mismo toque,** y ni encenderlo ni apagarlo detiene la pantalla mientras Android lo prepara.
- **Con 100 archivos,** la ventana que pregunta si los aceptas se dibuja unas ocho veces más rápido.
- La lista de fuentes de la PC y la de apps del celular se recuerdan, y se ponen al día por detrás.

**Corregido**

- Al reabrir la app enseguida, podía quedarse en «Buscando la PC» con la PC encendida.
- Con la PC cargada, el celular podía decir «no respondió» aunque la canción sí hubiera cambiado: ahora la PC espera 2 s y no 1.
- Mover la canción de foobar2000 desde el celular podía cortar un instante la voz.
- Al despertar la PC con **Por app** encendido, podía ponerse a enviar silencio por todo el rato que estuvo dormida.

**Todavía no**

- Abrir RustWaves no es más rápido, ni en la PC ni en el celular.
- Con la PC llena, RustWaves pasa por delante de otros programas. Gasta poco, pero no se midió si un juego lo nota.
- Las cifras son de una sola PC con Windows 11 y de un emulador de Android. En un celular se probó solo en un Galaxy S26 Ultra con esa PC, sin medir: también con foobar2000 y al despertar la PC.

## 0.7.0 · 2026-12-28

Archivos, fotos, enlaces y textos entre el celular y la PC, en los dos sentidos.

**Nuevo**

- **Desde el celular:** toca el disco junto a tu PC. En **Archivos y enlaces** están **Fotos y videos**, **Archivos**, **Tomar una foto** y **Lo copiado**. También con **Compartir** desde otra app. Nada sale sin que lo confirmes.
- **Desde la PC:** **Enviar al celular**, en la ventana y en el menú del icono junto al reloj; arrastrar a la ventana, o Ctrl + V, también con una captura. Si son más de tres archivos, hay un programa o es algo copiado, antes te lo enseña.
- **Ningún archivo se guarda sin que lo aceptes** en el equipo que lo recibe, en 60 s. Va a **Descargas › RustWaves**: con el nombre repetido se numera, no reemplaza a otro. RustWaves nunca lo abre solo.
- **Los programas y los tipos que RustWaves no conoce** llevan su propia advertencia. Entre otros archivos van aparte y apagados: **Aceptar** guarda lo demás. Los accesos directos y los archivos que Windows puede usar sin que los abras no pasan.
- **En Windows, lo que llega queda marcado como venido de fuera.** Los programas, los comprimidos, los documentos con macros y los tipos desconocidos se le entregan a Windows para que tu antivirus los mire.
- **Un enlace o un texto de hasta 1000 letras** se ve en el otro equipo y no se guarda: ahí lo abres o lo copias. Uno más largo viaja como **Texto.txt**. Lo que una app marcó como clave llega tapado y nunca se vuelve archivo. Una dirección con letras poco comunes se enseña sin **Abrir**.
- **El sonido va primero:** si pasa voz o música, el archivo va más lento y lo dice. El celular sigue enviando aunque salgas de la app; si la quitas de recientes, se corta.
- **Si se corta,** lo que ya llegó se queda y **Enviar el resto** manda lo que falta.
- **Recibir se puede apagar:** en la PC, en **Celulares**, para cada celular; en el celular, en Ajustes › **Desde la PC**. Después de tres rechazos seguidos, ese equipo no pregunta más durante 10 min.
- Hasta 100 archivos por envío, de 2 GB cada uno y 4 GB en total. Tiene que quedar 1 GB libre en el equipo que recibe.

**Corregido**

- Al encender **Manejar mi música** sin haber dado el permiso de notificaciones, su aviso callado no se veía. Ahora la app lo pide en ese momento; si dices que no, se enciende igual.
- En Windows, RustWaves abría las páginas web llamando a otro programa por su nombre. Ahora se lo pide directamente a Windows.

**Todavía no**

- **Carpetas:** envíalas como `.zip`. Tampoco sigue un archivo cortado a la mitad, no guarda un historial y no acepta sin preguntar.
- Va un solo envío a la vez, contando los dos sentidos. Con RustWaves cerrado en el celular, la PC no puede enviarle nada.
- Actualiza los dos: con una anterior en uno de ellos no se puede enviar.
- **En Linux** se envía arrastrando a la ventana: no hay botón para elegir, Ctrl + V ni avisos. Lo que llega no lleva marca ni pasa por un antivirus. Un texto se puede guardar, no copiar; una clave, solo verla.
- **Probado solo en un celular.** Con la app terminada, en un Galaxy S26 Ultra y una PC con Windows 11, funcionó: compartir fotos, la foto directa, arrastrar un archivo y pegar una captura, un video grande con sonido y la pantalla apagada, aceptar desde el aviso y enviar un programa. Antes de construirla, un programa de ensayo pasó más de 1 GB en cada sentido con ese celular, cerca del router: no se perdió nada de la voz, faltó un 0,19 % de la música en uno de los sentidos, y el sonido se retrasó 41 ms en el peor caso.
- Sin probar: Android 10 a 16, una PC con Linux de verdad, Descargas en OneDrive o en una memoria USB, y lejos del router.

## 0.6.6 · 2026-12-27

La PC dice qué suena en tu celular, y el volumen va parejo.

**Nuevo**

- **Qué canción suena, con Spotify:** título y artista en **Parlante**, en **Micrófono** y en el menú del icono junto al reloj; por dónde va, en **Parlante** y en ese menú. El título y el artista salen también en los controles de música de Windows. Enciende «Device Broadcast Status» en los ajustes de Spotify; en el celular, Ajustes › **Desde la PC** te dice si ya llega.
- **Con otras apps, su nombre,** si avisan a Android de que suenan. Samsung Music lo hace. YT Music no: ahí solo dice que suena música en tu celular.
- **Ondas de lo que suena en el celular,** medidas de verdad y quietas si no suena nada. El celular manda seis cifras, no el sonido. Hace falta que RustWaves ya tenga el permiso del micrófono; el micrófono no se enciende.
- **«Tu celular no respondió»:** la PC lo dice si pides seguir y no empieza a sonar nada, como con YT Music y la pantalla apagada.
- **Oyendo la PC, un corte de hasta 30 s ya no apaga el sonido:** el celular espera callado y sigue solo. Si mientras tanto te quitaste los audífonos, no suena por el altavoz.

**Corregido**

- **El volumen del celular desde la PC** no se movía en algunos puntos de la barra y saltaba en otros. Ahora la barra solo se para donde el celular puede. En los Samsung que lo permiten, va de 1 en 1.
- Si tocabas otro botón antes de que el celular contestara, ese toque se podía perder.
- En Windows, encender o apagar una VPN en la PC cortaba la conexión aunque el wifi siguiera igual.
- Si VB-CABLE desaparecía un momento, la voz se quedaba en los altavoces. Ahora vuelve al cable sola.
- En Windows, la salida de la voz quedaba abierta sin celular ni micrófono, y eso puede impedir que la PC se suspenda. Ahora se abre al hablar y se suelta después.
- Al despertar la PC se repetían de golpe las tareas atrasadas.
- En Android 10 a 13, el wifi podía ahorrar energía con la pantalla apagada mientras pasaba sonido.

**Todavía no**

- **La carátula, ni mover la canción desde la PC,** ni el título de otras apps. Todo eso pide el «acceso a notificaciones», y Play Protect puede bloquear las apps de fuera de la tienda que lo piden: en nuestra prueba lo hizo.
- En la ventana de la PC, los títulos en japonés, chino, coreano, árabe y otras escrituras se ven como cuadros.
- Si enciendes **Manejar mi música** sin haberle dado a RustWaves el permiso de notificaciones, el aviso callado no se ve. Se apaga igual en Ajustes o quitando la app de recientes.
- Spotify solo avisa cuando algo cambia: al conectar a media canción, el título llega con la siguiente, o al pausar y seguir.
- Actualiza los dos: con una anterior en uno de ellos no se ve qué suena. Desde la 0.6.4 recibes también lo de la 0.6.5, que no se publicó aparte.
- **Probada solo en un Galaxy S26 Ultra con Windows 11:** la canción de Spotify, el volumen de 0 a 10, YT Music con la pantalla apagada y un corte del wifi. Otros celulares y otras apps, sin probar. Lo de Android 10 a 13, la suspensión de la PC, la VPN y VB-CABLE que vuelve no se han visto con equipos reales. No se ha medido cuánta batería gastan las ondas.

## 0.6.5 · llegó con la 0.6.6

La PC maneja la música de tu celular.

**Nuevo**

- **Pausa, sigue y cambia de canción en el celular sin tocarlo.** En la PC, **Parlante** tiene los botones y el volumen del celular, y **Micrófono**, pausa y siguiente. Mientras no suena nada, **Parlante** lo dice.
- **También fuera de la ventana, en Windows:** en el menú del icono junto al reloj, en los controles de música de Windows y con las teclas de música del teclado. Ahí hay pausa, anterior y siguiente; el volumen, solo en **Parlante**.
- **Lo permites tú, en el celular:** Ajustes › **Desde la PC** › **Manejar mi música**. Viene apagado y la PC no puede encenderlo. Vale solo para esa PC: si emparejas otra vez, vuelve a estar apagado.
- **Sigue aunque salgas de la app,** con un aviso callado. Con **Dejar de hacerlo** para hasta que la abras otra vez; si lo tocas con la app a la vista, apaga también el permiso, igual que en Ajustes. Se va solo tras 30 min sin la PC, o si quitas la app de recientes.

**Corregido**

- En Android 10 y 11, el nombre y la batería de tus audífonos y tu reloj se veían en la PC sin que lo pidieras. Ahora también ahí hace falta tocar **Ver batería**.
- Un reloj que ya habías quitado del cargador podía seguir saliendo como «cargando» al volver a la app.
- El estuche de los Galaxy Buds se olvidaba en cada conexión. Ahora se recuerda hasta una hora, sin el rayo de carga: pudo cambiar mientras tanto.
- Si la PC volvía con otra dirección mientras el celular la esperaba por detrás, abrir la app no la buscaba otra vez por su nombre. Ahora sí.
- En Linux, al cambiar de red podía salir por un instante «ya hay un RustWaves abierto» sin que lo hubiera.

**Todavía no**

- Los dos equipos necesitan la 0.6.5. Si la PC tiene una anterior, el celular te pide actualizarla y no gasta batería en esperarla.
- **YT Music sin Premium** se calla al dejar de verse, y desde la PC no se puede despertar: ahí solo se mueve el volumen.
- Empieza tú la música en el celular: la PC no elige canciones ni abre apps. Android tampoco dice si un cambio de canción llegó.
- Mientras **Parlante** muestra un aviso en la columna derecha, como el del eco cuando hablas y oyes la PC a la vez, sus botones y el volumen no salen. Quedan los de **Micrófono**, el menú y las teclas.
- Si suena música en los dos, Windows decide a cuál le llegan las teclas del teclado.
- Si el celular está oyendo la PC y tiene la música de la PC en la barra del sistema, los botones salen apagados: esas teclas le llegarían a RustWaves. Siguen así al dejar de oírla, hasta que vuelvas a poner música en el celular. Mientras envía su sonido a la PC, su volumen se mueve con la barra de siempre.
- **Probada solo en un Galaxy S26 Ultra:** con la pantalla apagada, Samsung Music y Spotify obedecieron en todo. YT Music, sin Premium, solo a la vista. Otras apps y otros celulares, sin probar.
- Mantener la conexión gasta algo de batería; no se ha medido cuánta.
- En Linux están los botones de la ventana, pero no el menú del reloj, los controles del sistema ni las teclas, y nadie lo ha usado en un escritorio Linux real.

## 0.6.4 · 2026-12-27

El celular encuentra tu PC aunque cambie de dirección, y te dice por qué se cortó.

**Nuevo**

- **Encuentra tu PC sin leer el código otra vez.** Si el router le da otra dirección a la PC, el celular la busca por su nombre en tu red. Lo hace solo en cada corte; con **Buscar mi PC** lo haces tú al momento. Solo entra la PC que emparejaste.
- **Al volver, dice qué pasó:** tu PC estaba dormida, estuvo apagada, cambió de dirección o cuánto duró el corte. Si el wifi llegaba débil, también.
- **Sin wifi, o en otra red,** lo dice en vez de quedarse en «Sin señal». Si no hay wifi, te lo abre con un toque. Mientras, lo sigue intentando solo.
- **La batería del celular se ve en la PC,** junto a su nombre. Con 15 % o menos, sin cargar y en uso, la PC te avisa una vez. Si tu PC es una laptop, su batería se ve en el celular.
- **También la de tus audífonos y tu reloj,** los que estén unidos al celular por Bluetooth, hasta cuatro. Desde Android 12, primero toca **Ver batería** en Ajustes › **Desde la PC**: hace falta el permiso «Dispositivos cercanos». En Android 10 y 11 salen solos, sin preguntar. RustWaves no busca otros aparatos. Con los Galaxy Buds se ve también el estuche. Si a los audífonos les queda 10 % o menos y se pueden cortar, la PC te avisa.
- **Mientras el celular o un Galaxy Fit3 cargan, dice cuánto falta.** Lo del celular lo calcula Android; lo del reloj, RustWaves, por eso dice «unos». Sin datos bastantes, solo dice que carga.

**Cambiado**

- Con el celular bloqueado, la tarjeta de la música de la PC muestra siempre el título, el artista y la carátula, aunque Android oculte ahí el contenido de tus avisos. Si no lo quieres, apágala en Ajustes.
- En **Celulares** ya no sale el símbolo ⏯ junto al celular: parecía que estaba sonando algo, y solo decía que puede controlar la PC.

**Corregido**

- Si el celular volvía por otra dirección, a veces la PC le decía que otro celular había tomado su lugar, y dejaba de insistir.
- Al rechazarse un código QR salía un texto técnico en inglés delante del motivo.

**Todavía no**

- Los dos equipos necesitan la 0.6.4 y haberse conectado una vez con ella: ahí el celular aprende el nombre de tu PC.
- Algunas redes no dejan pasar esa pregunta, como las de invitados o las de trabajo. Ahí, si la dirección cambia, hay que leer el código.
- El celular pregunta por el nombre de tu PC en el wifi en el que esté, también fuera de casa, y esa pregunta no va cifrada: quien esté en ese wifi puede verla. No deja entrar a nadie.
- Probado en una PC con Windows 11 y un Galaxy S26 Ultra: la batería del celular, de los audífonos y del reloj en la PC, la carátula con el celular bloqueado, quedarse sin wifi y volver, y cerrar RustWaves en la PC y abrirlo. Que Windows contesta por su nombre se midió desde ese celular: 20 de 20.
- **Sin probar con equipos reales:** reconectarse tras un cambio de dirección, los motivos «estaba dormida» y «estuvo apagada», y la batería de una laptop. Pasaron sus pruebas automáticas, y sus pantallas se vieron en un emulador.
- **Audífonos y relojes:** la forma de leerlos se midió con unos Galaxy Buds Core, un Galaxy Fit3 y un Galaxy S26 Ultra. Otras marcas están sin probar; el aparato que no dice su carga sale como «conectado». El estuche y el reloj llegan por avisos de Samsung sin documentar, que pueden cambiar.
- El Fit3 solo avisa cuando su carga cambia: tras abrir la app puede tardar horas en verse. Lo que falta se comparó con una sola carga: desde 85 % falló por 3 min o menos; antes se queda corto.
- El estuche de los Galaxy Buds también sale solo cuando algo cambia: al abrir la app puede tardar en verse.
- El programa de Linux pasó sus pruebas automáticas, pero esta versión no se usó en un escritorio Linux real. Para que el celular lo encuentre por su nombre, ese Linux necesita Avahi, y en una laptop con dos baterías solo se ve una. Ahí se ven las baterías, pero no hay avisos de batería baja.

## 0.6.3 · 2026-12-27

Tus letras se quedan contigo aunque pruebes otras.

**Mejor**

- **Letras tiene una tercera opción, Personalizado,** en la PC y en el celular. Sale cuando cambias algo en **Por partes** y dice con qué fuente lo hiciste. Antes seguía marcada «Del equipo», aunque casi todo estuviera en otra letra.
- **Probar otra opción ya no borra tus cambios.** Tu personalizado espera guardado y vuelve con un toque, con sus tamaños, grosores y cursivas. Para borrarlo, usa **Volver a lo de fábrica**.
- Lo que ya habías cambiado en la 0.6.2 pasa solo a **Personalizado**.

**Todavía no**

- Hay un solo personalizado en cada equipo: no se guardan varios, y no viaja entre la PC y el celular.
- Probado en una PC con Windows 11 y un Galaxy S26 Ultra. El programa de Linux pasó sus pruebas automáticas, pero esta versión no se usó en un escritorio Linux real.

## 0.6.2 · 2026-12-27

La app se escribe con la letra que tú quieras, y una llamada ya no corta el sonido de la PC.

**Nuevo**

- **Letras,** en Ajustes de la PC y del celular: elige la letra de tu equipo, que es la de fábrica, o una con serifa. **Por partes** cambias la fuente, el tamaño, el grosor y la cursiva de los títulos, el texto, las notas y lo demás. En la PC también se agranda la ventana entera, hasta el 150 %.
- **Tus fuentes, en la PC:** en **Por partes → Otra…** están las que tienes instaladas, cada una escrita con su propia letra, con un buscador. Las de símbolos y las que no tienen ñ no salen.
- **Tus fuentes, en el celular:** abre un archivo .ttf u .otf y úsalo. La app guarda su copia y no pide ningún permiso.

**Mejor**

- **Sigues oyendo la PC durante una llamada,** sea de Discord, de WhatsApp o por número. Antes, al entrar en una sala desde el celular, la PC dejaba de sonar en tus audífonos. Nos lo contó un usuario, y tenía razón. Se calla solo mientras timbra, y con un toque la apagas.
- Tampoco se corta lo que envías del celular a la PC.
- El micrófono hacia la PC se apaga y queda bloqueado durante la llamada, como antes: es de la llamada. Cuando acabe, tócalo para volver.
- **Si se oye peor por el Bluetooth, la app lo dice.** Toca **¿Por qué?** y te cuenta qué pasa y cómo recuperar la calidad. Necesita Android 12 o más nuevo.
- **Por app, en la PC, es más tranquila:** una sola lista sin borde en cada app, así que ya no chocan entre sí. Solo baila el icono de lo que va al celular. Caben cuatro apps enteras; con más, el borde se oscurece donde la lista sigue, y se baja con la rueda o con la barra.
- **foobar2000 ya tiene su barra de avance** en el celular, y se puede mover. No le dice a Windows por dónde va la canción, así que RustWaves lo lee de su ventana, también minimizada. Necesita a la vista su barra de estado y su barra de avance.

**Todavía no**

- La voz de una llamada no se puede enviar a la PC: Android no se la da a ninguna app. Para oír a tus amigos en la PC, entra en la sala desde la PC y usa el celular como micrófono.
- Probado en un emulador, con llamadas por número y con una imitación de la llamada de una app. Con Discord de verdad, en un Galaxy S26 Ultra con audífonos de cable y Bluetooth, la PC siguió sonando. En un celular de verdad falta probarlo con WhatsApp y con una llamada por número.
- **Con audífonos Bluetooth,** todo se oye peor durante una llamada si esta usa su micrófono: el Bluetooth pasa a su modo de llamada, para todas las apps. RustWaves no puede evitarlo. Para conservar la calidad, entra en la sala desde la PC y habla con el micrófono del celular: probado con Discord y unos Galaxy Buds. Con audífonos de cable la calidad casi no cambia: solo baja un poco el volumen.
- Tus fuentes no viajan entre la PC y el celular: cada uno tiene las suyas.

## 0.6.1 · 2026-12-26

Tu voz se oye más limpia, y también si hablas lejos del celular.

**Nuevo**

- **Limpiar mientras hablas:** quita ventiladores y ruido de la calle también cuando hablas, no solo en las pausas. Puede cambiar un poco tu voz. Viene apagado; está en **Ruido y pitidos**.
- **De lejos,** en **Igualar la voz:** sube la voz que llega bajita, porque hablas lejos o porque el micrófono del celular capta poco. Lleva puesta la limpieza, para no subir también el ruido.
- **Copiar informe,** en **¿No conecta?:** copia lo que la PC comprobó, para pegarlo donde pidas ayuda. No lleva nombres, direcciones ni códigos, y RustWaves no lo manda a ningún sitio.

**Mejor**

- El perfil **Llamada** enciende la limpieza al elegirlo. Si ya lo tenías elegido, no cambia hasta que lo toques otra vez.
- Con el lector de pantalla del celular ya se pueden usar las opciones y las barras de los ajustes.
- Al parar el sonido entre la PC y el celular, en cualquiera de los dos sentidos, su onda se apaga desde el lado que lo paró, como la del micrófono. Antes desaparecía de golpe.

**Corregido**

- Si te quitabas los audífonos mientras enviabas tu música, la tecla de volumen hacía sonar el altavoz del celular. Ahora sigue callado y la tecla sigue moviendo la PC.
- Con letra muy grande, el botón «PC y celular» se cortaba. Ahora dice «Ambos».

**Todavía no**

- No quita el eco del cuarto, ni a otra persona que habla, ni promete quitar el teclado.
- Medido con voces sintéticas en inglés y un cuarto simulado: una voz lejana subió unos 21 dB. Con una voz grave y un ventilador casi igual de fuerte queda algo de ruido en las pausas.

**Al actualizar**

- Todo lo nuevo viene apagado: te oyen igual que con la 0.6.0.
- Para limpiar la voz y usar «De lejos» desde el celular, actualiza **la PC y el celular**. Desde la PC funciona aunque el celular tenga la 0.6.0.

## 0.6.0 · 2026-12-26

El celular también controla lo que suena en la PC, y conectar por cable USB ya tiene su propia página.

**Nuevo**

- **Controla la música de la PC desde el celular:** pausar, cambiar de canción y mover el volumen, el de toda la PC o el de un solo programa. Se ven el título, la carátula y por dónde va. Solo en Windows, y solo con los programas que le cuentan a Windows qué suena.
- **La PC decide.** Nadie controla nada hasta que enciendes **Puede controlar esta PC** en ese celular, y se quita cuando quieras.
- **Un disco con lo que suena** junto al dibujo de tu PC. Su borde sigue la música. Tócalo para ver los controles; mantenlo apretado para pausar o seguir.
- **Muévete por la canción** con el dedo, si el programa de la PC lo permite. Algunos no lo permiten o no dicen cuánto dura.
- **Música de la PC en la barra del sistema,** apagada de fábrica. Android y cada marca deciden dónde sale. Con ella encendida, el título se ve con el celular bloqueado, salvo que ahí ocultes el contenido de tus avisos.
- **Conectar por cable USB:** una página te lleva paso a paso. Ojo: mientras compartes por USB, la PC usa el internet del celular, aunque tenga el suyo.

**Arreglado**

- El celular recordaba una sola dirección de la PC: al pasar del cable al wifi no volvía solo. Ahora recuerda hasta cuatro.

**Todavía no**

- Probado a mano en una PC con Windows 11 y un Galaxy S26 Ultra: el disco, la barra de la canción, la barra del sistema, y conectar por cable y volver al wifi.
- Moverse por la canción depende de cada programa. En esa PC, Chrome lo permite; foobar2000, en pausa, ni lo permitía ni decía cuánto dura.
- **Sin probar:** los botones de los audífonos, dos celulares a la vez, una hora seguida, el lector de pantalla, el gasto de batería y esta versión en otros celulares.
- En Linux el celular no controla la música.

**Al actualizar**

- Para controlar la música, actualiza **la PC y el celular**. Con una versión anterior en un lado, el disco lo dice y lo demás debería seguir igual; esa mezcla solo se probó con pruebas automáticas.
- Desde la 0.5.0 recibes también lo de la 0.5.1, la 0.5.2 y la 0.5.3, que no se publicaron aparte.

## 0.5.3 · llegó con la 0.6.0

RustWaves se entiende con Radixdot, la isla para Windows del mismo autor, que todavía no está publicada. Si no la usas, no cambia nada.

- La isla dice **Te oyen** cuando tu micrófono está encendido y sus ondas siguen tu voz. Desde ella puedes silenciarte. **Nunca puede encender el micrófono.**
- Los dos programas se hablan dentro de Windows, sin usar la red y sin pasarse sonido.

## 0.5.2 · llegó con la 0.6.0

**Nuevo**

- **Un atajo para silenciarte** desde cualquier programa, Ctrl + Alt + M. Se cambia o se apaga en los ajustes.
- **¿Por qué no conecta?** Una página revisa la red, el firewall y el cable virtual, y dice qué falta. Lo que puede, lo arregla con un botón.
- **Botón rápido de Android** para encender el micrófono sin buscar la app.

## 0.5.1 · llegó con la 0.6.0

La **X** ya no apaga RustWaves en Windows: lo esconde junto al reloj y el sonido sigue. En el celular solo cambia el número de versión.

**Nuevo**

- **La X esconde la ventana** y RustWaves sigue funcionando. La primera vez, un aviso dice dónde quedó.
- **Un icono junto al reloj.** Un clic abre la ventana. El clic derecho abre un menú para silenciar el micrófono, oír la PC en el celular, parar la música del celular, ir a los ajustes y actualizar.
- **Para cerrarlo del todo:** clic derecho en el icono y **Cerrar RustWaves**.
- **Iniciar con Windows** ahora lo abre escondido.
- Abrirlo otra vez muestra el que ya estaba abierto, en vez de un error.

**Medido**

En una sola PC, sin celular conectado: escondido casi no usa el procesador (16 ms en 10 s) y ocupa unos 83 MB de memoria, lo mismo que con la ventana a la vista.

**Todavía no**

- Probado en una sola PC con Windows 11: a mano con el celular conectado, y al instalar sobre la 0.5.0 con `setup-rustwaves.exe`.
- **Sin probar:** el arranque escondido al reiniciar la PC, el `.msi` con la ventana escondida, abrirlo como administrador y varios monitores con distinta escala.
- En Linux no hay icono: cerrar la ventana sigue apagando RustWaves.

**Si vuelves a la 0.5.0**

- Apaga antes **Iniciar con Windows**. La 0.5.0 no entiende el arranque escondido y muestra un error al entrar. Si ya te pasó, apágalo y enciéndelo de nuevo en sus ajustes.

## 0.5.0 · 2026-12-25

El celular también suena en la PC, como si la PC fuera su parlante. La primera prueba en un celular real no salió bien; tras los arreglos, la segunda sí, pero fue **corta: dos envíos, de 42 y 4 segundos, en un solo celular**.

**Nuevo**

- **Oír en la PC lo que suena en el celular,** en estéreo: todo o solo las apps que elijas. Se enciende con **Enviar** en el celular. En la PC eliges el volumen y la salida, y puedes tocar **Parar**.
- La PC no puede encender el envío ni elegir qué se manda. El sonido nunca sale por el cable del micrófono.
- Mientras envías, el celular se queda en silencio y sus teclas de volumen suben y bajan la PC. Para oírlo en los dos, desmarca **Silenciar este celular**. Al parar recupera su volumen.
- Android pide permiso cada vez, con el mismo diálogo que usa para grabar la pantalla. RustWaves solo copia el sonido, no la pantalla. También hace falta el permiso del micrófono, porque Android lo exige; enviar no enciende el micrófono.
- No se guarda sonido. El celular recuerda qué apps elegiste y le dice su nombre a tu PC para mostrarlo.
- **Ajustes y ayuda, rediseñados** en la PC y en el celular, con una página nueva: **Acerca de RustWaves**. En el celular, las hojas siguen tu dedo al arrastrar su barrita.

**Arreglado**

- Tras un corte breve de wifi, la voz y el sonido de la PC seguían callados aunque la red ya estuviera bien. Pasa en la 0.4.1. En una red simulada ahora vuelven casi al momento.
- Tras más de 5 segundos sin que llegara nada, se perdía el primer medio segundo de sonido.
- En el celular, al apagar **Oír la PC** la pantalla podía quedarse quieta 1 segundo. Ya no espera a que termine el sonido, y en la segunda prueba en un celular real no se quedó quieta.

**Medido**

En una red simulada dentro de una sola PC, no en un wifi real.

| Situación | 0.4.1 | 0.5.0 | |
| :--- | :--- | :--- | :--- |
| Corte de 0,5 a 6 s: la voz vuelve en | 0,6 a 2,4 s | 8 a 37 ms | Mejor * |
| Lo mismo, el sonido de la PC | hasta 2 s; en los de 4 y 6 s no volvió durante la prueba | 3 a 49 ms | Mejor * |
| Red muy lenta en responder (400 ms de ida y vuelta): retraso de la voz | 210 ms | 308 ms | **Peor** * |
| Red lentísima en responder (500 ms), con la música al máximo | llega todo | llega el 83 % de la voz y el 80 % de la música | **Peor** |
| Wifi casi caído (25 KB/s): voz que llega | 90 a 92 % | 100 % en una prueba y 77 % en otra | Depende de la red |

\* Medido antes del último ajuste de la red y no repetido después.

- **Del celular a la PC:** 260 a 270 ms de retraso en una hora simulada, sin silencios; 320 a 390 ms con pérdidas del 1 al 5 % y atascos de hasta 300 ms. Es solo el tramo de la red y la espera de la PC, no el retraso total.
- **Copiar el sonido con el celular bloqueado y en silencio:** 6 min 40 s sin cortes, una sola vez, en un celular real pero con una app de prueba.

**Todavía no**

- **Primera prueba en un celular real, con una versión anterior:** el celular volvió a sonar al subirle el volumen, y hubo cortes. En uno faltaron unos 0,8 segundos: Samsung congeló la app al pasar a las apps recientes, y eso no se puede evitar desde RustWaves.
- **Segunda prueba, con esta versión:** la tecla de subir volumen fue a la PC y el celular volvió a callar en cada paso; al parar recuperó su volumen. No se midieron los cortes.
- **Sin probar mientras se envía, en un celular real:** la tecla de bajar volumen, la pantalla apagada, pasar por las apps recientes, **Parar** en la PC, los audífonos Bluetooth y un corte de wifi. Tampoco una hora seguida, Android 10 a 16, otros modelos ni la salida de sonido en Linux.
- Algunas apps no dejan copiar su sonido. No se envían llamadas, avisos ni alarmas.
- **Enviar** y **Oír la PC** no van a la vez. El micrófono sí puede seguir encendido.
- Una llamada corta el envío, y también unos 30 segundos sin señal. No vuelve solo: hay que tocar **Enviar** y aceptar otra vez el permiso.
- La PC espera al menos 250 ms para que el sonido no se corte. Sirve para música y pódcast; con un video, el sonido irá tarde.
- Si la única app elegida no deja copiar y el celular está en silencio, no se oye en ningún lado. Hay un aviso nuevo para ese caso, probado solo en el emulador.
- Si Android cierra la app a la fuerza mientras envías, el celular sigue en silencio hasta que la abras otra vez. Si además ya habías quitado los audífonos, puede que tengas que tocar el volumen.
- Con todo el sonido elegido, un video que una app muestra sin sonido podría oírse en la PC. No se ha comprobado.

**Al actualizar**

- Para enviar el sonido del celular, actualiza **la PC y el celular**. Con la 0.4.1 en un lado, la voz y el sonido de la PC siguen funcionando (prueba en una PC, no con aparatos, y anterior a los arreglos del corte de wifi).
- Aunque no uses **Enviar**, conviene actualizar los dos. Volver antes tras un corte depende del equipo que envía: el celular para la voz, la PC para su sonido. Si el que recibe sigue en la 0.4.1 y el wifi retiene más de unos 4 segundos y los suelta de golpe, lo nuevo podría tardar hasta cerca de 1 segundo, más que hoy. Sale de leer el código; no se midió con versiones mezcladas.

## 0.4.1 · 2026-12-24, 22:35

RustWaves avisa cuando hay una versión nueva y se actualiza desde la app. El sonido y la conexión no cambiaron.

**Nuevo**

- Busca una versión nueva una vez al día y avisa. Se puede apagar. Nada se baja ni se instala sin tu toque.
- **Actualizar** funciona en Windows (instalado con `setup-rustwaves.exe`, o portable) y en Android. Las copias del `.msi` y Linux abren la página de descarga.
- Cada descarga se comprueba con nuestra propia firma.
- En Windows, si la versión nueva no abre, vuelve la anterior. En Android no hay vuelta atrás.
- La barra de descarga dibuja tres ondas que se mueven según la velocidad.
- Desde esta versión, RustWaves lee por su cuenta un archivo pequeño de GitHub una vez al día. GitHub ve tu dirección IP; no se manda nada tuyo.

**Mejor**

- La PC y el celular se dicen su versión y avisan cuál hay que actualizar.

**Arreglado**

- Con el `.msi`, si la instalación de una versión nueva fallaba, podías quedarte sin ninguna. Se halló leyendo el código, no por un caso real, y no se ha probado con una instalación que falle. No salió en las notas de la versión.

**Todavía no**

- La actualización se ensayó con versiones de prueba en una PC, en el emulador y en un celular real, siempre con Android 17. Una actualización real desde GitHub no ha ocurrido: la primera será la siguiente versión.
- Play Protect bloqueó la actualización en el emulador y en el celular real. Solo se instaló con **Más detalles → Instalar de todas formas**.
- Sin ensayar: la portable en una memoria FAT32 o exFAT, y actualizar desde una cuenta de Windows sin permisos de administrador.
- Tras actualizar en Windows, el archivo bajado queda guardado: unos 4,6 MB en la copia instalada. En la portable también, según el código.
- Si abres la portable por un enlace de carpeta, pueden quedar dos copias abiertas al actualizar.
- Los programas de Windows siguen sin estar firmados.
- Tras un corte breve de wifi, el sonido tarda en volver, igual que en la 0.4.0. Se descubrió después de publicarla.

**Al actualizar**

- Desde la 0.4.0 o una anterior, actualiza **la PC y el celular** a mano, por única vez.
- La 0.4.1 y la 0.4.0 funcionan juntas en los dos sentidos: probado con un celular real y una compilación temprana de la 0.4.1. Con la 0.1.0 a la 0.3.0 solo hay pruebas automáticas y lectura del código.

## 0.4.0 · 2026-12-24, 18:49

El celular también es el parlante de la PC, y llega una versión experimental para Linux.

**Nuevo**

- **Parlante:** escucha en el celular lo que suena en tu PC con Windows, en estéreo. Empieza apagado en cada conexión.
- **Por app:** eliges qué programas van al celular y el resto se queda en la PC. Al apagar, cada uno recupera su volumen; si lo cerraste antes, lo recupera cuando vuelva a estar abierto junto con RustWaves.
- **Solo el celular:** la PC se calla mientras el celular la oye. Su sonido vuelve al apagar, al perder el celular o al cerrar; tras un cierre de golpe, al volver a abrir RustWaves.
- Aviso si Windows está sonando por **CABLE Input**: en ese caso tus llamadas oirían todo lo de la PC.
- Guía para configurar dentro de la app, en la PC y en el celular, con detección de VB-CABLE.
- **Linux x64, experimental:** el celular como micrófono, sin controlador aparte.

**Mejor**

- Las ondas se dibujan con los graves, medios y agudos de lo que de verdad suena, igual en la PC y en el celular.
- Pantalla nueva en el celular: escuchar en un lado y hablar en el otro.
- Con la red atascada se tira el sonido más viejo en vez de mandarlo tarde. Vale también para la voz. No se midió contra la 0.3.0.

**Arreglado**

- **Copiar** en la PC no llegaba al portapapeles de Windows: al pegar no salía nada nuevo. El fallo estaba desde la 0.1.0.
- Si la PC cambiaba de red con el celular conectado y tocabas **Olvidar**, el celular podía seguir mandando voz hasta irse. Se halló leyendo el código, no por un caso real. No salió en las notas de la versión.

**Medido**

- **Parlante, 10,5 minutos:** 1 salto de 210 ms, al llegar una notificación, y cerca de 0,15 s sin sonido en total. Un celular real, wifi de casa, pantalla casi siempre apagada, una sola vez y con una compilación anterior a la publicada.
- No hay medida del consumo con el parlante ni con las ondas nuevas.

**Todavía no**

- Linux se probó solo dentro de Windows (WSL), con un celular real. La voz llegó, pero en la prueba automática el sonido sale con huecos. Nadie lo ha probado en una PC con Linux de verdad. En Linux no hay parlante, y la clave no se guarda cifrada: la protege el permiso del archivo.
- Sin probar en el parlante: la pausa con una llamada real, audífonos con cable, USB-C o Bluetooth, y la wifi que se va y vuelve.
- Sin probar: los primeros pasos desde cero con la guía nueva.
- Con **Por app**, si eliges un programa que abre otros (una tienda de juegos, por ejemplo) y suena un juego abierto desde él, la tienda puede llegar sin sonido; si eliges los dos, el juego puede llegar doble. Sale de leer el código.
- Tras un corte breve de wifi, la voz y el sonido de la PC tardan en volver aunque la red ya esté bien. Se descubrió después de publicarla; no se comprobó en las versiones anteriores.
- Probado solo en Windows 11 y en un modelo de celular.

**Al actualizar**

- Para usar el parlante, actualiza **la PC y el celular**. Con una versión anterior en un lado, la voz sigue funcionando; sale de leer el código, no de una prueba con aparatos.

## 0.3.0 · 2026-12-24, 11:14

Una versión portable y todo en una sola descarga. El sonido no cambió.

**Nuevo**

- **Portable:** se extrae y funciona sin instalar, también desde una memoria USB. Sus datos quedan en la carpeta `datos`, al lado del programa. Se probó en una sola PC, también desde una memoria USB.
- Un `.zip` con el instalador y el paquete VB-CABLE juntos.

**Mejor**

- **Iniciar con Windows** se refiere solo a la copia que estás usando: la instalada y la portable no se pisan.
- Si ya hay otro RustWaves abierto, lo dice.

**Todavía no**

- VB-CABLE hay que instalarlo una vez en cada PC, como administrador, también con la portable.
- La portable se empareja de nuevo en cada PC y en cada usuario de Windows.
- Quien pueda escribir en la carpeta de la portable puede cambiar el programa y autorizar otro celular: no prestes esa memoria.
- Sin probar entonces: audífonos con cable, desinstalar, el `.msi`, VB-CABLE en una PC limpia, la portable en una segunda PC, **Iniciar con Windows** con las dos copias y la app 0.3.0 en un celular.
- No se hicieron medidas nuevas.

**Al actualizar**

- Basta con actualizar **la PC**. En el celular es opcional: la app es la misma que en la 0.2.0, salvo el número de versión.

## 0.2.0 · 2026-12-24, 10:39

Se elige qué micrófono del celular escucha, y se recupera parte de la voz que se pierde en la red.

**Nuevo**

- Eliges el micrófono del celular, uno con cable o, desde Android 12, el de tus audífonos Bluetooth. RustWaves nunca pasa solo al Bluetooth.
- La PC y el celular muestran qué micrófono está escuchando de verdad. En la 0.1.0, con audífonos Bluetooth puestos, podía escuchar el del celular sin decirlo.
- Si el micrófono elegido se cae mientras hablas, sigue con el del celular y avisa. Desde ese momento se transmite lo que haya alrededor del celular.

**Mejor**

- Un trozo de voz perdido se recupera con el siguiente, en calidad **Normal** y **Alta**. En **Ahorro** no.

**Medido**

- **Voz recuperada:** en una prueba automática con una señal generada, el error del trozo perdido baja a la mitad o menos. No se midió cuántos cortes evita en una wifi real.
- Tampoco se midió cuánta finura pierde la voz por llevar esa copia, ni si el celular gasta más.

**Todavía no**

- Por Bluetooth la voz tiene calidad de llamada, puede apagarse la cancelación de ruido del audífono y la captura **Sin tratar** no funciona: se usa **Natural**. Visto con un solo modelo de audífonos.
- Sin probar entonces: audífonos con cable, desinstalar, el `.msi` y VB-CABLE en una PC limpia. Probado solo en Windows 11 y en un modelo de celular.

**Al actualizar**

- Actualiza **la PC y el celular**. Se instala encima y se conserva el emparejamiento.
- Si actualizas solo uno, la voz debería seguir funcionando, pero no verás qué micrófono escucha y puede que no se recupere la voz perdida. Sale de leer el código y de pruebas automáticas, no de una prueba con aparatos.

## 0.1.0 · 2026-12-24, 01:02

Primera versión pública: el celular como micrófono de la PC.

**Nuevo**

- Discord, WhatsApp, Meet, Zoom u otro programa recibe tu voz al elegir **CABLE Output**. Necesita VB-CABLE, un controlador de otro autor.
- Se empareja leyendo un código QR una vez; la primera lectura necesita internet. La PC recuerda varios celulares y suena uno a la vez.
- Todo viaja cifrado por la red local y solo entran equipos emparejados. El micrófono solo se enciende con un toque en el celular. No se guarda audio.
- La conexión vuelve sola tras un corte. Si pasa de unos 30 segundos, hay que tocar otra vez el micrófono.
- Sigue enviando con la pantalla apagada, con una notificación fija para silenciar.
- Si entra una llamada, el micrófono se silencia y queda bloqueado. Al colgar no vuelve solo.
- Volumen, tres formas de captura, nivelar la voz, filtros, efectos y tres perfiles, compartidos entre la PC y el celular.
- Protección contra el pitido. Lo corta antes y dura menos; no garantiza que no pite con el altavoz muy fuerte.
- Calidad y respuesta a elegir. Español e inglés.
- Instalador de Windows que también puede bajar VB-CABLE, un `.msi` solo con el programa y la app de Android.

**Medido**

El 22 y el 23 de diciembre, casi todo una sola vez, con compilaciones algo anteriores a la publicada. Salvo donde se dice otra cosa: un celular con Android 17 por wifi y la PC por cable, en el mismo router.

| Situación | Resultado |
| :--- | :--- |
| Uso normal, unos 55 s | 2 trozos perdidos y 4 cortes; cada trozo dura 10 ms y llegan unos 100 por segundo |
| Pantalla apagada 2 min, con el celular conectado por USB | Nada perdido; unos 70 cortes breves (cerca del 0,6 % del tiempo) y 20 a 30 ms más de retraso |
| Wifi del celular apagado 10 s | Vuelve solo; unos 12 s de silencio |
| PC al 100 % de carga, sin celular ni wifi | 1 o 2 huecos en 30 s y 3 en 60 s; la meta era ninguno |
| Altavoz de la PC | Añade unos 32 ms. No es el retraso total |
| Ventana de la PC | Pesa unos 8 MB; unos 80 MB de memoria; de 11 a 13 % de un núcleo dibujando la voz y cerca de 1 % en reposo. No quedó anotado cómo se midió. Otra lectura del 23, sin celular conectado: 71 MB y 0,3 % |

**Todavía no**

- Sin medir: el retraso total de la voz, una hora de uso seguido, y la batería y la temperatura del celular.
- Al cerrar la ventana de la PC, el micrófono deja de funcionar.
- Si cambia la dirección de la PC en la red, hay que emparejar de nuevo.
- Alguien dentro de tu red podría estorbar el emparejamiento, y el cifrado no es resistente a computadoras cuánticas.
- Los programas de Windows no están firmados: Windows puede avisar «Windows protegió su PC».
- Sin probar entonces: desinstalar, el `.msi` y VB-CABLE en una PC limpia. Probado solo en Windows 11 y en un modelo de celular.
- El botón **Copiar** de la PC no funcionaba. No se dijo entonces; se arregló en la 0.4.0.

## Tamaño de las descargas

En MB (un millón de bytes), según los archivos publicados en GitHub. Es lo que se baja, no lo que ocupa instalado.

| Versión | Instalador | Portable | Todo en uno | `.msi` | Android | `.deb` | `.tar.gz` |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0.4.1 | 4,60 | 6,10 | 5,76 | 3,78 | 8,20 | 3,96 | 4,78 |
| 0.4.0 | 4,52 | 6,02 | 5,68 | 3,72 | 8,11 | 3,92 | 4,73 |
| 0.3.0 | 4,26 | 5,72 | 5,42 | 3,50 | 7,92 | – | – |
| 0.2.0 | 4,26 | – | – | 3,50 | 7,92 | – | – |
| 0.1.0 | 4,25 | – | – | 3,49 | 7,89 | – | – |

## Cómo se mide y qué no se puede asegurar

- **Son pocas pruebas.** Casi todo se midió una vez, en una PC con Windows 11 y con un modelo de celular. En tu equipo y tu wifi puede ser distinto.
- **Una red simulada no es tu wifi.** Sirve para comparar dos versiones en lo mismo, no para prometer una cifra.
- **Entre las versiones publicadas no hay ninguna mejora de rendimiento medida.** Las cifras de consumo son de la 0.1.0, solo con el micrófono, y no se repitieron.
- **«Sin probar» no quiere decir que falle.** Quiere decir que no lo sabemos.
- **La seguridad la revisó el propio proyecto,** sobre todo leyendo el código. No hay una auditoría externa, y varios de los arreglos que salieron de esas revisiones no se revisaron otra vez.
- **Si lo compilas tú:** el código publicado de la 0.2.0 y la 0.3.0 no armaba la app de Android en una máquina limpia, y el de la 0.4.0 no armaba el paquete de Linux. Las descargas no se vieron afectadas.
- Si algo no coincide con lo que ves, dilo en [Issues](https://github.com/dithmarpatpar300-lgtm/RustWaves/issues).
