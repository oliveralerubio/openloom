# openloom

- Lee `specs/` antes de escribir código. Si el código se aparta de un spec, cambia el spec en el mismo commit.
- Blood 0.0.28 fijado (`~/.blood/toolchains/v0.0.28/blood`; su skill está en `share/skill/SKILL.md` de esa carpeta). Rust solo en `burbuja/`.
- Los tipos compartidos viven en `nucleo/`. Nadie más define un id, un estado o una forma JSON.
- El JavaScript es solo el que el navegador necesita, sin librerías ni recursos de otros dominios.
- Sin telemetría ni llamadas a terceros.
- Nunca subas grabaciones, claves ni nombres de empresas. Las pruebas usan videos generados con `ffmpeg -f lavfi`.
- Las pruebas nunca encienden la cámara ni el micrófono de Oliver.
- El binario del servidor se compila en Ubuntu 24.04 (`./construir`): uno compilado en Arch no arranca allí.
