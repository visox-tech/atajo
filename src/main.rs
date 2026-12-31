//! Atajo: Win + Espacio, unas letras y Enter para abrir una aplicación.
#![windows_subsystem = "windows"]

mod buscar;
mod cristal;
mod indice;

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicIsize, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Performance::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use cristal::{Caja, Imagen};
use indice::{App, Uso};

// Medidas a 96 ppp.
const ANCHO: f32 = 440.0;
const CAMPO: f32 = 46.0;
const FILA: f32 = 38.0;
const PIE: f32 = 7.0;
const FILAS: usize = 6;
const MARGEN: f32 = 28.0; // sitio para la sombra
const RADIO: f32 = 20.0;
const ICONO: f32 = 22.0;

const TEXTO: u32 = 0xF3F0FA;
const SUAVE: u32 = 0xC2BBD0;
const MORADO: u32 = 0x9B6CF0;

const WM_INDICE: u32 = WM_APP + 1;
const WM_FONDO: u32 = WM_APP + 2;
const WM_VOLCAR: u32 = WM_APP + 3; // solo con --medir
/// Pausa entre fotos del fondo: con movimiento y cuando lleva un segundo quieto.
const CUADRO: [Duration; 2] = [Duration::from_millis(33), Duration::from_millis(66)];
const SALIR: &str = "atajo:salir";
const REINDEXAR_CADA: Duration = Duration::from_secs(600);

/// Tecla sin uso. El gancho cambia Win + Espacio por Win + esta tecla, que sí está registrada
/// como atajo: Windows le da el foco a quien recibe WM_HOTKEY y no abre el menú Inicio.
const VK_MASK: u16 = 0xE8;

static ANTERIOR: AtomicIsize = AtomicIsize::new(0);
static T0: AtomicI64 = AtomicI64::new(0);
static ESPACIO: AtomicBool = AtomicBool::new(false);
static MEDIR: AtomicBool = AtomicBool::new(false);
/// Con --demo: datos de ejemplo, al doble de tamaño y sin teclas globales. Para capturas y pruebas.
static DEMO: AtomicBool = AtomicBool::new(false);
static INDEXANDO: AtomicBool = AtomicBool::new(false);
/// Cambia al abrir y al cerrar: el hilo que sigue el fondo termina cuando ya no es el suyo.
static APERTURA: AtomicUsize = AtomicUsize::new(0);
static FILAS_VISTAS: AtomicUsize = AtomicUsize::new(FILAS);
static FONDO: Mutex<Option<Fondo>> = Mutex::new(None);

static CUADROS: AtomicUsize = AtomicUsize::new(0);
static CUADROS_US: AtomicI64 = AtomicI64::new(0);

thread_local!(static ESTADO: RefCell<Estado> = RefCell::new(Estado::default()));

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn ahora() -> i64 {
    let mut t = 0;
    unsafe { QueryPerformanceCounter(&mut t) };
    t
}

fn micros(ticks: i64) -> i64 {
    let mut f = 1;
    unsafe { QueryPerformanceFrequency(&mut f) };
    ticks * 1_000_000 / f
}

/// Mapa de bits de 32 bits que GDI y nosotros podemos escribir.
struct Lienzo {
    dc: HDC,
    bmp: HBITMAP,
    antes: HGDIOBJ,
    px: *mut u32,
    w: usize,
    h: usize,
}

impl Lienzo {
    unsafe fn nuevo(w: usize, h: usize) -> Option<Self> {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w as i32;
        bi.bmiHeader.biHeight = -(h as i32);
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let dc = CreateCompatibleDC(null_mut());
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            DeleteDC(dc);
            return None;
        }
        let antes = SelectObject(dc, bmp);
        Some(Lienzo { dc, bmp, antes, px: bits as _, w, h })
    }

    fn px(&mut self) -> &mut [u32] {
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.px, self.w * self.h)
        }
    }
}

impl Drop for Lienzo {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.antes);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

/// Cristal ya calculado por el hilo que sigue lo que hay detrás.
struct Fondo {
    apertura: usize,
    foto: Imagen,
    borrosa: Imagen,
    tinte: f32,
    px: Vec<u32>,
}

/// Alto de la ventana y sitio del panel para un número de filas.
fn medidas(e: f32, filas: usize, tope: usize) -> (usize, Caja) {
    let h = CAMPO + filas as f32 * FILA + PIE;
    let alto = (((h + 2.0 * MARGEN) * e) as usize).min(tope);
    (alto, Caja { x: MARGEN * e, y: MARGEN * e, w: ANCHO * e, h: h * e, r: RADIO * e })
}

fn radio(e: f32) -> usize {
    (2.6 * e).round() as usize
}

unsafe fn fotografiar(l: &Lienzo, x: i32, y: i32) {
    let pantalla = GetDC(null_mut());
    BitBlt(l.dc, 0, 0, l.w as i32, l.h as i32, pantalla, x, y, SRCCOPY);
    ReleaseDC(null_mut(), pantalla);
}

/// Mientras la barra está abierta, rehace el cristal cuando cambia lo que hay detrás.
/// La barra no sale en las fotos porque está excluida de las capturas de pantalla.
unsafe fn seguir_fondo(h: HWND, apertura: usize, (x, y): (i32, i32), e: f32, mut antes: Vec<u32>, mut tinte: f32) {
    let w = ((ANCHO + 2.0 * MARGEN) * e) as usize;
    let Some(mut l) = Lienzo::nuevo(w, antes.len() / w) else { return };
    let mut quieto = 0;
    while APERTURA.load(Relaxed) == apertura {
        let t = Instant::now();
        fotografiar(&l, x, y);
        let igual = l.px() == &antes[..];
        let (alto, panel) = medidas(e, FILAS_VISTAS.load(Relaxed), l.h);
        if !igual || quieto < 12 {
            antes.copy_from_slice(l.px());
            let foto = Imagen { w, h: l.h, px: antes.clone() };
            let borrosa = foto.borrosa(radio(e));
            // El tinte sube rápido, para no perder la lectura, y baja despacio, para no parpadear.
            let meta = cristal::tinte_para(&borrosa, panel);
            tinte += (meta - tinte) * if meta > tinte { 0.6 } else { 0.2 };
            let mut px = vec![0; w * alto];
            cristal::cristal(&mut px, w, &foto, &borrosa, panel, e, tinte);
            if let Ok(mut f) = FONDO.lock() {
                *f = Some(Fondo { apertura, foto, borrosa, tinte, px });
            }
            PostMessageW(h, WM_FONDO, 0, 0);
        }
        quieto = if igual { quieto + 1 } else { 0 };
        if MEDIR.load(Relaxed) && !igual {
            CUADROS.fetch_add(1, Relaxed);
            CUADROS_US.fetch_add(t.elapsed().as_micros() as i64, Relaxed);
        }
        std::thread::sleep(CUADRO[(quieto > 30) as usize].saturating_sub(t.elapsed()).max(Duration::from_millis(4)));
    }
}

/// Lo que solo existe mientras la barra está abierta.
struct Vista {
    x: i32,
    y: i32,
    esc: f32,
    foto: Imagen,
    borrosa: Imagen,
    tinte: f32,
    fondo: Vec<u32>,
    lienzo: Lienzo,
    trazo: Lienzo,
    fuentes: [HFONT; 2],
    iconos: HashMap<usize, Option<Vec<u32>>>,
    raton: (i32, i32),
}

impl Drop for Vista {
    fn drop(&mut self) {
        self.fuentes.iter().for_each(|f| unsafe {
            DeleteObject(*f);
        });
    }
}

#[derive(Default)]
struct Estado {
    apps: Vec<App>,
    uso: Uso,
    texto: String,
    vistos: Vec<usize>,
    sel: usize,
    desde: usize,
    indexado: Option<Instant>,
    vista: Option<Vista>,
}

impl Estado {
    fn cargar(&mut self) {
        if let Ok(apps) = indice::leer() {
            self.apps = apps;
        }
        self.filtrar();
    }

    fn filtrar(&mut self) {
        let b = buscar::normalizar(&self.texto);
        let vacio = b.trim().is_empty();
        let mut v: Vec<(i32, (u32, u64), usize)> = self
            .apps
            .iter()
            .enumerate()
            .filter(|(_, a)| !(vacio && (a.relleno || a.id == SALIR)))
            .filter_map(|(i, a)| {
                let uso = self.uso.veces(&a.id);
                let p = buscar::puntos(&a.clave, &b)?;
                let extra = if vacio { 0 } else { (uso.0.min(20) * 3) as i32 - if a.relleno { 450 } else { 0 } };
                Some((p + extra, uso, i))
            })
            .collect();
        // La lista ya viene en orden alfabético: solo decide el empate.
        v.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then(a.2.cmp(&b.2)));
        self.vistos = v.into_iter().map(|x| x.2).collect();
        self.sel = 0;
        self.desde = 0;
    }

    fn mover(&mut self, pasos: isize, dar_vuelta: bool) {
        let n = self.vistos.len() as isize;
        if n == 0 {
            return;
        }
        let s = self.sel as isize + pasos;
        self.sel = if dar_vuelta { s.rem_euclid(n) } else { s.clamp(0, n - 1) } as usize;
        if self.sel < self.desde {
            self.desde = self.sel;
        } else if self.sel >= self.desde + FILAS {
            self.desde = self.sel + 1 - FILAS;
        }
    }

    fn fila_en(&self, x: i32, y: i32) -> Option<usize> {
        let v = self.vista.as_ref()?;
        let (x, y) = (x as f32 / v.esc - MARGEN, y as f32 / v.esc - MARGEN - CAMPO);
        if !(0.0..ANCHO).contains(&x) || y < 0.0 {
            return None;
        }
        let f = (y / FILA) as usize;
        (f < FILAS && self.desde + f < self.vistos.len()).then_some(self.desde + f)
    }

    /// Dibuja todo y devuelve el alto de la ventana en píxeles.
    unsafe fn componer(&mut self) -> usize {
        let Some(v) = self.vista.as_mut() else { return 0 };
        let e = v.esc;
        let filas = self.vistos.len().min(FILAS).max(1);
        let w = v.lienzo.w;
        let (alto, panel) = medidas(e, filas, v.lienzo.h);
        FILAS_VISTAS.store(filas, Relaxed);
        if v.fondo.len() != w * alto {
            v.fondo = vec![0; w * alto];
            cristal::cristal(&mut v.fondo, w, &v.foto, &v.borrosa, panel, e, v.tinte);
        }
        v.lienzo.px()[..w * alto].copy_from_slice(&v.fondo);

        // Campo: lupa, texto y cursor.
        let x0 = panel.x + 18.0 * e;
        let medio = panel.y + CAMPO * e / 2.0;
        lupa(v.lienzo.px(), w, x0 + 9.0 * e, medio - 1.5 * e, e);
        let xt = x0 + 32.0 * e;
        let caja = (xt, panel.y, panel.x + panel.w - 20.0 * e - xt, CAMPO * e);
        let (t, c) = if self.texto.is_empty() { ("Buscar aplicaciones", SUAVE) } else { (self.texto.as_str(), TEXTO) };
        let ancho = escribir(&mut v.lienzo, &mut v.trazo, v.fuentes[0], t, caja, c);
        let xc = if self.texto.is_empty() { xt - 3.0 * e } else { xt + ancho + 1.5 * e };
        cristal::relleno(v.lienzo.px(), w, Caja { x: xc, y: medio - 9.0 * e, w: 1.6 * e, h: 18.0 * e, r: 0.8 * e }, 0xC9AEFF, 1.0);
        let linea = Caja { x: panel.x + 14.0 * e, y: (panel.y + CAMPO * e - 1.0).round(), w: panel.w - 28.0 * e, h: 1.0, r: 0.0 };
        cristal::relleno(v.lienzo.px(), w, linea, 0xFFFFFF, 0.10);

        let y_fila = |f: usize| panel.y + (CAMPO + f as f32 * FILA) * e;
        if self.vistos.is_empty() {
            let t = if self.apps.len() <= 1 { "Leyendo tus aplicaciones…" } else { "Sin resultados" };
            escribir(&mut v.lienzo, &mut v.trazo, v.fuentes[1], t, (xt, y_fila(0) + 3.0 * e, panel.w - 80.0 * e, FILA * e), SUAVE);
            return alto;
        }
        for f in 0..filas {
            let n = self.desde + f;
            let Some(&i) = self.vistos.get(n) else { break };
            let y = y_fila(f) + 3.0 * e;
            if n == self.sel {
                let s = Caja { x: panel.x + 7.0 * e, y: y + 1.0 * e, w: panel.w - 14.0 * e, h: (FILA - 2.0) * e, r: 12.0 * e };
                cristal::relleno(v.lienzo.px(), w, s, MORADO, 0.30);
            }
            let lado = (ICONO * e).round() as usize;
            let app = &self.apps[i];
            if let Some(ic) = v.iconos.entry(i).or_insert_with(|| if app.id == SALIR { None } else { indice::icono(app, lado) }) {
                let (ix, iy) = (x0 as usize, (y + (FILA * e - lado as f32) / 2.0) as usize);
                cristal::pegar(v.lienzo.px(), w, ic, lado, ix, iy);
            }
            let caja = (xt, y, panel.x + panel.w - 20.0 * e - xt, FILA * e);
            escribir(&mut v.lienzo, &mut v.trazo, v.fuentes[1], &app.nombre, caja, TEXTO);
        }
        if self.vistos.len() > FILAS {
            let total = FILAS as f32 * FILA * e - 8.0 * e;
            let n = self.vistos.len() as f32;
            let h = (total * FILAS as f32 / n).max(18.0 * e);
            let y = y_fila(0) + 7.0 * e + (total - h) * self.desde as f32 / (n - FILAS as f32);
            cristal::relleno(v.lienzo.px(), w, Caja { x: panel.x + panel.w - 5.0 * e, y, w: 2.0 * e, h, r: e }, 0xFFFFFF, 0.28);
        }
        alto
    }
}

fn lupa(px: &mut [u32], w: usize, cx: f32, cy: f32, e: f32) {
    let (r, g) = (5.6 * e, 0.85 * e);
    let fin = (cx + r * 0.72, cy + r * 0.72);
    for y in (cy - 9.0 * e) as usize..(cy + 12.0 * e) as usize {
        for x in (cx - 9.0 * e) as usize..(cx + 12.0 * e) as usize {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let aro = ((dx * dx + dy * dy).sqrt() - r).abs();
            let (ax, ay) = (x as f32 + 0.5 - fin.0, y as f32 + 0.5 - fin.1);
            let t = ((ax + ay) / 2.0).clamp(0.0, 4.0 * e);
            let palo = ((ax - t).powi(2) + (ay - t).powi(2)).sqrt();
            let k = (g + 0.5 - aro.min(palo)).clamp(0.0, 1.0);
            if k > 0.0 {
                cristal::sobre(&mut px[y * w + x], SUAVE, (k * 255.0) as u32);
            }
        }
    }
}

/// Escribe una línea centrada en vertical. GDI dibuja blanco sobre negro y eso sirve de máscara.
unsafe fn escribir(l: &mut Lienzo, trazo: &mut Lienzo, fuente: HFONT, t: &str, caja: (f32, f32, f32, f32), color: u32) -> f32 {
    let (x, y, w, h) = (caja.0 as usize, caja.1 as usize, (caja.2 as usize).min(trazo.w), (caja.3 as usize).min(trazo.h));
    trazo.px().fill(0);
    let antes = SelectObject(trazo.dc, fuente);
    SetBkMode(trazo.dc, TRANSPARENT as _);
    SetTextColor(trazo.dc, 0xFFFFFF);
    let t = wide(t);
    let mut r = RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 };
    DrawTextW(trazo.dc, t.as_ptr(), -1, &mut r, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
    let mut m = SIZE { cx: 0, cy: 0 };
    GetTextExtentPoint32W(trazo.dc, t.as_ptr(), t.len() as i32 - 1, &mut m);
    SelectObject(trazo.dc, antes);

    let (tw, lw) = (trazo.w, l.w);
    let mascara = trazo.px();
    let px = l.px();
    for j in 0..h {
        for i in 0..w {
            let a = mascara[j * tw + i] >> 8 & 255;
            if a > 0 {
                if let Some(p) = px.get_mut((y + j) * lw + x + i) {
                    cristal::sobre(p, color, a);
                }
            }
        }
    }
    (m.cx as f32).min(w as f32)
}

/// Prepara la barra en la pantalla donde está el ratón.
unsafe fn preparar() -> Option<Vista> {
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    let mon = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
    let mut m: MONITORINFO = std::mem::zeroed();
    m.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(mon, &mut m);
    let (mut dx, mut dy) = (96, 96);
    GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    let demo = DEMO.load(Relaxed);
    let e = if demo { 2.0 } else { dx as f32 / 96.0 };
    let w = ((ANCHO + 2.0 * MARGEN) * e) as usize;
    let h = ((CAMPO + FILAS as f32 * FILA + PIE + 2.0 * MARGEN) * e) as usize + 1;
    let r = m.rcWork;
    let x = r.left + (r.right - r.left - w as i32) / 2;
    let y = r.top + if demo { 130 } else { (r.bottom - r.top) * 24 / 100 - (MARGEN * e) as i32 };

    let mut lienzo = Lienzo::nuevo(w, h)?;
    fotografiar(&lienzo, x, y);
    let foto = Imagen { w, h, px: lienzo.px().to_vec() };
    let borrosa = foto.borrosa(radio(e));
    let tinte = cristal::tinte_para(&borrosa, medidas(e, FILAS, h).1);
    let fuente = |alto: f32| {
        CreateFontW(
            -(alto * e).round() as i32, 0, 0, 0, FW_NORMAL as i32, 0, 0, 0, DEFAULT_CHARSET as _, OUT_DEFAULT_PRECIS as _,
            CLIP_DEFAULT_PRECIS as _, ANTIALIASED_QUALITY as _, 0, wide("Segoe UI Variable Text").as_ptr(),
        )
    };
    Some(Vista {
        x,
        y,
        esc: e,
        borrosa,
        foto,
        tinte,
        fondo: Vec::new(),
        lienzo,
        trazo: Lienzo::nuevo(w, (CAMPO * e) as usize + 1)?,
        fuentes: [fuente(16.5), fuente(14.0)],
        iconos: HashMap::new(),
        raton: (p.x, p.y),
    })
}

unsafe fn redibujar(h: HWND) {
    ESTADO.with_borrow_mut(|s| {
        let alto = s.componer();
        let Some(v) = &s.vista else { return };
        let pos = POINT { x: v.x, y: v.y };
        let tam = SIZE { cx: v.lienzo.w as i32, cy: alto as i32 };
        let origen = POINT { x: 0, y: 0 };
        let mezcla = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        GdiFlush();
        UpdateLayeredWindow(h, null_mut(), &pos, &tam, v.lienzo.dc, &origen, 0, &mezcla, ULW_ALPHA);
    });
}

unsafe fn mostrar(h: HWND, t0: i64) {
    let aviso = micros(ahora() - t0);
    ANTERIOR.store(GetForegroundWindow() as isize, Relaxed);
    let Some(vista) = preparar() else { return };
    let foto = micros(ahora() - t0);
    let viejo = ESTADO.with_borrow_mut(|s| {
        s.vista = Some(vista);
        s.texto.clear();
        s.filtrar();
        s.indexado.is_none_or(|t| t.elapsed() > REINDEXAR_CADA)
    });
    redibujar(h);
    let dibujada = micros(ahora() - t0);
    let demo = DEMO.load(Relaxed);
    SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE | if demo { SWP_NOACTIVATE } else { 0 });
    if !demo {
        SetForegroundWindow(h);
    }
    if MEDIR.load(Relaxed) {
        DwmFlush();
        let en_pantalla = micros(ahora() - t0);
        let foco = (GetForegroundWindow() == h) as u8;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(indice::carpeta().join("mediciones.tsv")) {
            let _ = writeln!(f, "{dibujada}\t{en_pantalla}\t{foco}\t{aviso}\t{foto}");
        }
    }
    let apertura = APERTURA.fetch_add(1, Relaxed) + 1;
    let partida = ESTADO.with_borrow(|s| s.vista.as_ref().map(|v| ((v.x, v.y), v.esc, v.foto.px.clone(), v.tinte)));
    let mut afinidad = 0;
    GetWindowDisplayAffinity(h, &mut afinidad);
    // Si Windows no pudo excluir la barra de las capturas, se vería a sí misma: queda la primera foto.
    if let (Some((pos, e, px, tinte)), WDA_EXCLUDEFROMCAPTURE) = (partida, afinidad) {
        let h = h as isize;
        std::thread::spawn(move || seguir_fondo(h as HWND, apertura, pos, e, px, tinte));
    }
    if viejo {
        reindexar(h, Duration::ZERO);
    }
}

unsafe fn ocultar(h: HWND, devolver_foco: bool) {
    if IsWindowVisible(h) == 0 {
        return;
    }
    APERTURA.fetch_add(1, Relaxed);
    let antes = ANTERIOR.swap(0, Relaxed) as HWND;
    if devolver_foco && IsWindow(antes) != 0 {
        SetForegroundWindow(antes);
    }
    ShowWindow(h, SW_HIDE);
    ESTADO.with(|s| {
        if let Ok(mut s) = s.try_borrow_mut() {
            s.vista = None;
        }
    });
}

fn hijo(args: &[&str]) -> std::io::Result<std::process::Child> {
    let mut c = Command::new(std::env::current_exe()?);
    c.args(args).creation_flags(0x4000 * (args[0] == "--indexar") as u32); // prioridad baja al indexar
    if let Some(casa) = std::env::var_os("USERPROFILE") {
        c.current_dir(casa);
    }
    c.spawn()
}

fn reindexar(h: HWND, espera: Duration) {
    if DEMO.load(Relaxed) || INDEXANDO.swap(true, Relaxed) {
        return;
    }
    let h = h as isize;
    std::thread::spawn(move || {
        let correr = |args: &[&str]| {
            let bien = hijo(args).and_then(|mut c| c.wait()).is_ok_and(|s| s.success());
            unsafe { PostMessageW(h as HWND, WM_INDICE, bien as usize, 0) };
        };
        if indice::hay_lista() {
            std::thread::sleep(espera);
        } else {
            correr(&["--indexar", "nombres"]);
        }
        correr(&["--indexar"]);
        INDEXANDO.store(false, Relaxed);
    });
}

unsafe fn abrir_elegida(h: HWND) {
    let id = ESTADO.with_borrow_mut(|s| {
        let id = s.vistos.get(s.sel).map(|&i| s.apps[i].id.clone())?;
        if id != SALIR {
            s.uso.sumar(&id);
        }
        Some(id)
    });
    match id.as_deref() {
        None => {}
        Some(SALIR) => {
            ocultar(h, true);
            DestroyWindow(h);
        }
        Some(id) => {
            AllowSetForegroundWindow(ASFW_ANY); // para que la aplicación salga delante
            let _ = hijo(&["--abrir", id]);
            ocultar(h, false);
        }
    }
}

unsafe fn abrir(id: &str) -> bool {
    CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
    let destino = wide(&if id.contains("://") { id.to_owned() } else { format!("shell:AppsFolder\\{id}") });
    let mut e: SHELLEXECUTEINFOW = std::mem::zeroed();
    e.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    e.fMask = SEE_MASK_NOASYNC;
    e.lpFile = destino.as_ptr();
    e.nShow = SW_SHOWNORMAL;
    ShellExecuteExW(&mut e) != 0
}

fn pulsada(vk: u16) -> bool {
    unsafe { GetAsyncKeyState(vk as i32) < 0 }
}

unsafe fn enviar_mascara() {
    let tecla = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_MASK, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    let pares = [tecla(0), tecla(KEYEVENTF_KEYUP)];
    SendInput(2, pares.as_ptr(), size_of::<INPUT>() as i32);
}

unsafe extern "system" fn gancho(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = &*(l as *const KBDLLHOOKSTRUCT);
        if k.vkCode == VK_SPACE as u32 {
            let baja = w as u32 == WM_KEYDOWN || w as u32 == WM_SYSKEYDOWN;
            if !baja {
                if ESPACIO.swap(false, Relaxed) {
                    return 1;
                }
            } else if ESPACIO.load(Relaxed) {
                return 1; // repetición mientras se mantiene pulsada
            } else if (pulsada(VK_LWIN) || pulsada(VK_RWIN)) && !pulsada(VK_CONTROL) && !pulsada(VK_MENU) && !pulsada(VK_SHIFT) {
                T0.store(ahora(), Relaxed);
                ESPACIO.store(true, Relaxed);
                enviar_mascara();
                return 1;
            }
        }
    }
    CallNextHookEx(null_mut(), code, w, l)
}

unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (mx, my) = ((l & 0xFFFF) as i16 as i32, (l >> 16 & 0xFFFF) as i16 as i32);
    match msg {
        WM_HOTKEY => {
            if IsWindowVisible(h) != 0 {
                ocultar(h, true)
            } else {
                mostrar(h, T0.load(Relaxed))
            }
        }
        WM_ACTIVATE if (w & 0xFFFF) as u32 == WA_INACTIVE && !DEMO.load(Relaxed) => ocultar(h, false),
        WM_INDICE => {
            ESTADO.with_borrow_mut(|s| {
                s.indexado = Some(Instant::now());
                if w == 1 {
                    let (sel, desde) = (s.sel, s.desde);
                    cargar(s);
                    if let Some(v) = &mut s.vista {
                        v.iconos.clear();
                    }
                    if sel < s.vistos.len() {
                        (s.sel, s.desde) = (sel, desde);
                    }
                }
            });
            redibujar(h);
        }
        WM_FONDO => {
            let nuevo = FONDO.lock().ok().and_then(|mut f| f.take());
            let cambio = ESTADO.with_borrow_mut(|s| match (nuevo, &mut s.vista) {
                (Some(f), Some(v)) if f.apertura == APERTURA.load(Relaxed) => {
                    (v.foto, v.borrosa, v.tinte, v.fondo) = (f.foto, f.borrosa, f.tinte, f.px);
                    true
                }
                _ => false,
            });
            if cambio {
                redibujar(h);
            }
        }
        // Las capturas de pantalla no ven la barra: para probarla se guarda lo que dibuja.
        WM_VOLCAR if MEDIR.load(Relaxed) => ESTADO.with_borrow_mut(|s| {
            let Some(v) = &mut s.vista else { return };
            let (ancho, alto) = (v.lienzo.w, v.fondo.len() / v.lienzo.w);
            let mut b: Vec<u8> = Vec::with_capacity(24 + ancho * alto * 4);
            for n in [ancho as i32, alto as i32, v.x, v.y, CUADROS.load(Relaxed) as i32, CUADROS_US.load(Relaxed) as i32] {
                b.extend(n.to_le_bytes());
            }
            v.lienzo.px()[..ancho * alto].iter().for_each(|p| b.extend(p.to_le_bytes()));
            let _ = std::fs::write(indice::carpeta().join("cuadro.bin"), b);
        }),
        WM_KEYDOWN => {
            let mover = |n, vuelta| ESTADO.with_borrow_mut(|s| s.mover(n, vuelta));
            match w as u16 {
                VK_ESCAPE => return { ocultar(h, true); 0 },
                VK_RETURN => return { abrir_elegida(h); 0 },
                VK_DOWN => mover(1, true),
                VK_UP => mover(-1, true),
                VK_TAB => mover(if pulsada(VK_SHIFT) { -1 } else { 1 }, true),
                VK_NEXT => mover(FILAS as isize, false),
                VK_PRIOR => mover(-(FILAS as isize), false),
                _ => return 0,
            }
            redibujar(h);
        }
        WM_CHAR => {
            let cambio = ESTADO.with_borrow_mut(|s| {
                match char::from_u32(w as u32) {
                    Some('\u{8}') => drop(s.texto.pop()),
                    Some('\u{7f}') => s.texto.clear(), // Ctrl + Retroceso
                    Some(c) if !c.is_control() && s.texto.chars().count() < 80 => s.texto.push(c),
                    _ => return false,
                }
                s.filtrar();
                true
            });
            if cambio {
                redibujar(h);
            }
        }
        WM_MOUSEMOVE => {
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            let cambio = ESTADO.with_borrow_mut(|s| {
                let Some(v) = &mut s.vista else { return false };
                if std::mem::replace(&mut v.raton, (p.x, p.y)) == (p.x, p.y) {
                    return false; // la ventana apareció bajo un ratón quieto
                }
                match s.fila_en(mx, my) {
                    Some(f) if f != s.sel => { s.sel = f; true }
                    _ => false,
                }
            });
            if cambio {
                redibujar(h);
            }
        }
        WM_LBUTTONUP => {
            let toca = ESTADO.with_borrow_mut(|s| s.fila_en(mx, my).map(|f| s.sel = f).is_some());
            if toca {
                abrir_elegida(h);
            }
        }
        WM_MOUSEWHEEL => {
            let pasos = if (w >> 16) as i16 > 0 { -1 } else { 1 };
            ESTADO.with_borrow_mut(|s| s.mover(pasos, false));
            redibujar(h);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, msg, w, l),
    }
    0
}

/// Lee la lista y añade la opción de cerrar Atajo.
fn cargar(s: &mut Estado) {
    s.apps.clear();
    s.cargar();
    s.apps.push(App::propia("Salir de Atajo", SALIR));
    s.filtrar();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--indexar") => std::process::exit(indice::indexar(args.get(1).is_some_and(|a| a == "nombres")).is_err() as i32),
        Some("--abrir") => {
            let bien = args.get(1).is_some_and(|id| unsafe { abrir(id) });
            std::process::exit(!bien as i32)
        }
        Some("--medir") => MEDIR.store(true, Relaxed),
        Some("--demo") => {
            MEDIR.store(true, Relaxed);
            DEMO.store(true, Relaxed);
        }
        _ => {}
    }
    unsafe {
        let demo = DEMO.load(Relaxed);
        let clase = wide(if demo { "VisoxKit.Atajo.Demo" } else { "VisoxKit.Atajo" });
        let abierta = FindWindowW(clase.as_ptr(), null());
        if args.iter().any(|a| a == "--salir") {
            if !abierta.is_null() {
                PostMessageW(abierta, WM_CLOSE, 0, 0);
            }
            return;
        }
        if !abierta.is_null() {
            return; // ya está en marcha
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let inst = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: inst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: clase.as_ptr(),
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED, clase.as_ptr(), wide("Atajo").as_ptr(), WS_POPUP,
            0, 0, 1, 1, null_mut(), null_mut(), inst, null(),
        );
        if h.is_null() {
            std::process::exit(1);
        }
        SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
        if !demo && RegisterHotKey(h, 1, MOD_WIN | MOD_NOREPEAT, VK_MASK as u32) == 0 {
            std::process::exit(3);
        }
        let g = if demo { null_mut() } else { SetWindowsHookExW(WH_KEYBOARD_LL, Some(gancho), inst, 0) };
        if g.is_null() && !demo {
            std::process::exit(2);
        }
        ESTADO.with_borrow_mut(|s| {
            s.uso = Uso::leer();
            cargar(s);
        });
        // Al iniciar sesión hay mucho cargando: la lista guardada sirve y se actualiza más tarde.
        let espera = if args.iter().any(|a| a == "--inicio") { 60 } else { 0 };
        reindexar(h, Duration::from_secs(espera));
        if demo {
            mostrar(h, ahora());
        }
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        UnhookWindowsHookEx(g);
    }
}
