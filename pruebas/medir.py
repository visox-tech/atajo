"""Prueba Atajo en el escritorio real con teclas simuladas. Espera a que no haya actividad.
uso: python pruebas/medir.py [aperturas]"""
import ctypes as c, os, time, subprocess, psutil, statistics as st, sys
from pathlib import Path
from PIL import ImageGrab
u = c.WinDLL("user32", use_last_error=True); k = c.windll.kernel32
u.SetProcessDpiAwarenessContext(c.c_void_p(-4))
for f in ("GetForegroundWindow", "FindWindowW", "GetKeyboardLayout"): getattr(u, f).restype = c.c_void_p
EXE = Path(__file__).parent.parent / "target/release/atajo.exe"; DATOS = Path(os.environ["LOCALAPPDATA"]) / "VisoxKit/Atajo"
TSV = DATOS / "mediciones.tsv"; SAL = Path(__file__).parent.parent / "capturas"; SAL.mkdir(exist_ok=True)
N = next((int(a) for a in sys.argv[1:] if a.isdigit()), 20)

class KI(c.Structure): _fields_ = [("vk", c.c_ushort), ("sc", c.c_ushort), ("fl", c.c_uint), ("t", c.c_uint), ("ex", c.c_size_t)]
class U(c.Union): _fields_ = [("ki", KI), ("pad", c.c_byte * 32)]
class I(c.Structure): _fields_ = [("type", c.c_uint), ("u", U)]
MIA = 0
def ultima(): a = (c.c_uint * 2)(8, 0); u.GetLastInputInfo(a); return a[1]
def key(vk, up=False, uni=0):
    global MIA
    # Si llegó una tecla o un movimiento que no es de la prueba, alguien usa el equipo: se corta antes de pulsar nada más.
    if not up and MIA and 200 < (ultima() - MIA) & 0xffffffff < 1 << 31: sys.exit("usuario activo; prueba interrumpida")
    i = I(1, U(ki=KI(vk, uni, (2 if up else 0) | (4 if uni else 0), 0, 0))); assert u.SendInput(1, c.byref(i), 40) == 1; MIA = k.GetTickCount()
def tap(vk): key(vk); key(vk, True)
def win_space(): key(0x5B); key(0x20); time.sleep(.03); key(0x20, True); key(0x5B, True)
def idle():
    a = (c.c_uint * 2)(8, 0); u.GetLastInputInfo(a); return ((k.GetTickCount() - a[1]) & 0xffffffff) / 1000
def quieto(s=12, tope=300):
    global MIA
    t = time.time(); MIA = 0
    while idle() < s:
        if time.time() - t > tope: sys.exit("usuario activo; no se enviaron teclas")
        time.sleep(1)
def cls(h):
    b = c.create_unicode_buffer(120); u.GetClassNameW(c.c_void_p(h), b, 120); return b.value
def layout(h): return u.GetKeyboardLayout(u.GetWindowThreadProcessId(c.c_void_p(h), None)) or 0
def barra(): return u.FindWindowW("VisoxKit.Atajo", None)
def vis(): return bool(u.IsWindowVisible(c.c_void_p(barra())))
def texto(h): b = c.create_unicode_buffer(200); u.GetWindowTextW(c.c_void_p(h), b, 200); return b.value
def escribe(h, t):
    assert u.GetForegroundWindow() == h, "la barra no tiene el foco; no escribo en otra ventana"
    for ch in t: key(0, uni=ord(ch)); key(0, True, ord(ch))
    time.sleep(.15); f = time.time() + 2
    while not texto(h).endswith(t) and time.time() < f: time.sleep(.02)
    if not texto(h).endswith(t): sys.exit(f"alguien más está escribiendo: «{texto(h)}»; prueba interrumpida")
def foto(h, nombre, m=40):
    r = (c.c_long * 4)(); u.GetWindowRect(c.c_void_p(h), r)
    ImageGrab.grab(bbox=(r[0]-m, r[1]-m, r[2]+m, r[3]+m), all_screens=True).save(SAL / nombre); return list(r)
def arranca():
    subprocess.run([str(EXE), "--salir"]); time.sleep(.8)
    subprocess.Popen([str(EXE), "--medir"], cwd=str(Path.home())); time.sleep(1.5)
    h = barra(); assert h, "no arrancó"
    pid = c.c_uint(); u.GetWindowThreadProcessId(c.c_void_p(h), c.byref(pid)); return h, psutil.Process(pid.value)

if __name__ == "__main__":
    TSV.unlink(missing_ok=True); h, p = arranca()
    mem = lambda: {"privada_MB": round(p.memory_full_info().uss / 2**20, 2), "residente_MB": round(p.memory_info().rss / 2**20, 2)}
    for _ in range(60):
        if not [x for x in psutil.process_iter() if x.name() == "atajo.exe" and x.pid != p.pid]: break
        time.sleep(.5)
    print("índice listo; memoria", mem()); quieto()
    prev = u.GetForegroundWindow(); l0 = layout(prev); ok = dict(abre=0, foco=0, cierra=0, vuelve=0, teclado=0); raras = []
    for n in range(N):
        win_space(); time.sleep(.25); fg = u.GetForegroundWindow()
        ok["abre"] += vis(); ok["foco"] += fg == h
        if fg != h: raras.append((n, cls(fg or 0)))
        if vis(): tap(0x1B) if fg == h else win_space()
        time.sleep(.2); ok["cierra"] += not vis(); now = u.GetForegroundWindow(); ok["vuelve"] += now == prev
        ok["teclado"] += now == prev and layout(now) == l0
    print("de", N, ok, "raras", raras[:5])
    rows = [tuple(map(int, x.split("\t"))) for x in TSV.read_text().splitlines()]
    for name, col in (("foto del fondo", 4), ("dibujada", 0), ("en pantalla", 1)):
        v = sorted(r[col] / 1000 for r in rows); print(f"{name}: mediana {st.median(v):.1f} p95 {v[int(.95*(len(v)-1))]:.1f} max {v[-1]:.1f} primera {rows[0][col]/1000:.1f} ms")
    print("memoria tras uso", mem()); a = p.cpu_times(); t = time.time(); time.sleep(30); b = p.cpu_times()
    print("CPU en reposo: %.4f %%" % (100 * (b.user + b.system - a.user - a.system) / (time.time() - t) / psutil.cpu_count()))
