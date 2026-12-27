# Quitar el ruido mientras se habla: ensayo de nnnoiseless 0.5.2

**Pregunta:** ¿nnnoiseless mejora la voz frente al filtro de hoy, y qué cuesta?

**Respuesta:** sí con ventilador y calle, en las pausas y mientras se habla. Con el teclado casi no ayuda y con otra persona hablando no hace nada.

## Cómo se midió

- Dos voces de Windows (inglés, unos 34 s cada una) y ruidos hechos por programa. Nadie fue grabado.
- Los filtros de hoy son los de `crates/pc/src/filtros.rs`, sin tocar, con el corte de graves de fábrica.
- **Parecido:** cuánto se parece a la voz limpia mientras se habla, por bandas de 150 Hz a 8 kHz. Más es mejor.
- **Pausas:** cuánto baja el ruido cuando nadie habla.
- **Comidas:** tramas de voz que pierden 10 dB o más.
- 15 dB es un ruido suave y 5 dB uno fuerte, frente a la voz.

## Resultado (las dos voces)

| Ruido | Parecido sin filtro | Hoy al 50 % | Con la nueva | Pausas hoy | Pausas con la nueva | Comidas con la nueva |
| --- | --- | --- | --- | --- | --- | --- |
| Ninguno | 35,0 | 32,8 a 33,8 | 33,2 a 33,3 | — | — | 0 % |
| Ventilador, 15 dB | 12,1 a 13,7 | 12,0 a 13,3 | **15,9 a 17,0** | −0,5 dB | **−33 a −34 dB** | 1,5 % |
| Ventilador, 5 dB | 3,5 a 4,5 | 3,5 a 4,5 | **9,3 a 10,3** | −0,5 dB | **−31 a −40 dB** | 6 % |
| Calle, 15 dB | 14,0 a 15,3 | 13,8 a 14,8 | **17,0 a 17,9** | −0,7 dB | **−31 a −33 dB** | 1,5 % |
| Calle, 5 dB | 5,5 a 6,4 | 5,5 a 6,4 | **10,7 a 11,5** | −0,7 dB | **−20 a −32 dB** | 5 a 6 % |
| Teclado, 5 y 15 dB | 24,6 a 29,0 | 23,4 a 27,9 | 20,7 a 25,9, **peor** | −0,3 dB | −5 a −6 dB | 0,4 % |
| Otra persona, 10 dB | 22,5 a 24,0 | 22,1 a 23,0 | 20,4 a 21,5, **peor** | −0,4 dB | −0,2 dB | 0,1 % |

Con otras tres clases de teclas el resultado se repite: bajan entre 4 y 10 dB en las pausas.

**Cerrar además cuando la pieza dice que nadie habla** (corte del 60 %): las teclas sordas bajan de 16 a 29 dB en las pausas y se comen de 1 a 2,5 % de las tramas. Las teclas agudas apenas cambian, −4,5 dB. Mientras se habla no ayuda.

## Lo que cuesta

| Qué | Cifra |
| --- | --- |
| Retraso | 10 ms más |
| Procesador de la PC | 0,53 % de un núcleo (53 µs por trama de 10 ms; el 99 %, menos de 122 µs; la peor, 2,6 ms). El filtro de hoy, 9 µs |
| Memoria | 53 KB, reservada al empezar. En marcha no reserva |
| Tamaño del programa | 1,2 MB como máximo. Será menos: parte ya está en RustWaves. Falta medirlo dentro |

Silencio total y sonido saturado: sigue bien. Un valor que no es número lo deja mudo para siempre; con nuestra entrada, de 16 bits, no puede ocurrir.

## La pieza

- Licencia BSD de 3 cláusulas. Hay que sumar su aviso a `THIRD-PARTY-NOTICES.txt`.
- Entran **5 bibliotecas nuevas**: nnnoiseless, easyfft, array-init, generic_singleton y anymap3. Las otras 19 que usa ya están en `Cargo.lock`.
- Ninguna de las 5 ejecuta nada al compilar. No se conecta a internet: el modelo va dentro, 88 KB.
- Última versión: 2025-12-18. La anterior es de 2022: está quieta, no abandonada.

## Lo que no se comprobó

- Voz real, en español y con el celular. «Limpia» ya quita parte del ruido en el celular: la ganancia ahí puede ser menor.
- Un teclado de verdad. Los de este ensayo son generados.
- Juntos: la pieza y el anti-acople, el nivelado o los efectos.

## Recomendación

Que entre en la 0.6.1 para ventilador y calle, con un interruptor, y **no prometer el teclado**. Así se construyó.

El ensayo se hizo fuera del repositorio y se borró al terminar.
