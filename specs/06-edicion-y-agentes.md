# 06 · Editar por dentro, agentes y avisos

**Meta:** arreglar una grabación sin repetirla, dársela a un agente y saber cuándo la ven.

## Qué hace

| Función | Cómo se usa |
|---|---|
| Quitar trozos | En los ajustes, marcas palabras del texto o un tramo de la cinta y desaparecen del video |
| Silencios y muletillas | Un botón marca todos los silencios largos y otro los «eh» y «mmm». Se puede desmarcar cualquiera |
| Tapar zonas | Dibujas un rectángulo sobre el video y eliges desde cuándo y hasta cuándo |
| Rehacer | Un botón de los controles, mientras grabas: pausa y vuelve 5 s atrás por pulsación. Al seguir cuenta y grabas encima. «Cancelar» lo deja como estaba (spec 03) |
| Voz limpia | El ruido de fondo se quita solo al preparar el video, si solo se grabó el micrófono |
| Agentes | «Copiar para un agente» da un texto que cualquier agente entiende: lo dicho, con capturas y su hora |
| Avisos | El PC avisa cuando alguien ve o comenta un video |

Nada cambia hasta pulsar «Aplicar». Antes se puede ver cómo queda.

## La edición

Una sola operación, `Edicion { quitar, tapar }`, sustituye a recortar. Todos los tiempos son del video tal como está ahora; primero se tapa y luego se quita. La usan los ajustes y también rehacer, que manda sus trozos al cerrar la subida.

- `Tramo { desde_ms, hasta_ms }`. `Tapado { x, y, ancho, alto, desde_ms, hasta_ms }`, con la zona en milésimas del ancho y del alto.
- El servidor ordena y junta los tramos. Tiene que quedar al menos 1 s. Como mucho 500 tramos y 20 zonas. Un tramo que acaba a menos de 50 ms del final, o después, llega hasta el final.
- Quitar solo por las puntas, sin tapar nada, no recomprime, salvo un archivo con fotogramas B, que dejaría alguno de después del corte. Lo demás sí: a 30 fotogramas por segundo, uno clave cada segundo, y sin que el sonido se desfase (con 300 cortes, 17 ms como mucho). Cada corte del sonido lleva un fundido de 5 ms.
- Lo que se rehízo al grabar se quita la primera vez que se prepara el video. No se apunta: el PC lo quita del texto antes de resumirlo, así el título y el resumen cuentan solo lo que quedó.
- **Lo quitado y lo tapado no quedan en el servidor**: ni en el video, ni en la miniatura, ni en las capturas, ni en el texto. Mientras se aplica, el video no se ve.
- Tapar no se puede deshacer mirando el resultado: la zona se reduce a manchas de 40 px o más antes de suavizarla.
- Los tiempos de frases, palabras, silencios, capítulos, comentarios, reacciones y visitas se mueven con el video. Comentarios y reacciones se borran si se quitó entero el segundo en que están. Un capítulo se va si se quitó entero.
- Con palabras, una frase se queda con las que sobreviven: aquellas de las que se oye más de la mitad. Sin ellas, se quita entera si pierde más de 0,5 s de voz. El resumen se vacía, y no se aplica el título sugerido, si se quitó algo dicho, no si solo fueron silencios o zonas.
- Cada edición se apunta y se repite sobre el texto que llegue después.
- Si falla, el video vuelve entero y los ajustes lo dicen.

## El editor

- Una pulsación en una palabra la marca y lleva el video ahí; arrastrando o con Mayúsculas se marca un trozo. Lo quitado sigue a la vista, tachado, y al pulsarlo vuelve todo lo que se quitó con ello.
- Un corte llega hasta la palabra siguiente si empieza a 0,5 s o menos. Si no, acaba 0,15 s después de lo quitado.
- Solo cuentan las pausas de 1 s o más, y de cada una queda 0,25 s a cada lado. Si pasan de 500 cortes, se quitan las más largas.
- «Ver cómo queda» empieza 2 s antes de donde está el video, para oír cómo pega el corte.
- Sin palabras se marcan frases enteras. Sin texto se corta por el tiempo.

## El texto

`whisper-cli` da la hora de cada palabra y conserva las muletillas. Usa el modelo que ya tiene `voxtype`. Si no está instalado se transcribe como antes, sin palabras: se corta por la cinta. `Texto` suma `palabras` y `silencios`; un `openloom` anterior no los manda.

Las muletillas se marcan, no se borran: en los subtítulos no salen, en el editor sí.

- Todos los trozos del audio van en una sola llamada, cada uno en su idioma. Una hora tarda unos 3 minutos en el PC de Oliver.
- El final de cada palabra sale de `t_dtw`, que es más exacto que `offsets`. Si hay una pausa cerca, manda la pausa. Medido con voz sintética: 25 ms de error habitual, y menos de 100 ms en nueve de cada diez palabras.
- `silencios` lleva los de 0,3 s o más. Los de 0,1 s solo sirven para separar palabras.
- Si whisper repite lo mismo tres veces seguidas o más, y suman ocho palabras, se queda la primera.
- Sobre teclas o música sin voz whisper puede inventar una frase corta, como ya hacía `voxtype`. Se quita en el editor.

## Agentes

| Ruta | Qué hace |
|---|---|
| `GET /{id}/agente` | Markdown: título, resumen, y lo dicho con su hora, intercalado con el enlace de cada captura |
| `GET /{id}/cuadro/{ms}` | JPEG de ese momento |

- Pasan por la misma puerta que el video. La página lo anuncia con `<link rel="alternate" type="text/markdown">`.
- Las capturas se hacen al preparar el video, no al pedirlas: una por cambio visible, al menos una cada 16 s y como mucho 60. Van repartidas si sobran. Cambio es lo que difiere de la última captura en más o menos 85×85 px de 1080p y ya se quedó quieto.
- No lleva comentarios: los escribe cualquiera y un agente podría obedecerlos.
- Con clave o de invitados, quien no tiene permiso recibe 401 y una frase que lo explica. La clave de la dueña abre cualquier video.
- `openloom agente [ID]` baja lo mismo a una carpeta del PC, con las imágenes, y dice su ruta. Sirve también para videos con clave o de invitados, y copia el texto para el agente.

## Avisos

`GET /api/novedades?desde=S` da `{hasta, videos: [{id, titulo, visitas, comentarios: [{autor, texto}]}]}` con lo ocurrido desde `S`, en segundos. El segundo de `hasta` no entra: aún puede traer algo más, y sale entero en la siguiente. Sin `desde` no cuenta nada y solo dice desde cuándo mirar.

- El timer que ya existe la pide cada 5 minutos y enseña un aviso por video, que lo abre al pulsarlo. Lo que pase con el PC apagado sale al encenderlo.
- Con `avisos = "no"` en `openloom.toml` no se pide.
- Lo que ve la propia dueña no cuenta: la biblioteca deja una cookie que solo dice «no me cuentes». Falsificarla solo esconde la visita propia. Sus comentarios sí avisan.

## API que cambia

- `POST /api/videos/{id}/editar` recibe `Edicion`. 202, 409 si no está listo, 422 si no cabe. `/recortar` desaparece.
- `POST /api/videos/{id}/cerrar` suma `quitar` y `voz_sola`, ambos opcionales.

## Terminado cuando

1. De un video real se quita una frase por el texto, un silencio y una muletilla, y la voz sigue a tiempo con la imagen al final.
2. Una zona tapada no se puede leer en el video, la miniatura ni las capturas.
3. Una grabación con «rehacer» llega sin el trozo malo.
4. Un agente sin nada más que el texto copiado cuenta qué se ve y qué se pide.
5. Ver un video desde otro navegador produce un aviso en el PC; verlo Oliver, no.
