#!/usr/bin/env bash
# Lo corre ./instalar en el servidor, como root, desde /usr/local/lib/openloom/.llega. Repetirlo da lo mismo.
set -euo pipefail
raiz=/usr/local/lib/openloom
unidades=/etc/systemd/system
propias=(openloom-servidor.service openloom-copia.service openloom-copia.timer)
de_correo=(openloom-correo.service openloom-correo.path openloom-correo.timer)
con_correo=$unidades/openloom-servidor.service.d/correo.conf
puerto=18120
puerto_ensayo=18121
[ "$(id -u)" = 0 ] || { echo "Hay que entrar como root" >&2; exit 1; }
cd "$raiz/.llega"
chmod -R a+rX,go-w .

for p in python3 ffmpeg ffprobe curl ss; do
  command -v "$p" >/dev/null || { echo "Falta $p en el servidor" >&2; exit 1; }
done
conf=/etc/openloom/servidor.env
[ -f "$conf" ] || { echo "Falta $conf con OPENLOOM_CLAVE=… y OPENLOOM_ORIGEN=https://… (dueño root, permisos 600). No se cambió nada" >&2; exit 1; }
[ "$(stat -c '%U %a' "$conf")" = "root 600" ] || { echo "$conf debe ser de root con permisos 600. No se cambió nada" >&2; exit 1; }
grep -qE '^OPENLOOM_CLAVE=.{32,}$' "$conf" || { echo "$conf no tiene una OPENLOOM_CLAVE de 32 caracteres o más. No se cambió nada" >&2; exit 1; }
grep -qE '^OPENLOOM_ORIGEN=https://[^/ ]+$' "$conf" || { echo "$conf no tiene OPENLOOM_ORIGEN=https://tu-dominio, sin barra final. No se cambió nada" >&2; exit 1; }
# Opcional: sin este archivo todo funciona menos mandar correos.
correo=/etc/openloom/correo.env
if [ -f "$correo" ]; then
  [ "$(stat -c '%U %a' "$correo")" = "root 600" ] || { echo "$correo debe ser de root con permisos 600. No se cambió nada" >&2; exit 1; }
  grep -qE '^OPENLOOM_RESEND_CLAVE=.+$' "$correo" || { echo "$correo no tiene OPENLOOM_RESEND_CLAVE. No se cambió nada" >&2; exit 1; }
  grep -qE '^OPENLOOM_CORREO_DE=.+@.+$' "$correo" || { echo "$correo no tiene OPENLOOM_CORREO_DE=Nombre <correo>. No se cambió nada" >&2; exit 1; }
fi

ensayo=/run/systemd/system/openloom-ensayo.service
quitar_ensayo() { systemctl stop openloom-ensayo 2>/dev/null || true; rm -f "$ensayo"; systemctl daemon-reload; systemctl reset-failed openloom-ensayo 2>/dev/null || true; }
quitar_ensayo
ocupado() { [ -n "$(ss -Hltn "sport = :$1")" ]; }
systemctl is-active --quiet openloom-servidor || ! ocupado "$puerto" || { echo "El puerto $puerto ya es de otro programa" >&2; exit 1; }
! ocupado "$puerto_ensayo" || { echo "El puerto $puerto_ensayo ya es de otro programa" >&2; exit 1; }
id -u openloom >/dev/null 2>&1 || useradd --system --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin openloom
[ ! -f "$correo" ] || id -u openloom-correo >/dev/null 2>&1 ||
  useradd --system --gid openloom --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin openloom-correo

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
  -e "s|^Environment=OPENLOOM_PUERTO=.*|Environment=OPENLOOM_PUERTO=$puerto_ensayo|" \
  -e 's|^EnvironmentFile=.*|Environment=OPENLOOM_CLAVE=esta-clave-solo-vale-durante-el-ensayo|' \
  -e '/^EnvironmentFile\|^Environment=OPENLOOM_CLAVE/a Environment=OPENLOOM_ORIGEN=https://ensayo.example' \
  -e 's|/var/lib/openloom|/run/openloom-ensayo|' -e 's|^StateDirectory=openloom$|RuntimeDirectory=openloom-ensayo|' \
  -e 's|^StateDirectoryMode|RuntimeDirectoryMode|' -e 's|^Restart=.*|Restart=no|' \
  openloom-servidor.service > "$ensayo"
systemctl daemon-reload
if ! { systemctl start openloom-ensayo && sano "$puerto_ensayo" && systemctl is-active --quiet openloom-ensayo; }; then
  echo "El programa nuevo no arranca aquí: no se cambió nada" >&2
  journalctl "_SYSTEMD_INVOCATION_ID=$(systemctl show -p InvocationID --value openloom-ensayo)" -n 20 --no-pager -o cat >&2 || true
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
# Con la configuración puesta, las unidades del correo y el aviso a la web de que lo hay. Sin ella, o en una
# versión que no lo conoce, nada de eso.
poner_correo() {
  local u
  if [ -f "$correo" ] && [ -f "$raiz/actual/openloom-correo.service" ]; then
    for u in "${de_correo[@]}"; do ln -sfn "$raiz/actual/$u" "$unidades/$u"; done
    mkdir -p "${con_correo%/*}"
    printf '[Service]\nEnvironment=OPENLOOM_CORREO=1\n' > "$con_correo"
  elif [ -e "$con_correo" ]; then
    systemctl disable -q --now openloom-correo.path openloom-correo.timer || true
    for u in "${de_correo[@]}"; do rm -f "$unidades/$u"; done
    rm -f "$con_correo"
    systemctl reset-failed "${de_correo[@]}" 2>/dev/null || true
  fi
}
arrancar_correo() {
  [ ! -f "$con_correo" ] || { systemctl enable -q openloom-correo.path openloom-correo.timer &&
    systemctl restart openloom-correo.path openloom-correo.timer; }
}
arrancar() {
  local u
  for u in "${propias[@]}"; do ln -sfn "$raiz/actual/$u" "$unidades/$u"; done
  poner_correo
  systemctl daemon-reload
  systemctl enable -q openloom-servidor.service openloom-copia.timer &&
    systemctl restart openloom-servidor.service openloom-copia.timer &&
    sano "$puerto" && systemctl is-active --quiet openloom-servidor.service && arrancar_correo
}
apuntar "$version"
if ! arrancar; then
  journalctl -u openloom-servidor -n 20 --no-pager -o cat >&2 || true
  if [ -n "$anterior" ] && [ "$anterior" != "$version" ] && [ -d "$raiz/$anterior" ]; then
    apuntar "$anterior"
    if arrancar; then echo "La versión nueva no quedó sana: repuesta la anterior" >&2
    else echo "La versión nueva no quedó sana y la anterior tampoco arranca" >&2; fi
  else
    echo "No quedó sana y no hay otra versión que reponer. Mira: journalctl -u openloom-servidor" >&2
  fi
  exit 1
fi
find "$raiz" -mindepth 1 -maxdepth 1 -name 'v-*' ! -name "$version" -exec rm -rf {} +
rm -rf "$raiz/.llega"
echo "openloom-servidor en marcha en 127.0.0.1:$puerto ($version)"
[ -f "$con_correo" ] || echo "Sin $correo: no se mandan correos a los invitados"
