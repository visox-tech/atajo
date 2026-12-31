"""Prueba los proyectos con teclas reales: el Atajo y el Enchufe compilados, y un servidor propio. No necesita Docker.
Deja apagados los dos al terminar. Espera a que no uses el equipo."""
import shutil, socket
from medir import *
ENCH = Path(__file__).parent.parent.parent / "enchufe/target/release/enchufe.exe"; PS = 18476
D = Path(__file__).parent.parent / "target/tallerdemo"; REG = D.parent / "tallerdemo.log"
def di(que, bien): print("BIEN " if bien else "FALLA", que)
def panel(): return u.FindWindowW("VisoxKit.Enchufe", None)
def ve(h): return bool(h and u.IsWindowVisible(c.c_void_p(h)))
def espera(f, s=12):
    t = time.time()
    while time.time() - t < s:
        if f(): return round(time.time() - t, 2)
        time.sleep(.05)
def titulo():
    b = c.create_unicode_buffer(300); u.GetWindowTextW(c.c_void_p(u.GetForegroundWindow()), b, 300); return b.value

if __name__ == "__main__":
    uso = DATOS / "uso.tsv"; copia = uso.read_bytes() if uso.exists() else None; srv = None
    try:
        subprocess.run([str(ENCH), "--salir"]); time.sleep(.8); subprocess.Popen([str(ENCH), "--inicio"], cwd=str(Path.home()))
        (D / ".git").mkdir(parents=True, exist_ok=True);  # para que cuente como proyecto aparte
        (D / "index.html").write_text("<title>Taller de prueba</title>ok", "utf8")
        log = open(REG, "w"); srv = subprocess.Popen([sys.executable, "-u", "-m", "http.server", str(PS), "--bind", "127.0.0.1"], cwd=D, stdout=log, stderr=log)
        h, p = arranca(); time.sleep(3); quieto(); prev = u.GetForegroundWindow()
        win_space(); time.sleep(.25); escribe(h, "tallerd"); time.sleep(1); tap(0x27)
        t = espera(lambda: ve(panel()) and u.GetForegroundWindow() == panel(), 4); di(f"la flecha abre sus acciones en Enchufe con foco ({t} s)", t is not None)
        di("Atajo se cierra", not ve(h))
        if u.GetForegroundWindow() == panel(): tap(0x1B); time.sleep(.2); di("Esc vuelve a la lista", ve(panel()))
        if u.GetForegroundWindow() == panel(): tap(0x1B); time.sleep(.3)
        di("al salir vuelve a la ventana de antes", u.GetForegroundWindow() == prev)
        win_space(); time.sleep(.25); escribe(h, "tallerd"); tap(0x0D)  # sin esperar: usa la lista de la vez anterior
        t = espera(lambda: "GET / " in REG.read_text()); di(f"Enter lo abre en el navegador ({t} s)", t is not None); time.sleep(1.5)
        tt = titulo(); di("el navegador queda delante", "Taller de prueba" in tt)
        if "Taller de prueba" in tt: key(0x11); key(0x57); key(0x57, True); key(0x11, True); time.sleep(.5)
        di("guarda el uso", "proyecto:Tallerdemo/" in uso.read_text("utf8"))
        subprocess.run([str(ENCH), "--salir"]); time.sleep(1); u.SetForegroundWindow(c.c_void_p(prev)); win_space(); time.sleep(.4); escribe(h, "tallerd"); n = len(REG.read_text()); tap(0x0D); time.sleep(1)
        di("sin Enchufe no quedan proyectos y Atajo sigue", ve(h) and len(REG.read_text()) == n)
        if u.GetForegroundWindow() == h: tap(0x1B)
    finally:
        if srv: srv.kill()
        subprocess.run([str(EXE), "--salir"]); subprocess.run([str(ENCH), "--salir"]); time.sleep(.6)
        uso.write_bytes(copia) if copia is not None else uso.unlink(missing_ok=True)
        log.close(); shutil.rmtree(D, ignore_errors=True); REG.unlink(missing_ok=True)
