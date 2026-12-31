"""Prueba las órdenes con teclas reales. Bloquear, suspender y vaciar van en ensayo (--medir): solo se anotan.
La terminal sí se abre, en una carpeta propia de Descargas, y se cierra solo esa ventana. Con --papelera prueba el
vaciado real, únicamente si la papelera está vacía: tira un archivo suyo y lo vacía. Espera a que no uses el equipo."""
from archivos import *
from tecla import cuadro
REG = DATOS / "ordenes.log"
def anotado(): return REG.read_text("utf8").split("\n")[:-1] if REG.exists() else []
def consolas():
    v = set(); T = c.WINFUNCTYPE(c.c_int, c.c_void_p, c.c_void_p)
    u.EnumWindows(T(lambda h, _: (cls(h) in ("CASCADIA_HOSTING_WINDOW_CLASS", "ConsoleWindowClass") and u.IsWindowVisible(c.c_void_p(h)) and v.add(h), 1)[1]), 0); return v
def delante(h): return vis() and u.GetForegroundWindow() == h
def carpetas(ventanas):
    """Dónde quedó la consola de cada ventana: solo sus propios procesos, porque otros programas también abren consolas."""
    v = []
    for h in ventanas:
        i = c.c_ulong(); u.GetWindowThreadProcessId(c.c_void_p(h), c.byref(i))
        for p in psutil.Process(i.value).children(recursive=True):
            try:
                if p.name().lower() in ("powershell.exe", "pwsh.exe", "cmd.exe", "bash.exe"): v.append(p.cwd().rstrip("\\"))
            except psutil.Error: pass
    return v
def papelera():
    r = subprocess.run([str(EXE), "--papelera"], capture_output=True, text=True).stdout.split(); return int(r[0])
def tirar(f):
    class Op(c.Structure): _fields_ = [("h", c.c_void_p), ("f", c.c_uint), ("de", c.c_wchar_p), ("a", c.c_wchar_p), ("fl", c.c_ushort), ("ab", c.c_int), ("m", c.c_void_p), ("t", c.c_wchar_p)]
    return c.windll.shell32.SHFileOperationW(c.byref(Op(None, 3, str(f) + "\0", None, 0x40 | 0x10 | 0x4 | 0x400, 0, None, None)))

if __name__ == "__main__":
    d = descargas() / "gallineta; calc"; uso = DATOS / "uso.tsv"; copia = uso.read_bytes() if uso.exists() else None; REG.unlink(missing_ok=True)
    try:
        quieto(); h, p = arranca(); time.sleep(1); prev = u.GetForegroundWindow()
        abre(h, "bloquear"); cuadro(h, "o0"); tap(0x0D); time.sleep(.4); di(f"bloquear: {anotado()}", anotado() == ["bloquear"] and not vis() and u.GetForegroundWindow() == prev)
        abre(h, "suspender"); tap(0x0D); tap(0x0D); time.sleep(.2); di("dos Enter seguidos solo preguntan", delante(h) and len(anotado()) == 1); cuadro(h, "o1")
        time.sleep(.5); tap(0x0D); time.sleep(.4); di(f"confirmar suspende: {anotado()[-1]}", anotado()[-1].startswith("suspender") and not vis()); n = len(anotado())
        abre(h, "suspender"); tap(0x0D); time.sleep(.7); tap(0x1B); time.sleep(.6); di("Esc no suspende", not vis() and len(anotado()) == n)
        abre(h, "vaciar"); tap(0x0D); time.sleep(.9); cuadro(h, "o2"); escribe(h, "x"); tap(8); time.sleep(.2); tap(0x0D); time.sleep(.2); di("escribir retira la pregunta", "vaciar" not in anotado() and delante(h))
        time.sleep(.9); tap(0x0D); time.sleep(.5); di("confirmar vacía y lo dice", anotado()[-1] == "vaciar" and delante(h)); cuadro(h, "o3"); tap(0x1B); time.sleep(.3)
        d.mkdir(exist_ok=True); cons = consolas(); antes = {x.pid for x in psutil.process_iter()}; prev = u.GetForegroundWindow()
        abre(h, "terminal gallineta"); cuadro(h, "o4"); delante(h) and tap(0x0D); n = espera(lambda: consolas() - cons, 15); time.sleep(2.5)
        nuevos = [x for x in psutil.process_iter() if x.pid not in antes]; donde = carpetas(n or ()); di(f"abre una terminal en la carpeta: {donde}", str(d) in donde)
        di("queda delante y la barra se cierra", bool(n) and u.GetForegroundWindow() in n and not vis()); di("el «;» del nombre no abre nada más", len(n or ()) == 1 and not [x for x in nuevos if "calc" in x.name().lower()])
        for x in n or (): u.PostMessageW(c.c_void_p(x), 0x10, 0, 0)
        time.sleep(1.5); di("se cerró solo esa", consolas() == cons)
        if "--papelera" in sys.argv:
            if papelera(): print("la papelera tiene cosas tuyas: no pruebo el vaciado real")
            else:
                f = descargas() / "gallineta papelera.txt"; f.write_text("prueba"); tirar(f); time.sleep(.5); m = papelera()
                di(f"cuenta lo que hay en la papelera: {m}", m == 1)
                if m == 1: r = subprocess.run([str(EXE), "--vaciar"]).returncode; di("la vacía de verdad", r == 0 and papelera() == 0)
    finally:
        subprocess.run([str(EXE), "--salir"]); time.sleep(.5); REG.unlink(missing_ok=True)
        try: d.rmdir()
        except OSError: pass
        uso.write_bytes(copia) if copia is not None else uso.unlink(missing_ok=True)
