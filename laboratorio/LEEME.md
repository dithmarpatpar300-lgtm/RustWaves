# Laboratorio

Aquí se prueba antes de construir. Nada de esta carpeta es parte del producto.

- `experimentos/<fecha>-<tema>/`: pruebas desechables, cada una con un `LEEME.md` que dice qué pregunta responde y qué salió.
- `banco/`: mide el camino del sonido sin celular; lo usa `scripts\comparar-versiones.ps1`. Dentro, `banco/sonido/` es el medidor que compila `medir\sonido.ps1`.
- `medir\celular-armar.ps1`: va antes de `celular.ps1`; arma la app de medir y la PC de mentira (`medir/pc-de-prueba/`).
- `medir/`: rapidez, consumo y sonido (0.7.1). `paginas.ps1` arma cada página sin abrir la ventana, `ventana.ps1` mide gestos, arranque y reposo en una copia, `sonido.ps1` cuenta cortes y esperas, y `celular.ps1` mide la app en el emulador. Todos aceptan `-Simular`; con `-Carga` llenan el procesador, 60 s como mucho por tanda, y antes se avisa a quien usa la PC.
- `mediciones/`: cifras de latencia, cortes y consumo, con cómo se midieron. Sin audio.

Para promover algo de aquí al producto hace falta diseño aprobado; se reescribe, no se mueve.

## Preguntas abiertas para el laboratorio

1. Cuánto retraso hay de la voz al micrófono de la PC en la wifi de casa.
2. Cuánto se desfasan los relojes del celular y la PC en una hora.
3. Cómo suena Opus a distintos tamaños de paquete.
4. Qué pasa con unos audífonos Bluetooth conectados al celular. Contestada con unos Galaxy Buds Core: RustWaves escucha el micrófono del celular, y en una llamada que usa el de los audífonos todo se oye peor (`CHANGELOG.es.md`, 0.6.2).
