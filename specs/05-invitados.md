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

Se guarda en una sola columna, `video.huella`: vacía, `invitados` o la huella de la clave. Un servidor anterior toma `invitados` por una clave que nadie acierta, así que volver atrás no abre ningún video. La lista de invitados se conserva al cambiar de acceso.

En `GET /api/videos` el acceso viaja como `acceso`, y también `con_clave` para los `openloom` ya instalados. Uno nuevo entiende a un servidor anterior: sin `acceso`, supone enlace.

## Rutas

| Ruta | Quién | Qué hace |
|---|---|---|
| `PATCH /api/videos/{id}` con `{solo_invitados}` | Dueña | Cambia el acceso. `false` no quita una clave, y `DELETE …/clave` no abre uno de invitados |
| `POST /api/videos/{id}/invitados` | Dueña | `{correos, avisar}`. Añade los que falten, hasta 50 por video, y avisa a los nuevos si `avisar`. Un correo malo o que no cabe: 422 y no se añade a nadie. Contesta `{nuevos, avisados, sin_aviso}`, con el motivo si faltó algún aviso |
| `POST /api/videos/{id}/invitados/{n}/aviso` | Dueña | Reenvía el aviso. 503 con el motivo si no se puede. No cambia la invitación |
| `DELETE /api/videos/{id}/invitados/{n}` | Dueña | Lo quita. Su navegador deja de servir al momento |
| `POST /{id}/codigo` | Cualquiera | `{correo}`. Siempre 204, esté o no en la lista |
| `POST /{id}/entrar` | Cualquiera | `{correo, codigo}`. 204 y cookie, o 403 |

## Reglas

- El correo se guarda sin espacios y en minúsculas. Vale una sola dirección con letras sin tilde, cifras y `._%+-`, y un dominio con punto.
- El código vale 10 minutos, una sola vez, y muere tras 5 fallos. Recibir otro anula el anterior; pedirlo cuando ya no quedan, no. Se guarda su huella, no el código.
- Como mucho 5 códigos por hora y correo en cada video. Pasado el límite se sigue contestando 204, no se envía nada y el último código sigue valiendo: insistir con el correo de otro no se lo quita.
- Pedir un código solo lo apunta; se hace en la vuelta siguiente del servidor. Así tarda lo mismo esté o no en la lista. Un código fallido también hace el mismo trabajo en los dos casos.
- Los fallos se cuentan por invitación, no por video: nadie deja fuera a los demás.
- Como mucho 90 mensajes en 24 horas. Los avisos solo pueden salir mientras el total no llegue a 45: así cada invitado de hoy puede recibir también su código hoy. Se cuentan en la base al dejarlos en la bandeja. La dueña ve el motivo si sus avisos no caben; el extraño, no.
- La cookie queda ligada al video y a esa invitación: quitar a alguien, o volver a invitarlo, la anula. Caduca a los 30 días también en el servidor.
- Las visitas de un invitado se apuntan a su nombre: cuándo entró por última vez y hasta dónde vio. Solo lo ve la dueña.
- Los códigos pedidos esperan a la vuelta siguiente del servidor, 20 como mucho y sin repetidos: quien pida miles no lo frena.
- El mensaje del código no lleva el título. El de invitación sí.
- Ni correos ni códigos en los registros.

## Envío

```
openloom-servidor (público, sin internet) ──► /var/lib/openloom/correo/*.json ──► openloom-correo (sin puertos) ──► Resend
```

`openloom-servidor correo` es el mismo programa con otra orden. Lo despierta systemd cuando hay algo en la bandeja, envía con `curl` y borra lo enviado. La clave de Resend está solo en su entorno (`/etc/openloom/correo.env`) y le llega a `curl` por la entrada estándar.

- La web escribe en `correo/nuevos`, que es lo que mira systemd. El repartidor lo pasa todo a `correo/espera` antes de enviar, así que un reintento pendiente no lo despierta sin parar; un timer lo repite cada minuto.
- El repartidor es otro usuario, `openloom-correo`, en el grupo `openloom`: con el mismo, la web podría leerle la clave en `/proc`. Los mensajes son 0640 en una carpeta a la que nadie más llega, y de los datos solo ve la bandeja.
- La web sabe si hay correo por `OPENLOOM_CORREO=1`, que pone `instalar`.
- Un fallo pasajero se reintenta, también una clave rechazada; 400, 413 y 422 se tiran; un mensaje de más de 15 minutos con código, o de más de un día sin él, se tira.
- Resend recibe una `Idempotency-Key` por mensaje, para que un reintento no lo mande dos veces.
- Sin `correo.env`, la opción «Solo invitados» funciona para la dueña pero la página de ajustes dice que falta configurar el correo.
