#!/usr/bin/env bash
# Lo corre ./instalar en el servidor, como root, desde /usr/local/lib/toma/.llega. Repetirlo da lo mismo.
set -euo pipefail
raiz=/usr/local/lib/toma
unidades=/etc/systemd/system
propias=(toma-servidor.service toma-copia.service toma-copia.timer)
puerto=18120
puerto_ensayo=18121
[ "$(id -u)" = 0 ] || { echo "Hay que entrar como root" >&2; exit 1; }
cd "$raiz/.llega"
chmod -R a+rX,go-w .

for p in python3 ffmpeg ffprobe curl ss; do
  command -v "$p" >/dev/null || { echo "Falta $p en el servidor" >&2; exit 1; }
done
conf=/etc/toma/servidor.env
[ -f "$conf" ] || { echo "Falta $conf con TOMA_CLAVE=… y TOMA_ORIGEN=https://… (dueño root, permisos 600). No se cambió nada" >&2; exit 1; }
[ "$(stat -c '%U %a' "$conf")" = "root 600" ] || { echo "$conf debe ser de root con permisos 600. No se cambió nada" >&2; exit 1; }
grep -qE '^TOMA_CLAVE=.{32,}$' "$conf" || { echo "$conf no tiene una TOMA_CLAVE de 32 caracteres o más. No se cambió nada" >&2; exit 1; }
grep -qE '^TOMA_ORIGEN=https://[^/ ]+$' "$conf" || { echo "$conf no tiene TOMA_ORIGEN=https://tu-dominio, sin barra final. No se cambió nada" >&2; exit 1; }

ensayo=/run/systemd/system/toma-ensayo.service
quitar_ensayo() { systemctl stop toma-ensayo 2>/dev/null || true; rm -f "$ensayo"; systemctl daemon-reload; systemctl reset-failed toma-ensayo 2>/dev/null || true; }
quitar_ensayo
ocupado() { [ -n "$(ss -Hltn "sport = :$1")" ]; }
systemctl is-active --quiet toma-servidor || ! ocupado "$puerto" || { echo "El puerto $puerto ya es de otro programa" >&2; exit 1; }
! ocupado "$puerto_ensayo" || { echo "El puerto $puerto_ensayo ya es de otro programa" >&2; exit 1; }
id -u toma >/dev/null 2>&1 || useradd --system --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin toma

sano() {
  local _
  for _ in $(seq 30); do
    curl -fsS -o /dev/null --max-time 2 "http://127.0.0.1:$1/salud" 2>/dev/null && return
    sleep 0.5
  done
  return 1
}

# Primero corre aparte con las mismas restricciones, otra carpeta y otro puerto.
trap quitar_ensayo EXIT
sed -e "s|$raiz/actual/|$raiz/.llega/|" \
  -e "s|^Environment=TOMA_PUERTO=.*|Environment=TOMA_PUERTO=$puerto_ensayo|" \
  -e 's|^EnvironmentFile=.*|Environment=TOMA_CLAVE=esta-clave-solo-vale-durante-el-ensayo|' \
  -e '/^EnvironmentFile\|^Environment=TOMA_CLAVE/a Environment=TOMA_ORIGEN=https://ensayo.example' \
  -e 's|/var/lib/toma|/run/toma-ensayo|' -e 's|^StateDirectory=toma$|RuntimeDirectory=toma-ensayo|' \
  -e 's|^StateDirectoryMode|RuntimeDirectoryMode|' -e 's|^Restart=.*|Restart=no|' \
  toma-servidor.service > "$ensayo"
systemctl daemon-reload
if ! { systemctl start toma-ensayo && sano "$puerto_ensayo" && systemctl is-active --quiet toma-ensayo; }; then
  echo "El programa nuevo no arranca aquí: no se cambió nada" >&2
  journalctl "_SYSTEMD_INVOCATION_ID=$(systemctl show -p InvocationID --value toma-ensayo)" -n 20 --no-pager -o cat >&2 || true
  exit 1
fi
quitar_ensayo
trap - EXIT

# Cada versión en su carpeta; «actual» apunta a la buena y se cambia de un golpe, con sus unidades.
version="v-$(cat ./* | sha256sum | cut -c1-16)"
anterior=$(readlink "$raiz/actual" || true)
apuntar() { ln -sfn "$1" "$raiz/.actual" && mv -Tf "$raiz/.actual" "$raiz/actual"; }
if [ "$version" != "$anterior" ]; then
  rm -rf "${raiz:?}/$version"
  cp -a "$raiz/.llega" "$raiz/$version"
fi
arrancar() {
  local u
  for u in "${propias[@]}"; do ln -sfn "$raiz/actual/$u" "$unidades/$u"; done
  systemctl daemon-reload
  systemctl enable -q toma-servidor.service toma-copia.timer &&
    systemctl restart toma-servidor.service toma-copia.timer &&
    sano "$puerto" && systemctl is-active --quiet toma-servidor.service
}
apuntar "$version"
if ! arrancar; then
  journalctl -u toma-servidor -n 20 --no-pager -o cat >&2 || true
  if [ -n "$anterior" ] && [ "$anterior" != "$version" ] && [ -d "$raiz/$anterior" ]; then
    apuntar "$anterior"
    if arrancar; then echo "La versión nueva no quedó sana: repuesta la anterior" >&2
    else echo "La versión nueva no quedó sana y la anterior tampoco arranca" >&2; fi
  else
    echo "No quedó sana y no hay otra versión que reponer. Mira: journalctl -u toma-servidor" >&2
  fi
  exit 1
fi
find "$raiz" -mindepth 1 -maxdepth 1 -name 'v-*' ! -name "$version" -exec rm -rf {} +
rm -rf "$raiz/.llega"
echo "toma-servidor en marcha en 127.0.0.1:$puerto ($version)"
