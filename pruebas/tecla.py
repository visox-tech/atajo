"""Prueba el cambio de combinación con teclas reales y deja la que tenías. Espera a que no uses el equipo."""
import struct
from medir import *
from PIL import Image
sys.stdout.reconfigure(encoding="utf8")
u.SendMessageW.argtypes = [c.c_void_p, c.c_uint, c.c_size_t, c.c_ssize_t]
GUARDADA = DATOS / "tecla.txt"; WIN, CTRL, MAY, ALT, ESP, ENTER, ESC = 0x5B, 0x11, 0x10, 0x12, 0x20, 0x0D, 0x1B
fallos = 0
def di(que, bien): global fallos; fallos += not bien; print("BIEN " if bien else "FALLA", que, flush=True)
def combo(*t, repite=0):
    try:
        for x in t: key(x); time.sleep(.02)
        for _ in range(repite): key(t[-1]); time.sleep(.03)
    finally:
        for x in reversed(t): key(x, True); time.sleep(.02)
    time.sleep(.45)
def delante(h): return vis() and u.GetForegroundWindow() == h
def guardada(): return GUARDADA.read_text("utf8").strip() if GUARDADA.exists() else ""
def cuadro(h, n):
    f = DATOS / "cuadro.bin"; f.unlink(missing_ok=True); u.SendMessageW(h, 0x8003, 0, 0); b = f.read_bytes(); a, al = struct.unpack_from("<2i", b); f.unlink()
    im = Image.frombuffer("RGBa", (a, al), b[24:], "raw", "BGRa", 0, 1).convert("RGBA"); o = Image.new("RGBA", im.size, (45, 40, 70, 255)); o.alpha_composite(im); o.convert("RGB").save(SAL / f"tecla-{n}.png")
def elegir(h):
    escribe(h, "teclas"); time.sleep(.3); key(ENTER)
    for _ in range(4): time.sleep(.05); key(ENTER)  # Enter mantenido no cuenta como elección
    key(ENTER, True); time.sleep(.3)

if __name__ == "__main__":
    antes = GUARDADA.read_bytes() if GUARDADA.exists() else None; uso = DATOS / "uso.tsv"; copia = uso.read_bytes() if uso.exists() else None
    try:
        quieto(); GUARDADA.unlink(missing_ok=True); h, p = arranca(); time.sleep(1); prev = u.GetForegroundWindow(); l0 = layout(prev)
        combo(WIN, ESP); di("Win + Espacio abre", delante(h)); escribe(h, "teclas"); time.sleep(.3); cuadro(h, "0-fila"); [tap(8) for _ in range(6)]
        elegir(h); cuadro(h, "1-eligiendo"); di("espera la combinación", delante(h))
        for i, (n, t) in enumerate((("Ctrl + C", (CTRL, 0x43)), ("Ctrl + Alt + Q", (CTRL, ALT, 0x51)), ("Win + E", (WIN, 0x45)), ("una letra sola", (0x4B,)), ("Win + Alt + Espacio", (WIN, ALT, ESP)))):
            combo(*t); time.sleep(.3); di(f"{n}: la rechaza y no llega a Windows", delante(h) and not guardada()); delante(h) and cuadro(h, f"2-{i}")
        tap(ESC); time.sleep(.3); di("Esc vuelve a la búsqueda", delante(h)); escribe(h, "rel"); tap(ESC); time.sleep(.3); di("y otro Esc cierra", not vis() and u.GetForegroundWindow() == prev)
        combo(WIN, ESP); elegir(h); combo(CTRL, ESP, repite=6); di(f"acepta la nueva, aunque la mantengas: {guardada()}", guardada() == "Ctrl + Espacio" and delante(h)); cuadro(h, "3-listo")
        combo(CTRL, ESP); di("la nueva cierra", not vis() and u.GetForegroundWindow() == prev)
        combo(CTRL, ESP, repite=8); di("la nueva abre con foco y mantenida no parpadea", delante(h)); escribe(h, "teclas"); time.sleep(.3); cuadro(h, "4-fila"); tap(ESC); time.sleep(.3)
        for _ in range(2): combo(WIN, ESP); time.sleep(.3); di("Win + Espacio vuelve a ser de Windows", not vis())
        time.sleep(.5); di("el teclado queda como estaba", layout(u.GetForegroundWindow()) == l0)
        h, p = arranca(); time.sleep(.5); n = 0; prev = u.GetForegroundWindow()
        for _ in range(20): combo(CTRL, ESP); a = delante(h); combo(CTRL, ESP); n += a and not vis() and u.GetForegroundWindow() == prev
        di(f"tras reiniciar se conserva: {n} de 20", n == 20)
        combo(CTRL, ESP); elegir(h); combo(ALT, CTRL, 0x4B); di(f"con Ctrl + Alt: {guardada()}", guardada() == "Ctrl + Alt + K"); tap(ESC); time.sleep(.3)
        n = 0
        for _ in range(10): combo(CTRL, ALT, 0x4B); a = delante(h); escribe(h, "a") if a else None; combo(CTRL, ALT, 0x4B); n += a and not vis() and u.GetForegroundWindow() == prev
        di(f"soltar Alt no deja la barra sin teclado: {n} de 10", n == 10)
        subprocess.run([str(EXE), "--salir"]); time.sleep(.8); assert u.RegisterHotKey(None, 7, 3, 0x4B); h, p = arranca()  # otra aplicación se la quedó
        AllowSet = u.AllowSetForegroundWindow; AllowSet(p.pid); u.PostMessageW(c.c_void_p(h), 0x8004, 0, 0); time.sleep(.6)
        if not vis(): print("sin permiso para abrir desde aquí; se prueba con el menú Inicio"); key(WIN); key(WIN, True); time.sleep(1.2); [(key(0, uni=ord(x)), key(0, True, ord(x))) for x in "atajo"]; time.sleep(2.5); tap(ENTER); time.sleep(1.5)
        di("con la combinación ocupada sigue funcionando", delante(h))
        if delante(h): cuadro(h, "5-ocupada"); elegir(h); combo(WIN, ESP); di(f"y deja elegir otra: {guardada()}", guardada() == "Win + Espacio"); combo(WIN, ESP); di("Win + Espacio cierra", not vis()); combo(WIN, ESP); di("y abre", delante(h)); tap(ESC)
        u.UnregisterHotKey(None, 7)
        print("fallos:", fallos)
    finally:
        for x in (ENTER, ESP, WIN, CTRL, ALT, MAY): key(x, True)
        subprocess.run([str(EXE), "--salir"]); time.sleep(.5)
        for f, b in ((GUARDADA, antes), (uso, copia)): f.write_bytes(b) if b is not None else f.unlink(missing_ok=True)
