# 05 · Solo invitados

**Meta:** que un video lo vean solo ciertos correos, sin que nadie tenga que crear una cuenta.

## Recorrido

1. En los ajustes del video, la dueña elige «Solo invitados» y escribe uno o varios correos.
2. Cada invitado recibe un mensaje con el enlace.
3. Al abrirlo escribe su correo, recibe un código de 6 cifras y lo escribe.
4. Ese navegador queda reconocido 30 días para ese video.

## Acceso de un video

Uno de tres, nunca dos a la vez: **enlace** (de fábrica), **clave** o **invitados**. Poner uno quita el otro; quitar el que haya vuelve a enlace. Pasar a invitados con la lista vacía es válido: solo entra la dueña.

Un video de invitados se comporta ante extraños como uno con clave: página propia, 401 en todo lo demás, y ni título, ni resumen, ni miniatura en la vista previa del enlace.

## Rutas

| Ruta | Quién | Qué hace |
|---|---|---|
| `PATCH /api/videos/{id}` con `{solo_invitados}` | Dueña | Cambia el acceso |
| `POST /api/videos/{id}/invitados` | Dueña | `{correos, avisar}`. Añade los que falten, hasta 50 por video, y avisa a los nuevos si `avisar` |
| `DELETE /api/videos/{id}/invitados/{n}` | Dueña | Lo quita. Su navegador deja de servir al momento |
| `POST /{id}/codigo` | Cualquiera | `{correo}`. Siempre 204, esté o no en la lista |
| `POST /{id}/entrar` | Cualquiera | `{correo, codigo}`. 204 y cookie, o 403 |

## Reglas

- El correo se guarda sin espacios y en minúsculas.
- El código vale 10 minutos, una sola vez, y muere tras 5 fallos. Pedir otro anula el anterior. Se guarda su huella, no el código.
- Como mucho 5 códigos por hora y correo en cada video. Pasado el límite se sigue contestando 204 y no se envía nada.
- Como mucho 90 mensajes al día en total. La dueña ve el motivo si sus avisos no caben; el extraño, no.
- La cookie queda ligada al video y a esa invitación: quitar a alguien, o volver a invitarlo, la anula. Caduca a los 30 días también en el servidor.
- Las visitas de un invitado se apuntan a su nombre: cuándo entró por última vez y hasta dónde vio. Solo lo ve la dueña.
- El mensaje del código no lleva el título. El de invitación sí.
- Ni correos ni códigos en los registros.

## Envío

```
openloom-servidor (público, sin internet) ──► /var/lib/openloom/correo/*.json ──► openloom-correo (sin puertos) ──► Resend
```

`openloom-servidor correo` es el mismo programa con otra orden. Lo despierta systemd cuando hay algo en la bandeja, envía con `curl` y borra lo enviado. La clave de Resend está solo en su entorno (`/etc/openloom/correo.env`) y le llega a `curl` por la entrada estándar.

- Un fallo pasajero se reintenta; un mensaje de más de 15 minutos con código, o de más de un día sin él, se tira.
- Resend recibe una `Idempotency-Key` por mensaje, para que un reintento no lo mande dos veces.
- Sin `correo.env`, la opción «Solo invitados» funciona para la dueña pero la página de ajustes dice que falta configurar el correo.
