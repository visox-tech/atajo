"""Prueba archivos y cuentas con teclas reales. Usa un archivo propio en Descargas y devuelve el portapapeles.
Espera a que no uses el equipo."""
from medir import *
sys.stdout.reconfigure(encoding="utf8")
u.GetClipboardData.restype = c.c_void_p; u.OpenClipboard.argtypes = [c.c_void_p]; u.SetClipboardData.argtypes = [c.c_uint, c.c_void_p]
k.GlobalLock.restype = c.c_void_p; k.GlobalLock.argtypes = k.GlobalUnlock.argtypes = [c.c_void_p]; k.GlobalAlloc.restype = c.c_void_p; k.GlobalAlloc.argtypes = [c.c_uint, c.c_size_t]
def di(que, bien): print("BIEN " if bien else "FALLA", que, flush=True)
def abrir_porta():
    for _ in range(20):
        if u.OpenClipboard(None): return
        time.sleep(.05)
    sys.exit("portapapeles ocupado")
def leer_porta():
    abrir_porta(); h = u.GetClipboardData(13); t = c.wstring_at(k.GlobalLock(h)) if h else None; h and k.GlobalUnlock(h); n = u.CountClipboardFormats(); u.CloseClipboard(); return t, n
def poner_porta(t):
    abrir_porta(); u.EmptyClipboard()
    if t is not None: b = t.encode("utf-16-le") + b"\0\0"; h = k.GlobalAlloc(2, len(b)); c.memmove(k.GlobalLock(h), b, len(b)); k.GlobalUnlock(h); u.SetClipboardData(13, h)
    u.CloseClipboard()
def espera(f, s=10):
    t = time.time()
    while time.time() - t < s:
        r = f()
        if r: return r
        time.sleep(.03)
def explorador():
    v = set(); T = c.WINFUNCTYPE(c.c_int, c.c_void_p, c.c_void_p)
    u.EnumWindows(T(lambda h, _: (cls(h) == "CabinetWClass" and u.IsWindowVisible(c.c_void_p(h)) and v.add(h), 1)[1]), 0); return v
def descargas():
    import uuid; g = (c.c_ubyte * 16)(*uuid.UUID("374DE290-123F-4565-9164-39C4925E467B").bytes_le); p = c.c_wchar_p()
    c.windll.shell32.SHGetKnownFolderPath(g, 0, None, c.byref(p)); return Path(p.value)
def abre(h, t): win_space(); time.sleep(.3); escribe(h, t); time.sleep(.35)

if __name__ == "__main__":
    f = descargas() / "gallineta atajo.cmd"; marca = f.with_name("gallineta-hecho.log"); uso = DATOS / "uso.tsv"; copia = uso.read_bytes() if uso.exists() else None; porta = None
    try:
        quieto(); h, p = arranca(); time.sleep(1); prev = u.GetForegroundWindow()
        f.write_text(f'@echo ok> "{marca}"\r\n@exit\r\n', "ascii")
        abre(h, "gallineta at"); tap(0x0D); di("abre un archivo recién creado en Descargas", espera(marca.exists)); time.sleep(.8)
        di("la barra se cierra", not vis()); di("guarda el uso", "archivo:" in uso.read_text("utf8"))
        u.SetForegroundWindow(c.c_void_p(prev)); time.sleep(.5); antes = explorador(); abre(h, "gallineta at"); tap(0x27)
        n = espera(lambda: explorador() - antes); time.sleep(1.2); di("la flecha lo muestra en su carpeta, delante", n and u.GetForegroundWindow() in n)
        for x in n or (): u.PostMessageW(c.c_void_p(x), 0x10, 0, 0)
        time.sleep(.6); u.SetForegroundWindow(c.c_void_p(prev)); time.sleep(.4); abre(h, "gallineta at"); f.unlink(); tap(0x0D); time.sleep(.4); di("si ya no existe, la fila sale y la barra sigue", vis())
        if u.GetForegroundWindow() == h: tap(0x1B); time.sleep(.3)
        porta, formatos = leer_porta()
        if porta is None and formatos: print("el portapapeles tiene algo que no es texto: no pruebo copiar")
        else:
            prev = u.GetForegroundWindow(); abre(h, "1500*12 + 18%"); tap(0x0D); time.sleep(.4); di(f"copia el resultado: {leer_porta()[0]}", leer_porta()[0] == "21240"); di("devuelve el foco", u.GetForegroundWindow() == prev); poner_porta(porta)
        a = p.memory_full_info().uss / 2**20; win_space(); time.sleep(.3); escribe(h, "inf"); time.sleep(.5); b = p.memory_full_info().uss / 2**20; tap(0x1B); time.sleep(1.5)
        print(f"memoria privada: cerrada {a:.1f} MB, buscando archivos {b:.1f} MB, al cerrar {p.memory_full_info().uss / 2**20:.1f} MB")
    finally:
        for x in (f, marca): x.unlink(missing_ok=True)
        subprocess.run([str(EXE), "--salir"]); time.sleep(.5); uso.write_bytes(copia) if copia is not None else uso.unlink(missing_ok=True)
