# 01 · Arquitectura

```
PC                                             VPS
openloom (Blood) ── lanza ─► gpu-screen-recorder
   │                          │ archivo que solo crece
   ├─ lanza ─► burbuja (Rust) │
   │                          ▼
   └─ subida por tramos ── HTTPS ─► Caddy ─► openloom-servidor (Blood) ─► SQLite y archivos
   └─ texto, título y capítulos con modelos locales ──► el mismo servidor
```

## Piezas

| Carpeta | Lenguaje | Qué hace | No conoce |
|---|---|---|---|
| `nucleo` | Blood | Tipos, ids, estados, reglas puras | Red, disco, reloj |
| `base` | Blood | SQLite: guardar, buscar, caducar | HTTP |
| `paginas` | Blood | De datos a HTML; CSS y JS propios | Base, disco |
| `servidor` | Blood | Rutas, permisos, archivos, `ffmpeg` | HTML por dentro |
| `openloom` | Blood | Orden del PC: grabar, subir, transcribir | Base |
| `burbuja` | Rust, GTK 4 y layer-shell | Cámara en círculo, cuenta atrás, controles, dibujo | Red |

La captura y la compresión las hace `gpu-screen-recorder`, en la tarjeta gráfica. Reescribirla no aporta nada.

## Decisiones

| Decisión | Por qué |
|---|---|
| Subir mientras se graba | Con `frag_keyframe+empty_moov+default_base_moof` el MP4 solo crece por el final: comprobado, cada copia parcial es prefijo exacto. Además sobrevive a un apagón |
| Un archivo por video y tramos con posición | El servidor acepta un tramo solo si empieza donde termina lo que tiene. Repetir o reanudar es seguro y no hay trozos que ordenar |
| Al cerrar, `ffmpeg -c copy +faststart` | Permite saltar a cualquier punto. La imagen no se recomprime, salvo que al grabar se rehiciera algo por el medio |
| Al cerrar, el sonido se lleva a −16 LUFS | Los micrófonos graban muy bajo: la primera grabación real salió a −40. Se mide antes y se sube todo por igual: `loudnorm` en una pasada dejaba el ruido de las pausas tan alto como la voz |
| El ruido lo quita `arnndn` con los pesos de RNNoise 0.1 (BSD) | Con un ventilador y un siseo mezclados, el ruido de las pausas baja 14 dB; con `afftdn`, 1 o 2. La voz queda igual de parecida o más. Si falla, el video sale sin limpiar |
| Las capturas para agentes se eligen mirando los fotogramas clave en 64×36 grises | Barato, y distingue un menú que se abre y se queda de la cámara, que no para |
| Fotograma clave cada segundo | Quitar las puntas en el servidor sin recomprimir: la imagen empieza como mucho 1 s después que el sonido |
| Editar borra de verdad | Lo quitado y lo tapado no quedan en el servidor, tampoco en la miniatura, las capturas ni el texto (spec 06). Lo quitado se apunta y se repite sobre el texto que llegue después. El original sigue en el PC |
| La cámara la muestra `burbuja` y se graba como parte de la pantalla | Lo que ves es lo que sale, y puedes moverla |
| La contraseña de la dueña la pide Caddy | Su `bcrypt` está auditado; la criptografía de Blood, no |
| TLS en Caddy | Lo mismo |

## Estados de un video

```
Grabando ──cerrar──► Procesando ──► Listo ◄──► Procesando (edición)
cualquiera ── borrar ──► no existe
```

Si `ffmpeg` falla, pasa a `Fallido` y se conserva lo subido. Si falla una edición, vuelve a `Listo` entero, y los ajustes lo dicen hasta que una salga bien.

Lo que hay que hacerle a un video espera en `{id}.edicion`, junto a su crudo: un reinicio lo repite igual. Nadie lo ve hasta que la base lo pone en `Listo`, cuando ya se cambiaron el video, la miniatura y las capturas.

Una subida a medias espera a su PC hasta que el video caduca. Solo el PC la cierra.

## Permisos

| Quién | Cómo se reconoce | Qué puede |
|---|---|---|
| Dueña desde el navegador | Caddy pide contraseña en `/biblioteca*` y `/api/*`, y añade `X-OpenLoom-Clave` | Todo |
| PC | `Authorization: Bearer`, misma clave | Todo |
| Cualquiera con el enlace | El id, de 128 bits al azar | Ver, comentar y reaccionar en ese video |

- Caddy borra siempre el `X-OpenLoom-Clave` que llegue de fuera.
- La contraseña del navegador viaja sola, así que todo cambio exige `Sec-Fetch-Site: same-origin` o `Bearer`.
- La clave de un video la genera el servidor (10 caracteres al azar). Se guarda su huella y tras acertar se da una cookie de ese video.
- Un video inexistente, caducado o borrado responde lo mismo: 404.
- Todo texto de fuera se escapa. CSP sin `unsafe-inline` y sin otros dominios. `noindex` en todo.
- No se guarda la IP de nadie. Una visita es un número al azar que vive en esa pestaña.

## Límites

| | |
|---|---|
| Tramo | 8 MB |
| Video | 4 GB |
| Total en el servidor | 12 GB, y nunca con menos de 8 GB libres en el disco |
| Caducidad | 30 días, salvo los marcados para conservar |
| Comentario | 2.000 caracteres, 20 por hora y video |
| Visitas y reacciones | 2.000 de cada una por video; las demás no se guardan |
| Memoria | 150 MB el servidor, 400 MB contando `ffmpeg` |

Si no cabe, se rechaza al empezar, no a mitad.

## Comprobado antes de escribir código

| Prueba | Resultado |
|---|---|
| Servidor en Blood, 304 MB en tramos de 8 MB | 3.197 MB/s en local |
| Lectura por rangos, 4 a la vez | Idéntica, 24 MB de memoria |
| Tramo mayor de 8 MB y rango fuera del archivo | 413 y 416 |
| Pausa por el socket del grabador | Se descuenta del video |
| Copia parcial mientras graba | Prefijo exacto del archivo final |

## Riesgos

| Riesgo | Qué hacemos |
|---|---|
| Blood está en pre-alfa | Versión fijada. Los datos quedan en SQLite y MP4 normales |
| Un fallo grave en una petición tumba el proceso | systemd lo levanta y la subida se reanuda sola |
| El disco del VPS es pequeño | Los límites de arriba. El original queda en el PC |
