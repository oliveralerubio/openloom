# 02 · API y páginas

`{id}` son 22 caracteres de `[0-9A-Za-z]`. Los cuerpos son JSON salvo donde se dice. Las formas están en `nucleo/api.blood`.

## Públicas

| Ruta | Qué hace |
|---|---|
| `GET /{id}` | Página del video. Con clave, pide la clave. `?t=83` empieza ahí |
| `GET /{id}/insertar` | Solo el reproductor, para poner en otra página. Si el video pide clave o invitación, un botón que lo abre aparte |
| `POST /{id}/clave` | `{clave}`. 204 y cookie, o 403. Máximo 10 intentos por hora y video |
| `GET /{id}/video` | MP4 por rangos; cada respuesta trae como mucho 1 MB. `?descargar=1` lo entrega entero como archivo |
| `GET /{id}/miniatura` | JPEG |
| `GET /{id}/subtitulos.vtt` | WebVTT hecho con las frases |
| `GET /{id}/agente` | Markdown para un agente: resumen, capítulos, lo dicho con su hora y sus capturas. Sin comentarios (spec 06) |
| `GET /{id}/cuadro/{ms}` | JPEG de ese momento, si hay captura |
| `GET /{id}/estado` | `{estado}`, para que la página espere |
| `POST /{id}/comentarios` | `{autor, texto, segundo}` |
| `POST /{id}/reacciones` | `{emoji, segundo}`, de una lista fija |
| `POST /{id}/visita` | `{sesion, segundo}`. La misma sesión no cuenta dos veces, y la de la dueña no se guarda |
| `GET /salud` | 200 |
| `GET /estatico/{archivo}` | CSS y JS, incluidos en el binario |

## De la dueña

| Ruta | Qué hace |
|---|---|
| `GET /biblioteca` | `?espacio=`, `?buscar=` |
| `GET /biblioteca/{id}` | Ajustes, visitas, comentarios y recorte. Avisa si el último recorte falló |
| `POST /api/videos` | `{titulo, espacio}` → `{id, enlace}`. 507 si no cabe |
| `PATCH /api/videos/{id}/crudo` | Tramo binario con `OpenLoom-Posicion: N`. 204 con la nueva posición, o 409 con la que vale, ambas en `OpenLoom-Posicion` |
| `GET /api/videos/{id}/crudo` | `OpenLoom-Posicion` actual, sin cuerpo |
| `POST /api/videos/{id}/cerrar` | `{bytes}`. 202 si coincide, 409 si falta algo. Repetirla no hace nada |
| `GET /api/videos` | Lista, con los mismos filtros |
| `PATCH /api/videos/{id}` | Cualquier campo de `Cambios` |
| `POST /api/videos/{id}/clave` | Genera una clave y la devuelve una sola vez |
| `DELETE /api/videos/{id}/clave` | La quita |
| `PUT /api/videos/{id}/texto` | `{frases, capitulos, resumen, titulo_sugerido}`, con los tiempos del original. Si el video ya se recortó, se le hacen los mismos recortes y no se guarda el resumen |
| `POST /api/videos/{id}/recortar` | `{desde, hasta}` en segundos. Mueve también frases, capítulos, comentarios, reacciones y visitas, y vacía el resumen. `hasta` puede pasar del final hasta 1 s |
| `DELETE /api/videos/{id}` | Borra fila y archivos |
| `DELETE /api/comentarios/{n}` | Borra uno |
| `GET /api/novedades?desde=S` | `{hasta, videos}` con las visitas y los comentarios nuevos (spec 06) |

Las páginas de la biblioteca dan la cookie de los videos con clave, para que la dueña los vea sin escribirla, y otra para todo el sitio que solo dice «no me cuentes». Con su `Bearer`, el PC abre cualquier video. La página para insertar es la única que otra web puede mostrar dentro. Los archivos estáticos llevan `ETag` y `no-cache`.

`titulo_sugerido` solo se aplica si nadie cambió el título.

Las rutas de los videos de solo invitados están en el spec 05.

Los errores son `{error}` con una frase en español que se puede mostrar tal cual.
