# Primera prueba con el celular (2026-12-23)

**Equipo:** un celular con Android 17 por wifi; PC por cable; mismo router. Salida por los altavoces predeterminados.

**Lo que mostró el programa de la PC** mientras se hablaba (una línea por segundo, unos 55 s):

| Dato | Valor |
| --- | --- |
| Tramas sonadas | 97 a 101 por segundo (se esperan 100) |
| Perdidas | 2 en una sola línea; 0 en el resto |
| Cortes | 3 y 1 en dos líneas; 0 en el resto |
| Colchón (actual/meta) | 2 a 5 / 3 tramas de 10 ms |
| Salida | 31 a 33 ms |

A oído: se oye.

## Pantalla apagada, 2 minutos

Apagada por USB, con el celular enviando.

| Dato | Valor |
| --- | --- |
| Tramas sonadas | casi siempre 98 a 102 por segundo; mínimo 92 |
| Perdidas | 0 |
| Cortes | unos 70 en total (cerca del 0,6 % del tiempo), de 1 a 8 por vez |
| Colchón (meta) | sube de 3 a 5 o 6 tramas: unos 20 a 30 ms más de retraso que con la pantalla encendida |

## Wifi del celular apagado 10 segundos

Volvió solo, sin tocar nada. Silencio total de unos 12 s (la PC lo dio por desconectado y lo volvió a aceptar). El colchón regresó a 3.

**Sin medir:** el retraso de punta a punta; una hora con la pantalla apagada.

**Fallo de pantalla:** con el celular conectado y sin hablar, la PC cuenta unos 100 cortes por segundo; no son cortes, es silencio.
