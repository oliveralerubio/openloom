-- openloom: grabar un pedazo de pantalla y tener el enlace al parar. Super+Alt+R graba o para,
-- Super+Alt+Shift+R pausa y Super+Alt+D dibuja encima.
local openloom = os.getenv("HOME") .. "/.local/bin/openloom"
o.bind("SUPER + ALT + R", "Grabar pantalla / parar (openloom)", openloom)
o.bind("SUPER + ALT + SHIFT + R", "Pausar la grabación (openloom)", openloom .. " pausa")
o.bind("SUPER + ALT + D", "Dibujar en la grabación (openloom)", openloom .. " dibujar")
