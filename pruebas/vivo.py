"""Comprueba que el cristal sigue lo que hay detrás. La barra no sale en las capturas de pantalla,
así que pide a Atajo lo que está dibujando y lo compone sobre una captura."""
import tkinter as tk, os, math, struct
from medir import *
from PIL import Image, ImageTk, ImageGrab, ImageStat
import subprocess as sp

BIN = DATOS / "cuadro.bin"
def volcar(h, nombre=None):
    BIN.unlink(missing_ok=True); u.SendMessageW(c.c_void_p(h), 0x8003, 0, 0)
    b = BIN.read_bytes(); w, a, x, y, n, us = struct.unpack_from("<6i", b)
    im = Image.frombuffer("RGBa", (w, a), b[24:], "raw", "BGRa", 0, 1).convert("RGBA")
    if nombre:
        f = ImageGrab.grab(bbox=(x-60, y-40, x+w+60, y+a+40), all_screens=True).convert("RGBA"); f.alpha_composite(im, (60, 40)); f.convert("RGB").save(SAL / nombre)
    return im, n, us

if __name__ == "__main__":
    h, p = arranca()
    af = c.c_uint(); u.GetWindowDisplayAffinity(c.c_void_p(h), c.byref(af)); print("excluida de capturas:", hex(af.value))
    time.sleep(5); quieto(); prev = u.GetForegroundWindow()
    t = tk.Tk(); t.overrideredirect(True); t.attributes("-topmost", True); t.geometry("1100x620+410+110")
    cv = tk.Canvas(t, width=1100, height=620, bd=0, highlightthickness=0, bg="#101018"); cv.pack()
    im = Image.radial_gradient("L").resize((1300, 731)); gen = ImageTk.PhotoImage(Image.merge("RGB", [im.point(lambda v, k=k: 20 + v * k // 255) for k in (90, 30, 150)]))
    img = cv.create_image(-100, -50, image=gen, anchor="nw"); bola = cv.create_oval(0, 0, 150, 150, fill="#ffb020", outline="")
    def correr(s, mover=True, f0=[0]):
        fin = time.perf_counter() + s
        while time.perf_counter() < fin:
            if mover:
                f0[0] += 1; q = f0[0] / 25
                cv.coords(bola, 475 + 200 * math.sin(q), 190 + 80 * math.cos(q * 1.3), 625 + 200 * math.sin(q), 340 + 80 * math.cos(q * 1.3)); cv.coords(img, -100 + 60 * math.sin(q / 2), -50)
            t.update(); time.sleep(.012)
    correr(.5)
    try:
        win_space(); correr(.6); assert u.GetForegroundWindow() == h, "sin foco"
        cu = []
        for i in range(3): cu.append(volcar(h, f"vivo-{i+1}.png")[0].convert("RGB")); correr(.55)
        dif = lambda a, b: sum(ImageStat.Stat(Image.blend(a, b, .5)).mean) and sum(abs(x-y) for x, y in zip(a.crop((60,90,440,280)).resize((24,12)).tobytes(), b.crop((60,90,440,280)).resize((24,12)).tobytes())) / 864
        print("cambio medio entre cuadros con movimiento:", [round(dif(cu[i], cu[i+1]), 1) for i in range(2)])
        _, n0, us0 = volcar(h); a = p.cpu_times(); t0 = time.time(); correr(6); b = p.cpu_times(); _, n1, us1 = volcar(h); dt = time.time() - t0
        cpu = lambda a, b, dt: 100 * (b.user + b.system - a.user - a.system) / dt / psutil.cpu_count()
        print(f"en movimiento: {(n1-n0)/dt:.1f} cuadros/s, {(us1-us0)/max(n1-n0,1)/1000:.1f} ms por cuadro, CPU {cpu(a,b,dt):.2f} % del equipo")
        correr(2.5, False); a = p.cpu_times(); t0 = time.time(); correr(5, False); b = p.cpu_times(); print(f"abierta con fondo quieto: CPU {cpu(a,b,time.time()-t0):.2f} %"); print("memoria abierta", round(p.memory_full_info().uss/2**20, 1), "MB")
        cv.itemconfig(img, state="hidden"); cv.configure(bg="white"); correr(1, False); escribe(h, "co"); correr(.4, False); volcar(h, "vivo-blanco.png")
    finally:
        if u.GetForegroundWindow() == h: tap(0x1B)
        elif vis(): win_space()
        correr(.3); t.destroy(); u.SetForegroundWindow(c.c_void_p(prev))
    a = p.cpu_times(); time.sleep(15); b = p.cpu_times(); print(f"cerrada: CPU {cpu(a,b,15):.4f} %, memoria {p.memory_full_info().uss/2**20:.1f} MB, hilos {p.num_threads()}")
