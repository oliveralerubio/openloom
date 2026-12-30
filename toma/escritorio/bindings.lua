-- toma: grabar un pedazo de pantalla y tener el enlace al parar. Super+Alt+R graba o para,
-- Super+Alt+Shift+R pausa y Super+Alt+D dibuja encima.
local toma = os.getenv("HOME") .. "/.local/bin/toma"
o.bind("SUPER + ALT + R", "Grabar pantalla / parar (toma)", toma)
o.bind("SUPER + ALT + SHIFT + R", "Pausar la grabación (toma)", toma .. " pausa")
o.bind("SUPER + ALT + D", "Dibujar en la grabación (toma)", toma .. " dibujar")
