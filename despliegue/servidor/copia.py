#!/usr/bin/env python3
"""copia.py DATOS COPIAS: copia la base de DATOS con el servicio en marcha y deja las siete últimas."""

import datetime
import os
import pathlib
import sqlite3
import sys

QUEDAN = 7
MARCA = b"SQLite format 3\0"


def es_base(ruta: pathlib.Path) -> bool:
    if not ruta.is_file():
        return False
    with ruta.open("rb") as f:
        return f.read(len(MARCA)) == MARCA


def main() -> None:
    datos, copias = map(pathlib.Path, sys.argv[1:])
    bases = [r for r in datos.iterdir() if es_base(r)]
    if len(bases) != 1:
        sys.exit(f"Se esperaba una base en {datos} y hay {len(bases)}")

    # Siempre el mismo nombre: lo que dejara una copia cortada se quita aquí.
    nueva = copias / "nueva"
    for resto in copias.glob("nueva*"):
        resto.unlink()
    # La copia de SQLite incluye lo que aún está en el WAL; copiar el archivo a mano, no.
    origen = sqlite3.connect(f"{bases[0].as_uri()}?mode=rw", uri=True, timeout=60)
    destino = sqlite3.connect(nueva)
    origen.backup(destino)
    destino.execute("PRAGMA journal_mode=DELETE")
    estado = destino.execute("PRAGMA integrity_check").fetchone()[0]
    destino.close()
    origen.close()
    if estado != "ok":
        sys.exit(f"La copia salió dañada: {estado}")
    with nueva.open("rb") as f:
        os.fsync(f.fileno())
    nueva.replace(copias / f"openloom-{datetime.date.today()}.db")
    for vieja in sorted(copias.glob("openloom-*.db"))[:-QUEDAN]:
        vieja.unlink()


main()
