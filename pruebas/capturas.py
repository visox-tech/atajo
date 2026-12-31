"""Hace las capturas del README con la app real y una lista corta de aplicaciones de Windows.
Con el repo de Enchufe compilado al lado, prueba también los proyectos con un Docker de ejemplo.
No envía teclas y no toca el Atajo que esté encendido. Necesita haber usado Atajo una vez: toma de ahí los iconos."""
import ctypes as c, importlib.util, os, struct, subprocess, tempfile, threading, time, tkinter as tk
from ctypes import wintypes as w
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageGrab, ImageTk

RAIZ = Path(__file__).parent.parent; EXE = RAIZ / "target/release/atajo.exe"; SAL = RAIZ / "docs/images"
u = c.WinDLL("user32"); u.SetProcessDpiAwarenessContext(c.c_void_p(-4))
u.FindWindowW.restype = c.c_void_p; u.SendMessageW.argtypes = [c.c_void_p, c.c_uint, c.c_size_t, c.c_ssize_t]
USADAS = ["Explorador de archivos", "Terminal", "Calculadora", "Bloc de notas", "Paint", "Configuración"]
OTRAS = ["Reloj", "Fotos", "Recortes", "Herramienta Recortes", "Mapa de caracteres", "Administrador de tareas", "Calendario", "Cámara", "Panel de control", "WordPad", "Símbolo del sistema", "Windows PowerShell", "Seguridad de Windows", "Visual Studio Code", "Grabadora de sonidos", "Lupa"]

def recortar(origen, destino):
    """Copia del índice solo las aplicaciones elegidas. Formato: firma, fecha, cantidad, nombres e iconos."""
    b = origen.read_bytes(); n = struct.unpack_from("<I", b, 16)[0]; o = 20; apps = []
    for _ in range(n):
        par = []
        for _ in "ab": t = struct.unpack_from("<I", b, o)[0]; par.append(b[o + 4:o + 4 + t].decode()); o += 4 + t
        apps.append(par)
    lado = 48 * 48 * 4; si = [i for i, a in enumerate(apps) if a[0] in USADAS + OTRAS]
    s = b[:16] + struct.pack("<I", len(si))
    for i in si:
        for x in apps[i]: x = x.encode(); s += struct.pack("<I", len(x)) + x
    destino.write_bytes(s + b"".join(b[o + i * lado:o + (i + 1) * lado] for i in si))
    return {apps[i][0]: apps[i][1] for i in si}

def fondo(an, al):
    im = Image.new("RGB", (an, al), (14, 11, 26)); d = ImageDraw.Draw(im)
    for x, y, r, col in ((.2, .15, .3, (92, 52, 170)), (.8, .3, .26, (28, 92, 150)), (.52, .85, .34, (150, 48, 120)), (.95, .95, .2, (60, 40, 150))):
        d.ellipse((an * x - an * r, al * y - an * r, an * x + an * r, al * y + an * r), fill=col)
    im = im.filter(ImageFilter.GaussianBlur(110)); d = ImageDraw.Draw(im, "RGBA")
    for i in range(-al, an, 74): d.line((i, al, i + al, 0), fill=(255, 255, 255, 20), width=3)
    return im

ENCH = RAIZ.parent / "enchufe"
def enchufe(datos):
    """Enciende el Enchufe real contra el Docker de ejemplo de sus propias pruebas."""
    exe = ENCH / "target/release/enchufe.exe"
    if not exe.exists(): print("sin Enchufe al lado: no se prueban los proyectos"); return None, None
    m = importlib.util.spec_from_file_location("docker_ejemplo", ENCH / "pruebas/capturas.py"); d = importlib.util.module_from_spec(m); m.loader.exec_module(d)
    (datos / "VisoxKit/Enchufe").mkdir(parents=True)
    (datos / "VisoxKit/Enchufe/rutas.tsv").write_text("Tienda/API/4000\tdocs/\n", "utf8")
    return subprocess.Popen([str(exe), "--demo", "--inicio"], env=os.environ | {"LOCALAPPDATA": str(datos)}), d

def correr():
    datos = Path(tempfile.mkdtemp()); mio = datos / "VisoxKit/Atajo"; mio.mkdir(parents=True)
    apps = recortar(Path(os.environ["LOCALAPPDATA"]) / "VisoxKit/Atajo/apps.bin", mio / "apps.bin"); print("aplicaciones:", ", ".join(apps))
    (mio / "uso.tsv").write_text("".join(f"{apps[a]}\t{20 - i}\t1\n" for i, a in enumerate(USADAS) if a in apps), "utf8")
    docs = datos / "ejemplo/Documentos"
    for x in ("Negocio/Presupuesto 2026.xlsx", "Negocio/Contrato de alquiler.pdf", "Universidad/Tesis/Presupuesto de tesis.docx", "Universidad/Tesis/Capítulo 1.docx", "Viajes/Presupuesto Cusco.pdf"):
        (docs / x).parent.mkdir(parents=True, exist_ok=True); (docs / x).write_text("")
    codigo = datos / "ejemplo/Proyectos"
    for x in ("recetas-web", "recetas-app", "blog"): (codigo / x).mkdir(parents=True); (codigo / x / "package.json").write_text("{}")
    subprocess.run([str(EXE), "--archivos", str(docs), str(codigo)], env=os.environ | {"LOCALAPPDATA": str(datos)}, check=True)
    t = tk.Tk(); t.overrideredirect(True); an, al = t.winfo_screenwidth(), t.winfo_screenheight(); t.geometry(f"{an}x{al}+0+0"); t.attributes("-topmost", True)
    oscuro = ImageTk.PhotoImage(fondo(an, al)); claro = Image.new("RGB", (an, al), "white"); d = ImageDraw.Draw(claro)
    for i, col in enumerate(("#6b3fa0", "#2563c9", "#0b7a75", "#b4325f", "#a84b12")): d.rounded_rectangle((an // 2 - 640 + i * 262, 40, an // 2 - 410 + i * 262, 900), 40, fill=col)
    claro = ImageTk.PhotoImage(claro); et = tk.Label(t, image=oscuro, bd=0); et.pack()
    def espera(s):
        f = time.time() + s
        while time.time() < f: t.update(); time.sleep(.01)
    pt = w.POINT(); u.GetCursorPos(c.byref(pt)); u.SetCursorPos(an - 5, 5); espera(.5)
    e, docker = enchufe(datos); espera(1)
    p = subprocess.Popen([str(EXE), "--demo"], env=os.environ | {"LOCALAPPDATA": str(datos)})
    try:
        for _ in range(50):
            espera(.1); h = u.FindWindowW("VisoxKit.Atajo.Demo", None)
            if h and u.IsWindowVisible(c.c_void_p(h)): break
        env = lambda m, a: (u.SendMessageW(h, m, a, 0), espera(.05)); escribe = lambda s: [env(0x102, ord(x)) for x in s]
        tecla = lambda v: env(0x100, v); privado = RAIZ / "capturas"; privado.mkdir(exist_ok=True)
        def foto(nombre, SAL=SAL):
            espera(.6); u.SendMessageW(h, 0x8003, 0, 0); b = (mio / "cuadro.bin").read_bytes(); a, alto, x, y, _, _ = struct.unpack_from("<6i", b)
            capa = Image.frombuffer("RGBa", (a, alto), b[24:], "raw", "BGRa", 0, 1).convert("RGBA"); m = 40
            f = ImageGrab.grab(bbox=(x - m, y - m, x + a + m, y + alto + m)).convert("RGBA"); f.alpha_composite(capa, (m, m)); f.convert("RGB").save(SAL / nombre, optimize=True)
        espera(.8); foto("portada.png"); escribe("clcu"); foto("buscar.png"); escribe("\b" * 4)
        escribe("presup"); foto("archivos.png"); escribe("\b" * 6)
        for i, x in enumerate(("15% de 1,250", "5 km a millas", "contrato de alq")): escribe(x); foto("cuentas.png" if i == 0 else f"c{i}.png", SAL if i == 0 else privado); escribe("\b" * len(x))
        escribe("terminal rec"); foto("terminal.png"); escribe("\b" * 12)
        escribe("vaciar"); tecla(0x0D); foto("ordenes.png"); escribe("\b" * 6)
        escribe("teclas"); tecla(0x0D); foto("teclas.png"); tecla(0x1B)
        if e:
            di = lambda que, bien: print("BIEN " if bien else "FALLA", que); visible = lambda: bool(u.IsWindowVisible(c.c_void_p(u.FindWindowW("VisoxKit.Enchufe.Demo", None))))
            escribe("reloj"); foto("p0-reloj.png", privado); escribe("\b" * 5)
            escribe("tienda"); foto("docker.png"); tecla(0x0D); foto("p0-encendiendo.png", privado)  # Docker empieza apagado
            threading.Thread(target=docker.servir, daemon=True).start(); espera(2.5); di("al encender Docker, Enchufe sigue cerrado", not visible())
            foto("proyectos.png"); escribe("\b" * 6)
            escribe("tie docs"); foto("p1-ruta.png", privado); escribe("\b" * 8)
            escribe("reservas"); foto("p2-apagado.png", privado); tecla(0x0D); espera(.2); tecla(0x0D); foto("p3-encendiendo.png", privado)
            espera(2.5); foto("p4-encendido.png", privado); di(f"encender una sola vez: {docker.PEDIDOS}", docker.PEDIDOS == ["/containers/reservas/start"])
            di("Enchufe sigue cerrado", not visible()); tecla(0x27); espera(.8); di("la flecha abre Enchufe", visible())
            q = u.FindWindowW("VisoxKit.Enchufe.Demo", None); u.SendMessageW(q, 0x8003, 0, 0); b = (datos / "VisoxKit/Enchufe/cuadro.bin").read_bytes(); a, alto = struct.unpack_from("<2i", b)
            Image.frombuffer("RGBa", (a, alto), b[24:], "raw", "BGRa", 0, 1).convert("RGBA").save(privado / "p5-acciones.png")
            escribe("\b" * 8); e.terminate(); e = None; espera(.5)
        et.configure(image=claro); espera(1.5); foto("fondo-claro.png")
    finally:
        p.terminate(); e and e.terminate(); t.destroy(); u.SetCursorPos(pt.x, pt.y)

if __name__ == "__main__": correr()
