# OpenLoom

Graba un pedazo de pantalla contigo hablando y, al parar, ya tienes el enlace copiado. Una alternativa abierta a Loom para Linux, alojada en tu servidor, sin cuentas ni telemetría.

![La página de un video, con su texto, capítulos y comentarios](docs/video.png)

- **Al grabar:** pedazo, ventana, pantalla o solo cámara. Tu cámara sale en un círculo que se mueve. Hay cuenta atrás, pausa, rehacer los últimos segundos, reinicio y dibujo sobre la pantalla. Sube mientras grabas y, si se corta la red, sigue donde iba.
- **Al ver:** velocidad, subtítulos, texto que lleva a cada momento, capítulos, resumen, comentarios y reacciones. Quien mira no necesita cuenta.
- **En tu biblioteca:** búsqueda dentro de lo dicho, espacios, recorte, contraseña, caducidad y visitas. El PC te avisa cuando alguien ve o comenta un video.
- **Con un agente:** `openloom agente` baja la última grabación, o la que digas, como texto con capturas de cada momento, y copia la frase para dársela a tu agente. Si el video no pide clave ni invitación, basta con pasarle `https://videos.example.com/ID/agente`.

La transcripción y el resumen se hacen en tu PC con modelos locales. Si no los tienes, todo lo demás funciona igual.

## Estado

Es nuevo y está hecho para una sola persona dueña. El servidor, las páginas y la orden del PC están en [Blood](https://github.com/anomalyco/blood) 0.0.28, un lenguaje en pre-alfa; la cámara y los controles, en Rust. El cifrado y la contraseña de la biblioteca los pone Caddy, no Blood. No expongas el puerto del servidor sin un proxy delante.

## Qué necesita

| Dónde | Qué |
|---|---|
| PC | [Omarchy](https://omarchy.org) (Hyprland), `gpu-screen-recorder`, `gtk4-layer-shell`, `libjpeg-turbo`, `ffmpeg`, `curl`, `jq` |
| PC, opcional | `voxtype` para transcribir, `whisper-cli` ([whisper.cpp](https://github.com/ggml-org/whisper.cpp)) para saber la hora de cada palabra con el modelo de `voxtype`, y Ollama para título, resumen y capítulos |
| Para compilar | Docker, Rust, Clang y Blood 0.0.28 en `~/.blood` |
| Servidor | Linux x86-64 con systemd, glibc 2.38 o más nueva, `ffmpeg`, `python3`, `curl` y Caddy 2.10 |

## Instalar

1. **La clave**, la misma para el servidor y el PC:

   ```sh
   openssl rand -hex 32
   ```

2. **El servidor.** Crea en él `/etc/openloom/servidor.env`, de root y con permisos 600:

   ```
   OPENLOOM_CLAVE=la-clave
   OPENLOOM_ORIGEN=https://videos.example.com
   ```

   Y desde el PC, con acceso SSH como root:

   ```sh
   ./construir servidor && ./instalar servidor MI_SERVIDOR
   ```

   Para los videos de solo invitados hace falta enviar correos con [Resend](https://resend.com). Crea también `/etc/openloom/correo.env`, de root y con permisos 600, y repite `./instalar servidor`:

   ```
   OPENLOOM_RESEND_CLAVE=re_…
   OPENLOOM_CORREO_DE=OpenLoom <videos@example.com>
   ```

   `OPENLOOM_NOMBRE`, en `servidor.env`, es opcional: el nombre de quien invita.

3. **Caddy.** Añade [`despliegue/Caddyfile`](despliegue/Caddyfile) y [`despliegue/Caddyfile.global`](despliegue/Caddyfile.global) a tu configuración; sus comentarios dicen qué cambiar.

4. **El PC:**

   ```sh
   ./construir pc && ./instalar pc https://videos.example.com
   ```

   `openloom` toma la clave de la variable `OPENLOOM_CLAVE` o, si no está, de [Muster](https://github.com/oliveralerubio/muster) (`native://openloom/OPENLOOM_CLAVE`).

`Super + Alt + R` graba y para, `Super + Alt + Shift + R` pausa y `Super + Alt + D` dibuja. `openloom --help` muestra el resto. `./instalar quitar-pc` lo quita sin borrar tus grabaciones.

## Cómo está hecho

Los [specs](specs/) explican qué hace, sus piezas, sus permisos y sus límites. `./construir prueba` corre todas las comprobaciones.

## Licencia

[MIT](LICENSE)

OpenLoom es un proyecto personal, sin relación con Loom ni con Atlassian, ni con otros proyectos del mismo nombre.
