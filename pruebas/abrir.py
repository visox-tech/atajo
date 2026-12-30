"""Abre aplicaciones reales con Atajo (Calculadora: Store; Mapa de caracteres: clásica) y cierra solo las que abrió la prueba."""
import shutil
from medir import *
def procs(n): return {x.pid for x in psutil.process_iter() if x.name().lower() == n}
uso = DATOS / "uso.tsv"; copia = uso.read_bytes() if uso.exists() else None
h, p = arranca(); quieto()
try:
    for texto, proc in (("calcul", "calculatorapp.exe"), ("mapa de car", "charmap.exe")):
        antes = procs(proc); win_space(); time.sleep(.35); escribe(h, texto); foto(h, f"7-{proc}.png")
        t = time.time(); tap(0x0D); nuevos = set()
        while not nuevos and time.time() - t < 12: time.sleep(.05); nuevos = procs(proc) - antes
        dt = time.time() - t; time.sleep(2); fg = u.GetForegroundWindow(); b = c.create_unicode_buffer(200); u.GetWindowTextW(c.c_void_p(fg), b, 200)
        print(texto, "->", bool(nuevos), f"{dt:.2f}s", "| delante:", b.value, cls(fg), "| barra oculta:", not vis(), "| procesos hijos vivos:", len(procs("atajo.exe")) - 1)
        for x in nuevos: psutil.Process(x).terminate()
        time.sleep(.6)
    print("uso guardado:", [l.split("\t")[1] for l in uso.read_text(encoding="utf8").splitlines()])
finally:
    subprocess.run([str(EXE), "--salir"]); time.sleep(.5)
    uso.write_bytes(copia) if copia is not None else uso.unlink(missing_ok=True)
