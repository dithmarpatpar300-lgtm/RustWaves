# Acercar una voz que se oye lejos

2026-12-26, en la PC de desarrollo. Voces de Windows en inglés (Zira y David), un cuarto simulado (60 ecos, 0,5 s de cola), siseo y
ventilador hechos por programa. **Nadie fue grabado.** No hay voz real, español ni celular en esta prueba.

- **Modesto:** sin agudos por encima de unos 5 kHz y con siseo a −57,7 dB.
- **Parecido:** cuánto se acerca a la voz limpia, en dB; más es mejor. **Comida:** tramas con voz que salen 20 dB más bajas.
- **De lejos:** `nnnoiseless` 0.5.2 y después una subida de hasta ×16 (24 dB) que solo aprende cuando la pieza dice que hay voz.

## Con cada distancia (Zira; David da lo mismo, con 1 dB de diferencia salvo donde se dice)

| Voz | Como llega | Igualar de hoy, ruido 25 % | De lejos |
| --- | --- | --- | --- |
| Cerca | −20,0 dB | −20,3 | −19,0 |
| Lejos, buen micrófono | −38,0 | −26,7 | −19,3 |
| Lejos, modesto | −43,8 | −43,0 (David, −40,0) | −20,6 |
| Muy lejos, modesto | −49,2 | −53,8 (David, −51,4) | −26,3 |

«Igualar la voz» de hoy no actúa con una voz tan baja: el filtro de ruido la toma por ruido.

## Con la puerta de hoy detrás (Zira, lejos y modesto)

| Cuarto | Qué | Nivel | Parecido | Pausas | Comida |
| --- | --- | --- | --- | --- | --- |
| Callado | Como llega | −43,8 | 5,1 | −57,7 | 0,0 % |
| | Igualar de hoy | −44,5 | 4,4 | −80,9 | 2,3 % |
| | De lejos y puerta al 25 % | −21,1 | 6,5 | −78,3 | 0,5 % |
| Ventilador, 10 dB por debajo | Como llega | −43,4 | 3,0 | −52,5 | 0,0 % |
| | De lejos y puerta al 25 % | −21,5 | 5,8 | −81,7 | 0,8 % |
| Ventilador, 5 dB por debajo | Como llega | −42,7 | 1,7 | −48,5 | 0,0 % |
| | De lejos y puerta al 25 % | −22,1 | 5,0 | −74,0 | 2,1 % |

## Lo que se aprende

- Sube 23 dB sin levantar el fondo. Subir **sin** limpiar deja las pausas en −34 dB: por eso «De lejos» lleva la limpieza.
- El parecido sube poco (5,1 → 6,5): **el eco del cuarto sigue ahí.** Se oye más fuerte y más limpia, no como si estuviera al lado.
- Realzar los agudos (+50 % por encima de 1,8 kHz) da igual o peor parecido en todos los casos. No entra.
- Con la voz ya cerca, «De lejos» empeora el parecido (19,2 → 15,8): no conviene dejarlo puesto siempre.
