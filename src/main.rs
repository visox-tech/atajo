//! Atajo: Win + Espacio (o la combinación que elijas), unas letras y Enter para abrir una aplicación, un archivo o un proyecto local, hacer una cuenta o dar una orden al equipo.
#![windows_subsystem = "windows"]

mod archivos;
mod buscar;
mod cristal;
mod cuentas;
mod indice;
mod kit;
mod ordenes;
mod proyectos;
mod tecla;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicIsize, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::Performance::*;
use windows_sys::Win32::System::Shutdown::LockWorkStation;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use archivos::{Archivo, Lista};
use cristal::{Caja, Imagen};
use cuentas::Calculo;
use indice::{App, Uso};
use ordenes::{Fase, BLOQUEAR, CAMBIAR, PAPELERA, SALIR, SUSPENDER};
use proyectos::{Motor, Proyecto};
use tecla::Tecla;

// Medidas a 96 ppp.
const ANCHO: f32 = 440.0;
const CAMPO: f32 = 46.0;
const FILA: f32 = 38.0;
const PIE: f32 = 7.0;
const FILAS: usize = 6;
const MARGEN: f32 = 28.0; // sitio para la sombra
const RADIO: f32 = 20.0;
const ICONO: f32 = 22.0;
const LETRA: &str = "Segoe UI Variable Text";

const TEXTO: u32 = 0xF3F0FA;
const SUAVE: u32 = 0xD9D3E6;
const MORADO: u32 = 0x9B6CF0;
const VERDE: u32 = 0x86EFBC;
const AMBAR: u32 = 0xF7C978;
const ROSA: u32 = 0xFFC4C7;
const APAGADO: u32 = 0x5B5568;
/// Fondo del mosaico de cada proyecto, los mismos de Enchufe.
const MOSAICOS: [u32; 8] = [0x7C4DDB, 0x2563C9, 0x0B7A75, 0xB4325F, 0xA84B12, 0x4B5BD6, 0x2F7D32, 0x9A3BB0];

const WM_INDICE: u32 = WM_APP + 1;
const WM_FONDO: u32 = WM_APP + 2;
const WM_VOLCAR: u32 = WM_APP + 3; // solo con --medir
const WM_MOSTRAR: u32 = WM_APP + 4;
const WM_ARCHIVOS: u32 = WM_APP + 5;
const WM_ELEGIDA: u32 = WM_APP + 6;
const WM_ORDEN: u32 = WM_APP + 7;
/// Archivos que se muestran como mucho: con más, conviene escribir otra letra.
const ARCHIVOS: usize = 30;
/// Pausa entre fotos del fondo: con movimiento y cuando lleva un segundo quieto.
const CUADRO: [Duration; 2] = [Duration::from_millis(33), Duration::from_millis(66)];
const REINDEXAR_CADA: Duration = Duration::from_secs(600);

/// Tecla sin uso. El gancho cambia Win + Espacio por Win + esta tecla, que sí está registrada
/// como atajo: Windows le da el foco a quien recibe WM_HOTKEY y no abre el menú Inicio.
const VK_MASK: u16 = 0xE8;
/// Otra sin uso ni registro: solo evita que soltar Win abra el menú Inicio mientras eliges combinación.
const VK_VACIA: u16 = 0x97;

static ANTERIOR: AtomicIsize = AtomicIsize::new(0);
static T0: AtomicI64 = AtomicI64::new(0);
/// Tecla que el gancho se quedó y todavía no se suelta.
static TRAGADA: AtomicUsize = AtomicUsize::new(0);
/// Mientras eliges combinación, el gancho recoge las teclas en vez de dejar que Windows actúe.
static ELIGIENDO: AtomicBool = AtomicBool::new(false);
/// Modificadores de la que estás pulsando, más `HAY`.
static PULSADA: AtomicUsize = AtomicUsize::new(0);
const HAY: usize = 1 << 16;
static VENTANA: AtomicIsize = AtomicIsize::new(0);
static GANCHO: AtomicIsize = AtomicIsize::new(0);
static MEDIR: AtomicBool = AtomicBool::new(false);
/// Con --demo: datos de ejemplo, al doble de tamaño y sin teclas globales. Para capturas y pruebas.
static DEMO: AtomicBool = AtomicBool::new(false);
static INDEXANDO: AtomicBool = AtomicBool::new(false);
static LEYENDO: AtomicBool = AtomicBool::new(false);
static LEIDOS: Mutex<Option<Lista>> = Mutex::new(None);
/// Cómo terminó de contar o de vaciar la papelera.
static FASE: Mutex<Option<Fase>> = Mutex::new(None);
/// Cambia al abrir y al cerrar: el hilo que sigue el fondo termina cuando ya no es el suyo.
static APERTURA: AtomicUsize = AtomicUsize::new(0);
static FILAS_VISTAS: AtomicUsize = AtomicUsize::new(FILAS);
static FONDO: Mutex<Option<Fondo>> = Mutex::new(None);

static CUADROS: AtomicUsize = AtomicUsize::new(0);
static CUADROS_US: AtomicI64 = AtomicI64::new(0);

thread_local!(static ESTADO: RefCell<Estado> = RefCell::new(Estado::default()));
// Combinación en uso y con qué número está registrada.
thread_local!(static EN_USO: Cell<Option<(Tecla, i32)>> = const { Cell::new(None) });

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
    /// Campo, filas, puertos, letra del mosaico y dibujos.
    fuentes: [HFONT; 5],
    iconos: HashMap<usize, Option<Vec<u32>>>,
    /// Los de cada tipo de archivo.
    tipos: HashMap<usize, Vec<u32>>,
    raton: (i32, i32),
}

impl Drop for Vista {
    fn drop(&mut self) {
        self.fuentes.iter().for_each(|f| unsafe {
            DeleteObject(*f);
        });
    }
}

/// Una fila: su lugar en la lista de aplicaciones o en la de proyectos.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Visto {
    App(usize),
    Proyecto(usize),
    Archivo(usize),
    /// Abrir una terminal en esa carpeta de la lista de archivos.
    Terminal(usize),
    Calculo,
    /// Docker está apagado y Enchufe puede encenderlo.
    Docker,
}

/// La barra mientras se cambia la combinación.
#[derive(Clone, Debug, PartialEq)]
enum Cambio {
    /// Con el motivo si la anterior no sirvió.
    Eligiendo(String),
    /// Con el aviso si no se pudo guardar.
    Listo(String),
}

#[derive(Default)]
struct Estado {
    tecla: Tecla,
    /// Otra aplicación tiene la combinación: Atajo solo se abre desde el menú Inicio.
    sin_tecla: bool,
    cambio: Option<Cambio>,
    /// Orden que espera confirmación o está en marcha, y cómo va.
    orden: Option<(&'static str, Fase)>,
    apps: Vec<App>,
    /// Los últimos que contó Enchufe. Quedan de una apertura a otra para no esperar.
    proyectos: Vec<Proyecto>,
    enchufe: bool,
    motor: Motor,
    /// Por qué no se pudo encender Docker.
    nota: String,
    tecleado: Option<Instant>,
    calculo: Option<Calculo>,
    /// Solo mientras la barra está abierta y ya se escribió algo.
    archivos: Option<Lista>,
    uso: Uso,
    texto: String,
    vistos: Vec<Visto>,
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

    /// Las acciones de Atajo van al final de la lista de aplicaciones.
    fn poner_propias(&mut self) {
        self.apps.retain(|a| ordenes::dibujo(&a.id).is_none());
        for (id, nombre, clave, _) in ordenes::PROPIAS {
            let nombre = if id == CAMBIAR { format!("{nombre} · {}", self.tecla) } else { nombre.into() };
            let mut a = App::propia(&nombre, id);
            (a.clave, a.relleno) = (clave.into(), id == SALIR);
            self.apps.push(a);
        }
    }

    fn filtrar(&mut self) {
        if self.cambio.is_some() {
            self.vistos.clear();
            (self.sel, self.desde, self.calculo) = (0, 0, None);
            return;
        }
        let b = buscar::normalizar(&self.texto);
        let vacio = b.trim().is_empty();
        self.calculo = cuentas::calcular(&self.texto);
        let mut claro = self.calculo.is_some(); // algo coincide de verdad, no solo por letras sueltas
        let mut v: Vec<(i32, (u32, u64), usize, Visto)> = self
            .apps
            .iter()
            .enumerate()
            .filter(|(_, a)| !(vacio && (a.relleno || ordenes::dibujo(&a.id).is_some())))
            .filter_map(|(i, a)| {
                let uso = self.uso.veces(&a.id);
                let p = buscar::puntos(&a.clave, &b)?;
                claro |= p >= 300;
                let extra = if vacio { 0 } else { (uso.0.min(20) * 3) as i32 - if a.relleno { 450 } else { 0 } };
                Some((p + extra, uso, self.proyectos.len() + i, Visto::App(i)))
            })
            .collect();
        // Los proyectos solo salen al escribir.
        v.extend(self.proyectos.iter().enumerate().filter_map(|(i, p)| {
            let uso = self.uso.veces(&p.uso());
            let puntos = p.puntos(&b)?;
            claro = true;
            Some((puntos + (uso.0.min(20) * 3) as i32, uso, i, Visto::Proyecto(i)))
        }));
        // Docker sale si lo buscas o, al final, si nada coincide: puede ser un proyecto que solo él conoce.
        let mut al_final = false;
        if !vacio && matches!(self.motor, Motor::Encendible | Motor::Encendiendo) {
            let p = buscar::puntos("encender docker", &b).filter(|p| *p >= 300);
            if let Some(p) = p {
                v.push((p, (0, 0), 0, Visto::Docker));
            } else {
                al_final = !claro && b.trim().chars().count() > 2;
            }
        }
        if let (Some(l), true) = (&self.archivos, b.trim().chars().count() > 2) {
            let b = b.trim();
            let mut f: Vec<_> = l
                .todos
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let p = a.puntos(b)?;
                    let uso = self.uso.veces(&a.uso());
                    Some((p + (uso.0.min(20) * 3) as i32, uso, usize::MAX / 2 + i, Visto::Archivo(i)))
                })
                .collect();
            f.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then(a.2.cmp(&b.2)));
            v.extend(f.into_iter().take(ARCHIVOS));
        }
        if let (Some(l), Some(q)) = (&self.archivos, ordenes::carpeta_para_terminal(&b)) {
            let mut f: Vec<_> = l
                .todos
                .iter()
                .enumerate()
                .filter(|(_, a)| a.carpeta)
                .filter_map(|(i, a)| {
                    let uso = self.uso.veces(&format!("terminal:{}", a.ruta));
                    let p = a.puntos(q)? + if a.codigo { 500 } else { 350 } + (uso.0.min(20) * 3) as i32;
                    Some((p, uso, i, Visto::Terminal(i)))
                })
                .collect();
            f.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then(a.2.cmp(&b.2)));
            al_final &= f.is_empty();
            v.extend(f.into_iter().take(ARCHIVOS));
        }
        if self.calculo.is_some() {
            v.push((i32::MAX, (0, 0), 0, Visto::Calculo));
        }
        // Las dos listas ya vienen ordenadas: su orden solo decide el empate.
        v.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then(a.2.cmp(&b.2)));
        self.vistos = v.into_iter().map(|x| x.3).collect();
        if al_final {
            // A la vista aunque haya muchos archivos: el proyecto puede llamarse como una carpeta.
            self.vistos.insert(self.vistos.len().min(FILAS - 1), Visto::Docker);
        }
        self.sel = 0;
        self.desde = 0;
    }

    /// Recibe los proyectos sin cambiar lo que está elegido: podrías estar a punto de pulsar Enter.
    fn recibir(&mut self, nuevos: Vec<Proyecto>) {
        let (antes, desde) = (self.vistos.get(self.sel).copied(), self.desde);
        let viejos = std::mem::replace(&mut self.proyectos, nuevos);
        self.filtrar();
        let igual = |f: &dyn Fn(&Proyecto) -> bool| self.vistos.iter().position(|v| matches!(v, Visto::Proyecto(j) if f(&self.proyectos[*j])));
        let lugar = match antes {
            // Al encender un proyecto su fila se convierte en las de sus servicios.
            Some(Visto::Proyecto(i)) => igual(&|p| p.fila() == viejos[i].fila()).or_else(|| igual(&|p| p.proyecto == viejos[i].proyecto)),
            Some(v) => self.vistos.iter().position(|x| *x == v),
            None => None,
        };
        if let Some(i) = lugar {
            self.sel = i;
            self.desde = desde.min(i).max((i + 1).saturating_sub(FILAS)).min(self.vistos.len().saturating_sub(FILAS));
        }
    }

    fn proyecto(&self) -> Option<&Proyecto> {
        match self.vistos.get(self.sel)? {
            Visto::Proyecto(i) => self.proyectos.get(*i),
            _ => None,
        }
    }

    fn archivo(&self) -> Option<&Archivo> {
        match self.vistos.get(self.sel)? {
            Visto::Archivo(i) => self.archivos.as_ref()?.todos.get(*i),
            _ => None,
        }
    }

    /// Llegó la lista de archivos, justo después de la primera letra. Si ya bajaste a otra fila, se queda.
    fn sumar_archivos(&mut self, l: Lista) {
        let antes = self.vistos.get(self.sel).copied().filter(|_| self.sel > 0);
        self.archivos = Some(l);
        self.filtrar();
        if let Some(i) = antes.and_then(|a| self.vistos.iter().position(|x| *x == a)) {
            self.mover(i as isize, false);
        }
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
        self.orden = None;
    }

    /// Fila bajo el ratón y si está sobre la flecha de acciones.
    fn fila_en(&self, x: i32, y: i32) -> Option<(usize, bool)> {
        let v = self.vista.as_ref()?;
        let (x, y) = (x as f32 / v.esc - MARGEN, y as f32 / v.esc - MARGEN - CAMPO);
        if !(0.0..ANCHO).contains(&x) || y < 0.0 {
            return None;
        }
        let f = (y / FILA) as usize;
        (f < FILAS && self.desde + f < self.vistos.len()).then_some((self.desde + f, x > ANCHO - 38.0))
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
        let combinacion = match self.cambio {
            Some(Cambio::Eligiendo(_)) => "Pulsa la nueva combinación".into(),
            Some(Cambio::Listo(_)) => format!("Listo: {}", self.tecla),
            None => format!("{} está ocupado. Escribe «teclas»", self.tecla),
        };
        let (t, c) = match (self.texto.is_empty(), self.enchufe) {
            _ if self.cambio.is_some() => (combinacion.as_str(), TEXTO),
            (false, _) => (self.texto.as_str(), TEXTO),
            _ if self.sin_tecla => (combinacion.as_str(), AMBAR),
            (_, true) => ("Buscar aplicaciones, archivos y proyectos", SUAVE),
            _ => ("Buscar aplicaciones y archivos", SUAVE),
        };
        let ancho = escribir(&mut v.lienzo, &mut v.trazo, v.fuentes[0], t, caja, c, DT_LEFT);
        let xc = if self.texto.is_empty() { xt - 3.0 * e } else { xt + ancho + 1.5 * e };
        cristal::relleno(v.lienzo.px(), w, Caja { x: xc, y: medio - 9.0 * e, w: 1.6 * e, h: 18.0 * e, r: 0.8 * e }, 0xC9AEFF, 1.0);
        let linea = Caja { x: panel.x + 14.0 * e, y: (panel.y + CAMPO * e - 1.0).round(), w: panel.w - 28.0 * e, h: 1.0, r: 0.0 };
        cristal::relleno(v.lienzo.px(), w, linea, 0xFFFFFF, 0.10);

        let y_fila = |f: usize| panel.y + (CAMPO + f as f32 * FILA) * e;
        if self.vistos.is_empty() {
            let t = match self.apps.len() {
                _ if self.cambio.is_some() => match self.cambio.as_ref() {
                    Some(Cambio::Eligiendo(e)) if e.is_empty() => "Por ejemplo, Ctrl + Espacio. Esc cancela",
                    Some(Cambio::Listo(e)) if e.is_empty() => "Abre y cierra Atajo desde ahora",
                    Some(Cambio::Eligiendo(e) | Cambio::Listo(e)) => e,
                    None => "",
                },
                n if n <= ordenes::PROPIAS.len() => "Leyendo tus aplicaciones…",
                _ if self.enchufe && self.motor != Motor::Encendido => "Sin resultados. Docker está apagado",
                _ => "Sin resultados",
            };
            escribir(&mut v.lienzo, &mut v.trazo, v.fuentes[1], t, (xt, y_fila(0) + 3.0 * e, panel.w - 80.0 * e, FILA * e), SUAVE, DT_LEFT);
            return alto;
        }
        for f in 0..filas {
            let n = self.desde + f;
            let Some(&visto) = self.vistos.get(n) else { break };
            let y = y_fila(f) + 3.0 * e;
            if n == self.sel {
                let s = Caja { x: panel.x + 7.0 * e, y: y + 1.0 * e, w: panel.w - 14.0 * e, h: (FILA - 2.0) * e, r: 12.0 * e };
                cristal::relleno(v.lienzo.px(), w, s, MORADO, 0.30);
            }
            let i = match visto {
                Visto::App(i) => i,
                Visto::Proyecto(i) => {
                    fila_proyecto(v, &self.proyectos[i], n == self.sel, x0, y, panel.x + panel.w - 20.0 * e);
                    continue;
                }
                Visto::Archivo(i) => {
                    let Some(l) = &self.archivos else { continue };
                    let a = &l.todos[i];
                    let lado = (ICONO * e).round() as usize;
                    let tipo = l.icono(a).map(|(t, px)| {
                        v.tipos.entry(t).or_insert_with(|| cristal::escalar(px, indice::LADO, lado));
                        t
                    });
                    fila_dato(v, tipo, "", [a.nombre(), &a.lugar(), ""], n == self.sel, x0, y, panel.x + panel.w - 20.0 * e);
                    continue;
                }
                Visto::Terminal(i) => {
                    let Some(l) = &self.archivos else { continue };
                    let a = &l.todos[i];
                    fila_dato(v, None, ordenes::TERMINAL, [a.nombre(), &a.lugar(), "Abrir terminal"], false, x0, y, panel.x + panel.w - 20.0 * e);
                    continue;
                }
                Visto::Calculo => {
                    let t = self.calculo.as_ref().map_or("", |c| &c.texto);
                    fila_dato(v, None, "=", [t, "", "Enter copia"], false, x0, y, panel.x + panel.w - 20.0 * e);
                    continue;
                }
                Visto::Docker => {
                    let p = proyectos::docker(self.motor, &self.nota);
                    fila_proyecto(v, &p, n == self.sel, x0, y, panel.x + panel.w - 20.0 * e);
                    continue;
                }
            };
            let lado = (ICONO * e).round() as usize;
            let app = &self.apps[i];
            if let Some(d) = ordenes::dibujo(&app.id) {
                let fase = self.orden.as_ref().filter(|o| o.0 == app.id).map(|o| &o.1);
                fila_dato(v, None, d, ordenes::textos(&app.id, &app.nombre, fase), false, x0, y, panel.x + panel.w - 20.0 * e);
                continue;
            }
            if let Some(ic) = v.iconos.entry(i).or_insert_with(|| indice::icono(app, lado)) {
                let (ix, iy) = (x0 as usize, (y + (FILA * e - lado as f32) / 2.0) as usize);
                cristal::pegar(v.lienzo.px(), w, ic, lado, ix, iy);
            }
            let caja = (xt, y, panel.x + panel.w - 20.0 * e - xt, FILA * e);
            escribir(&mut v.lienzo, &mut v.trazo, v.fuentes[1], &app.nombre, caja, TEXTO, DT_LEFT);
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

/// Fila de un proyecto: mosaico con su inicial, servicio y estado, como en Enchufe.
unsafe fn fila_proyecto(v: &mut Vista, p: &Proyecto, elegida: bool, x0: f32, y: f32, derecha: f32) {
    let (e, w) = (v.esc, v.lienzo.w);
    let xt = x0 + 32.0 * e;
    let caja = |x: f32, hasta: f32| (x, y, hasta - x, FILA * e);
    let lado = (ICONO * e).round();
    let icono = Caja { x: x0.round(), y: (y + (FILA * e - lado) / 2.0).round(), w: lado, h: lado, r: 7.0 * e };
    let color = MOSAICOS[p.proyecto.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % MOSAICOS.len()];
    let (color, a) = if p.encendido { (color, 0.95) } else { (APAGADO, 0.55) };
    cristal::relleno(v.lienzo.px(), w, icono, color, a);
    let letra = p.proyecto.chars().next().unwrap_or('?').to_string();
    escribir(&mut v.lienzo, &mut v.trazo, v.fuentes[3], &letra, (icono.x, icono.y, lado, lado), 0xFFFFFF, DT_CENTER);
    let ocupado = !p.avance.is_empty();
    if ocupado || p.encendido {
        let c = if ocupado || p.mal { AMBAR } else { VERDE };
        let d = |r: f32| Caja { x: icono.x + lado - 1.5 * e - r, y: icono.y + lado - 1.5 * e - r, w: 2.0 * r, h: 2.0 * r, r };
        cristal::relleno(v.lienzo.px(), w, d(5.0 * e), 0x17131F, 1.0);
        cristal::relleno(v.lienzo.px(), w, d(3.4 * e), c, 1.0);
    }
    let (estado, c) = match p.fallos {
        _ if ocupado => (p.avance.clone(), AMBAR),
        _ if p.encendido => (p.puerto.to_string(), SUAVE),
        0 => ("apagado".into(), SUAVE),
        1 => ("falló".into(), ROSA),
        n => (format!("{n} fallaron"), ROSA),
    };
    let fin = derecha - 8.0 * e;
    let ancho = escribir(&mut v.lienzo, &mut v.trazo, v.fuentes[2], &estado, caja(fin - 120.0 * e, fin), c, DT_RIGHT);
    if elegida && !p.id.is_empty() {
        flecha(v.lienzo.px(), w, derecha + 3.0 * e, y + FILA * e / 2.0, e);
    }
    let tope = fin - ancho - 12.0 * e;
    let a = escribir(&mut v.lienzo, &mut v.trazo, v.fuentes[1], &p.proyecto, caja(xt, tope), TEXTO, DT_LEFT);
    let (detalle, c) = match () {
        _ if !p.nota.is_empty() && !ocupado => (p.nota.clone(), AMBAR),
        _ if !p.ruta.is_empty() => (format!("{} /{}", p.servicio, p.ruta), SUAVE),
        _ if !p.encendido && !ocupado => (format!("Encender {}", p.servicio), SUAVE),
        _ => (p.servicio.clone(), SUAVE),
    };
    escribir(&mut v.lienzo, &mut v.trazo, v.fuentes[1], &detalle, caja(xt + a + 8.0 * e, tope), c, DT_LEFT);
}

/// Fila con el icono de un tipo de archivo o, si no hay, un signo o dibujo en su mosaico. Textos: nombre, detalle y nota.
#[allow(clippy::too_many_arguments)]
unsafe fn fila_dato(v: &mut Vista, tipo: Option<usize>, signo: &str, [nombre, detalle, nota]: [&str; 3], con_flecha: bool, x0: f32, y: f32, derecha: f32) {
    let (e, w) = (v.esc, v.lienzo.w);
    let xt = x0 + 32.0 * e;
    let caja = |x: f32, hasta: f32| (x, y, hasta - x, FILA * e);
    let lado = (ICONO * e).round();
    let (ix, iy) = (x0.round(), (y + (FILA * e - lado) / 2.0).round());
    if let Some(px) = tipo.and_then(|t| v.tipos.get(&t)) {
        cristal::pegar(v.lienzo.px(), w, px, lado as usize, ix as usize, iy as usize);
    } else {
        cristal::relleno(v.lienzo.px(), w, Caja { x: ix, y: iy, w: lado, h: lado, r: 7.0 * e }, MOSAICOS[0], 0.95);
        let fuente = v.fuentes[if signo.starts_with(|c| c >= '\u{E000}') { 4 } else { 3 }];
        escribir(&mut v.lienzo, &mut v.trazo, fuente, signo, (ix, iy, lado, lado), 0xFFFFFF, DT_CENTER);
    }
    let fin = derecha - 8.0 * e;
    let ancho = if nota.is_empty() { 0.0 } else { escribir(&mut v.lienzo, &mut v.trazo, v.fuentes[2], nota, caja(fin - 120.0 * e, fin), SUAVE, DT_RIGHT) };
    if con_flecha {
        flecha(v.lienzo.px(), w, derecha + 3.0 * e, y + FILA * e / 2.0, e);
    }
    let tope = fin - ancho - 12.0 * e;
    // Un nombre largo deja siempre sitio para saber en qué carpeta está.
    let hasta = if detalle.is_empty() { tope } else { tope - 90.0 * e };
    let a = escribir(&mut v.lienzo, &mut v.trazo, v.fuentes[1], nombre, caja(xt, hasta), TEXTO, DT_LEFT);
    if !detalle.is_empty() {
        escribir(&mut v.lienzo, &mut v.trazo, v.fuentes[2], detalle, caja(xt + a + 8.0 * e, tope), SUAVE, DT_LEFT);
    }
}

/// Punta de flecha hacia la derecha: hay más acciones.
fn flecha(px: &mut [u32], w: usize, cx: f32, cy: f32, e: f32) {
    for y in (cy - 8.0 * e) as usize..(cy + 8.0 * e) as usize {
        for x in (cx - 6.0 * e) as usize..(cx + 6.0 * e) as usize {
            // Simétrica en vertical: basta la distancia a un trazo de (-2.2, 4.2) a (2.2, 0).
            let (dx, dy) = (x as f32 + 0.5 - cx + 2.2 * e, (y as f32 + 0.5 - cy).abs() - 4.2 * e);
            let (bx, by) = (4.4 * e, -4.2 * e);
            let t = ((dx * bx + dy * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
            let k = (0.8 * e + 0.5 - ((dx - t * bx).powi(2) + (dy - t * by).powi(2)).sqrt()).clamp(0.0, 1.0);
            if k > 0.0 {
                cristal::sobre(&mut px[y * w + x], SUAVE, (k * 255.0) as u32);
            }
        }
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

/// Escribe una línea centrada en vertical y devuelve su ancho.
/// GDI dibuja blanco sobre negro y eso sirve de máscara.
unsafe fn escribir(
    l: &mut Lienzo, trazo: &mut Lienzo, fuente: HFONT, t: &str, caja: (f32, f32, f32, f32), color: u32, alinear: DRAW_TEXT_FORMAT,
) -> f32 {
    if caja.2 < 1.0 {
        return 0.0;
    }
    let (x, y, w, h) = (caja.0 as usize, caja.1 as usize, (caja.2 as usize).min(trazo.w), (caja.3 as usize).min(trazo.h));
    trazo.px().fill(0);
    let antes = SelectObject(trazo.dc, fuente);
    SetBkMode(trazo.dc, TRANSPARENT as _);
    SetTextColor(trazo.dc, 0xFFFFFF);
    let t = wide(t);
    let mut r = RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 };
    DrawTextW(trazo.dc, t.as_ptr(), -1, &mut r, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | alinear);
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
    let fuente = |alto: f32, peso: u32, cara: &str| {
        CreateFontW(
            -(alto * e).round() as i32, 0, 0, 0, peso as i32, 0, 0, 0, DEFAULT_CHARSET as _, OUT_DEFAULT_PRECIS as _,
            CLIP_DEFAULT_PRECIS as _, ANTIALIASED_QUALITY as _, 0, wide(cara).as_ptr(),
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
        fuentes: [
            fuente(16.5, FW_NORMAL, LETRA), fuente(14.0, FW_NORMAL, LETRA), fuente(13.0, FW_NORMAL, LETRA), fuente(12.5, FW_SEMIBOLD, LETRA),
            fuente(12.0, FW_NORMAL, "Segoe Fluent Icons"),
        ],
        iconos: HashMap::new(),
        tipos: HashMap::new(),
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
    let tecla = ESTADO.with_borrow(|s| s.sin_tecla.then_some(s.tecla));
    let sigue_ocupada = tecla.is_some_and(|t| usar(h, t).is_err());
    let foto = micros(ahora() - t0);
    let hay_enchufe = !enchufe().is_null();
    let viejo = ESTADO.with_borrow_mut(|s| {
        s.vista = Some(vista);
        s.texto.clear();
        s.cambio = None;
        s.orden = None;
        s.sin_tecla = sigue_ocupada;
        if !hay_enchufe {
            s.enchufe = false; // se sabe que entiende estos mensajes cuando contesta
            s.proyectos.clear();
            s.motor = Motor::Encendido; // sin Enchufe no hay a quién pedírselo
        }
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
    pedir_proyectos(h);
}

/// Ventana de Enchufe, si está encendido.
fn enchufe() -> HWND {
    let clase = wide(if DEMO.load(Relaxed) { "VisoxKit.Enchufe.Demo" } else { "VisoxKit.Enchufe" });
    unsafe { FindWindowW(clase.as_ptr(), null()) }
}

/// Pide los proyectos sin esperar: Enchufe contesta con otro mensaje cuando Docker responde.
fn pedir_proyectos(h: HWND) {
    let h = h as isize;
    std::thread::spawn(move || unsafe {
        let e = enchufe();
        if !e.is_null() {
            kit::enviar(e, h as HWND, kit::PEDIR_LISTA, "");
        }
    });
}

/// Lee la lista de archivos sin detener la escritura.
fn leer_archivos(h: HWND) {
    if LEYENDO.swap(true, Relaxed) {
        return;
    }
    let h = h as isize;
    std::thread::spawn(move || {
        let l = archivos::leer().unwrap_or_default();
        if let Ok(mut d) = LEIDOS.lock() {
            *d = Some(l);
        }
        LEYENDO.store(false, Relaxed);
        unsafe { PostMessageW(h as HWND, WM_ARCHIVOS, 0, 0) };
    });
}

/// Muestra el archivo elegido en su carpeta.
unsafe fn ver_en_carpeta(h: HWND, ruta: &str) {
    AllowSetForegroundWindow(ASFW_ANY);
    let explorador = std::env::var_os("WINDIR").map(|w| Path::new(&w).join("explorer.exe")).unwrap_or_else(|| "explorer.exe".into());
    let _ = Command::new(explorador).raw_arg(format!("/select,\"{ruta}\"")).spawn(); // un nombre no puede llevar comillas
    ocultar(h, false);
}

unsafe fn copiar(h: HWND, t: &str) {
    const TEXTO_UNICODE: u32 = 13;
    let t = wide(t);
    if OpenClipboard(h) == 0 {
        return;
    }
    EmptyClipboard();
    let m = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2);
    let p = if m.is_null() { null_mut() } else { GlobalLock(m) as *mut u16 };
    if !p.is_null() {
        std::ptr::copy_nonoverlapping(t.as_ptr(), p, t.len());
        GlobalUnlock(m);
        if SetClipboardData(TEXTO_UNICODE, m as _).is_null() {
            GlobalFree(m);
        }
    }
    CloseClipboard();
}

/// Abre el panel de Enchufe en las acciones del proyecto elegido, o la carpeta del archivo.
unsafe fn ver_acciones(h: HWND) {
    if let Some(ruta) = ESTADO.with_borrow(|s| s.archivo().map(|a| a.ruta.clone())) {
        return ver_en_carpeta(h, &ruta);
    }
    let Some(p) = ESTADO.with_borrow(|s| s.proyecto().cloned()) else { return };
    let e = enchufe();
    let mut pid = 0;
    GetWindowThreadProcessId(e, &mut pid);
    AllowSetForegroundWindow(pid);
    // Esta barra se cierra sola cuando Enchufe toma el foco.
    if e.is_null() || !kit::enviar(e, h, kit::MOSTRAR, &format!("{}\t{}\t{}", p.id, p.ruta, ANTERIOR.load(Relaxed))) {
        pedir_proyectos(h);
    }
}

unsafe fn elegir_proyecto(h: HWND, p: &Proyecto) {
    if let Some(enlace) = p.enlace() {
        ESTADO.with_borrow_mut(|s| s.uso.sumar(&p.uso()));
        AllowSetForegroundWindow(ASFW_ANY); // para que el navegador salga delante
        let _ = hijo(&["--abrir", &enlace]);
        ocultar(h, false);
    } else if !p.avance.is_empty() {
        // Ya se está encendiendo.
    } else if p.encendido {
        ver_acciones(h);
    } else if DEMO.load(Relaxed) || !ensayo("encender proyecto") {
        let e = enchufe();
        if e.is_null() || !kit::enviar(e, h, kit::ENCENDER, &p.id) {
            pedir_proyectos(h); // la lista era vieja
        }
    }
}

/// Con --medir no se toca el equipo ni tus proyectos: solo se anota lo que se habría hecho.
fn ensayo(que: &str) -> bool {
    let es = MEDIR.load(Relaxed);
    if es {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(indice::carpeta().join("ordenes.log")) {
            let _ = writeln!(f, "{que}");
        }
    }
    es
}

/// Hace algo lento en otro hilo y deja en la fila cómo terminó.
fn avanzar(h: HWND, hacer: impl FnOnce() -> Fase + Send + 'static) {
    let h = h as isize;
    std::thread::spawn(move || {
        let r = hacer();
        if let Ok(mut f) = FASE.lock() {
            *f = Some(r);
        }
        unsafe { PostMessageW(h as HWND, WM_ORDEN, 0, 0) };
    });
}

/// Suspender y vaciar la papelera preguntan antes: la primera vez que se elige la fila, se convierte en la pregunta.
unsafe fn ordenar(h: HWND, id: &'static str) {
    let fase = ESTADO.with_borrow(|s| s.orden.as_ref().filter(|o| o.0 == id).map(|o| o.1.clone()));
    let nueva = match (id, fase) {
        (SUSPENDER, None) => Fase::Pregunta(Instant::now(), String::new()),
        (PAPELERA, None) => {
            avanzar(h, || {
                // En un proceso aparte: la papelera carga bibliotecas que se quedarían en la barra.
                let contar = || {
                    let s = Command::new(std::env::current_exe().ok()?).arg("--papelera").output().ok()?;
                    let t = String::from_utf8(s.stdout).ok()?;
                    let (n, b) = t.trim().split_once(' ')?;
                    Some((n.parse().ok()?, b.parse().ok()?))
                };
                match if MEDIR.load(Relaxed) { Some((37, 1_288_490_188)) } else { contar() } {
                    Some((0, _)) => Fase::Fin("La papelera ya está vacía".into()),
                    Some((n, b)) => Fase::Pregunta(Instant::now(), ordenes::contenido(n, b)),
                    None => Fase::Fin("No se pudo leer la papelera".into()),
                }
            });
            Fase::Contando
        }
        (_, Some(f)) if f.confirmable() => {
            if id == SUSPENDER {
                ocultar(h, true);
                if !ensayo(if ordenes::suspension_moderna() { "suspender moderna" } else { "suspender" }) {
                    let h = h as isize;
                    std::thread::spawn(move || unsafe { ordenes::suspender(h as HWND) });
                }
                return;
            }
            avanzar(h, || {
                let bien = ensayo("vaciar") || hijo(&["--vaciar"]).and_then(|mut c| c.wait()).is_ok_and(|s| s.success());
                Fase::Fin(if bien { "Papelera vacía" } else { "No se pudo vaciar la papelera" }.into())
            });
            Fase::Haciendo
        }
        _ => return, // muy pronto para confirmar, o ya está en marcha
    };
    ESTADO.with_borrow_mut(|s| s.orden = Some((id, nueva)));
    redibujar(h);
}

/// Pide a Enchufe que encienda Docker. La barra queda abierta: los proyectos salen aquí mismo.
unsafe fn encender_docker(h: HWND) {
    // Quien escribe un nombre y pulsa Enter de corrido no llegó a leer que la única fila era Docker.
    let leida = ESTADO.with_borrow(|s| s.motor == Motor::Encendible && s.tecleado.is_none_or(|t| t.elapsed() > Duration::from_millis(400)));
    if !leida || (!DEMO.load(Relaxed) && ensayo("docker")) {
        return;
    }
    let e = enchufe();
    if e.is_null() || !kit::enviar(e, h, kit::ENCENDER_DOCKER, "") {
        pedir_proyectos(h);
    }
}

unsafe fn ocultar(h: HWND, devolver_foco: bool) {
    if IsWindowVisible(h) == 0 {
        return;
    }
    APERTURA.fetch_add(1, Relaxed);
    ELIGIENDO.store(false, Relaxed);
    ajustar_gancho();
    let antes = ANTERIOR.swap(0, Relaxed) as HWND;
    if devolver_foco && IsWindow(antes) != 0 {
        SetForegroundWindow(antes);
    }
    ShowWindow(h, SW_HIDE);
    ESTADO.with(|s| {
        if let Ok(mut s) = s.try_borrow_mut() {
            s.vista = None;
            s.archivos = None;
            s.cambio = None;
            s.orden = None;
            s.vistos.clear();
        }
    });
}

fn hijo(args: &[&str]) -> std::io::Result<std::process::Child> {
    let mut c = Command::new(std::env::current_exe()?);
    // Prioridad baja al leer las aplicaciones y mínima al recorrer los archivos.
    c.args(args).creation_flags(match args[0] {
        "--indexar" => 0x4000,
        "--archivos" => 0x40,
        _ => 0,
    });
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
        let _ = hijo(&["--archivos"]).and_then(|mut c| c.wait());
        INDEXANDO.store(false, Relaxed);
    });
}

unsafe fn abrir_elegida(h: HWND) {
    if ESTADO.with_borrow(|s| s.vistos.get(s.sel) == Some(&Visto::Docker)) {
        return encender_docker(h);
    }
    if let Some(p) = ESTADO.with_borrow(|s| s.proyecto().cloned()) {
        return elegir_proyecto(h, &p);
    }
    if let Some(c) = ESTADO.with_borrow(|s| s.calculo.clone().filter(|_| s.vistos.get(s.sel) == Some(&Visto::Calculo))) {
        copiar(h, &c.copia);
        return ocultar(h, true);
    }
    if let Some((ruta, uso)) = ESTADO.with_borrow(|s| s.archivo().map(|a| (a.ruta.clone(), a.uso()))) {
        if !Path::new(&ruta).exists() {
            // Se movió o se borró desde la última lista.
            ESTADO.with_borrow_mut(|s| {
                if let Some(l) = &mut s.archivos {
                    l.todos.retain(|a| a.ruta != ruta);
                }
                s.filtrar();
            });
            return redibujar(h);
        }
        ESTADO.with_borrow_mut(|s| s.uso.sumar(&uso));
        AllowSetForegroundWindow(ASFW_ANY);
        let _ = hijo(&["--abrir", &uso]);
        return ocultar(h, false);
    }
    let carpeta = ESTADO.with_borrow(|s| match s.vistos.get(s.sel)? {
        Visto::Terminal(i) => Some(s.archivos.as_ref()?.todos.get(*i)?.ruta.clone()),
        _ => None,
    });
    if let Some(ruta) = carpeta {
        if ordenes::es_carpeta(&ruta) {
            ESTADO.with_borrow_mut(|s| s.uso.sumar(&format!("terminal:{ruta}")));
            AllowSetForegroundWindow(ASFW_ANY);
            let _ = ordenes::terminal(&ruta);
            return ocultar(h, false);
        }
        ESTADO.with_borrow_mut(|s| {
            if let Some(l) = &mut s.archivos {
                l.todos.retain(|a| a.ruta != ruta);
            }
            s.filtrar();
        });
        return redibujar(h);
    }
    let id = ESTADO.with_borrow_mut(|s| {
        let &Visto::App(i) = s.vistos.get(s.sel)? else { return None };
        let id = s.apps[i].id.clone();
        if ordenes::dibujo(&id).is_none() {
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
        Some(CAMBIAR) => elegir_tecla(h),
        Some(SUSPENDER) => ordenar(h, SUSPENDER),
        Some(PAPELERA) => ordenar(h, PAPELERA),
        Some(BLOQUEAR) => {
            ocultar(h, true);
            if !ensayo("bloquear") {
                LockWorkStation();
            }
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
    let destino = wide(&match id.strip_prefix("archivo:") {
        Some(ruta) => ruta.to_owned(),
        None if id.contains("://") => id.to_owned(),
        None => format!("shell:AppsFolder\\{id}"),
    });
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

/// Pone el gancho solo si hace falta: para Win + Espacio o mientras eliges otra combinación.
unsafe fn ajustar_gancho() -> bool {
    let hace_falta = !DEMO.load(Relaxed) && (ELIGIENDO.load(Relaxed) || EN_USO.get().is_some_and(|(t, _)| t.con_gancho()));
    let puesto = GANCHO.load(Relaxed);
    if hace_falta && puesto == 0 {
        TRAGADA.store(0, Relaxed);
        let g = SetWindowsHookExW(WH_KEYBOARD_LL, Some(gancho), GetModuleHandleW(null()), 0);
        GANCHO.store(g as isize, Relaxed);
        return !g.is_null();
    } else if !hace_falta && puesto != 0 {
        UnhookWindowsHookEx(puesto as HHOOK);
        GANCHO.store(0, Relaxed);
    }
    true
}

/// Registra la combinación y suelta la anterior. Si está ocupada, todo queda como estaba.
unsafe fn usar(h: HWND, t: Tecla) -> Result<(), String> {
    let antes = EN_USO.get();
    if antes.is_some_and(|a| a.0 == t) {
        return Ok(());
    }
    let id = 3 - antes.map_or(2, |a| a.1);
    let (mods, vk) = if t.con_gancho() { (MOD_WIN, VK_MASK) } else { (t.mods, t.vk) };
    if RegisterHotKey(h, id, mods | MOD_NOREPEAT, vk as u32) == 0 {
        return Err(format!("{t} ya está en uso. Prueba otra"));
    }
    EN_USO.set(Some((t, id)));
    if !ajustar_gancho() {
        UnregisterHotKey(h, id);
        EN_USO.set(antes);
        return Err(format!("Windows no dejó usar {t}. Prueba otra"));
    }
    if let Some((_, id)) = antes {
        UnregisterHotKey(h, id);
    }
    Ok(())
}

/// La barra pasa a esperar la combinación nueva.
unsafe fn elegir_tecla(h: HWND) {
    ELIGIENDO.store(true, Relaxed);
    let bien = ajustar_gancho();
    ELIGIENDO.store(bien, Relaxed);
    if bien {
        ESTADO.with_borrow_mut(|s| {
            s.texto.clear();
            s.cambio = Some(Cambio::Eligiendo(String::new()));
            s.filtrar();
        });
        redibujar(h);
    }
}

/// Se soltó la combinación nueva: la usa y la guarda, o explica por qué no.
unsafe fn estrenar_tecla(h: HWND, t: Tecla) {
    if !ELIGIENDO.load(Relaxed) {
        return;
    }
    let cambio = match t.revisar().and_then(|_| usar(h, t)) {
        Ok(()) => {
            ELIGIENDO.store(false, Relaxed);
            ajustar_gancho();
            let nota = if t.guardar().is_ok() { "" } else { "No se pudo guardar: vale hasta que apagues Atajo" };
            Cambio::Listo(nota.into())
        }
        Err(e) => Cambio::Eligiendo(e),
    };
    ESTADO.with_borrow_mut(|s| {
        if matches!(cambio, Cambio::Listo(_)) {
            (s.tecla, s.sin_tecla) = (t, false);
            s.poner_propias();
        }
        s.cambio = Some(cambio);
        s.filtrar();
    });
    redibujar(h);
}

/// Deja de esperar la combinación y vuelve a la búsqueda.
unsafe fn dejar_de_elegir(h: HWND) {
    ELIGIENDO.store(false, Relaxed);
    ajustar_gancho();
    ESTADO.with_borrow_mut(|s| {
        s.cambio = None;
        s.filtrar();
    });
    redibujar(h);
}

fn modificadores() -> u32 {
    let m = |vk: &[u16], m| if vk.iter().any(|v| pulsada(*v)) { m } else { 0 };
    m(&[VK_LWIN, VK_RWIN], MOD_WIN) | m(&[VK_CONTROL], MOD_CONTROL) | m(&[VK_MENU], MOD_ALT) | m(&[VK_SHIFT], MOD_SHIFT)
}

unsafe fn enviar(vk: u16) {
    let tecla = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    let pares = [tecla(0), tecla(KEYEVENTF_KEYUP)];
    SendInput(2, pares.as_ptr(), size_of::<INPUT>() as i32);
}

unsafe extern "system" fn gancho(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = &*(l as *const KBDLLHOOKSTRUCT);
        let vk = k.vkCode as u16;
        let baja = w as u32 == WM_KEYDOWN || w as u32 == WM_SYSKEYDOWN;
        let tragada = TRAGADA.load(Relaxed);
        if tragada != 0 && tragada == vk as usize {
            if !baja {
                TRAGADA.store(0, Relaxed);
                let p = PULSADA.swap(0, Relaxed);
                if p & HAY != 0 {
                    PostMessageW(VENTANA.load(Relaxed) as HWND, WM_ELEGIDA, vk as usize, (p & !HAY) as isize);
                }
            }
            return 1; // también las repeticiones mientras se mantiene pulsada
        }
        if baja && tragada == 0 {
            if ELIGIENDO.load(Relaxed) && GetForegroundWindow() as isize == VENTANA.load(Relaxed) {
                // Los modificadores siguen su camino; Esc cancela y Alt + Tab sale.
                let pasa = matches!(vk, VK_SHIFT..=VK_CAPITAL | VK_LSHIFT..=VK_RMENU | VK_LWIN | VK_RWIN | VK_NUMLOCK | VK_ESCAPE | VK_TAB | VK_VACIA);
                if !pasa {
                    if pulsada(vk) {
                        return 1; // el Enter con el que entraste, todavía abajo
                    }
                    let mods = modificadores();
                    PULSADA.store(mods as usize | HAY, Relaxed);
                    TRAGADA.store(vk as usize, Relaxed);
                    if mods & MOD_WIN != 0 {
                        enviar(VK_VACIA);
                    }
                    return 1;
                }
            } else if vk == VK_SPACE && EN_USO.get().is_some_and(|(t, _)| t.con_gancho()) && modificadores() == MOD_WIN {
                T0.store(ahora(), Relaxed);
                TRAGADA.store(vk as usize, Relaxed);
                enviar(VK_MASK);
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
                let con_gancho = EN_USO.get().is_some_and(|(t, _)| t.con_gancho());
                mostrar(h, if con_gancho { T0.load(Relaxed) } else { ahora() })
            }
        }
        WM_ELEGIDA => estrenar_tecla(h, Tecla { mods: l as u32, vk: w as u16 }),
        // Al abrir con Alt, soltarla aquí activaría un menú que no existe. Alt + F4 cierra la barra, no Atajo.
        WM_SYSKEYDOWN | WM_SYSKEYUP | WM_SYSCHAR => {
            if msg == WM_SYSKEYDOWN && w as u16 == VK_F4 {
                ocultar(h, true);
            }
        }
        WM_MOSTRAR if IsWindowVisible(h) == 0 => {
            mostrar(h, ahora());
            // Si lo pidió un programa en segundo plano, Windows no cede el foco: visible no respondería a Esc.
            if GetForegroundWindow() != h && !DEMO.load(Relaxed) {
                ocultar(h, false);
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
        WM_ARCHIVOS => {
            let l = LEIDOS.lock().ok().and_then(|mut l| l.take());
            let cambio = ESTADO.with_borrow_mut(|s| match l {
                Some(l) if s.vista.is_some() => {
                    s.sumar_archivos(l);
                    true
                }
                _ => false,
            });
            if cambio {
                redibujar(h);
            }
        }
        WM_ORDEN => {
            let fase = FASE.lock().ok().and_then(|mut f| f.take());
            // Si ya elegiste otra cosa, el resultado no se muestra.
            let cambio = ESTADO.with_borrow_mut(|s| match (&mut s.orden, fase) {
                (Some((PAPELERA, f @ (Fase::Contando | Fase::Haciendo))), Some(nueva)) => {
                    *f = nueva;
                    true
                }
                _ => false,
            });
            if cambio {
                redibujar(h);
            }
        }
        WM_COPYDATA => {
            let Some((kit::LISTA, t)) = kit::recibir(l).filter(|_| w as HWND == enchufe()) else { return 0 };
            let Some((nuevos, motor, nota)) = proyectos::leer(&t) else { return 0 };
            ESTADO.with_borrow_mut(|s| {
                (s.enchufe, s.motor, s.nota) = (true, motor, nota);
                s.recibir(nuevos);
            });
            redibujar(h);
            return 1;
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
            let cambio = ESTADO.with_borrow(|s| s.cambio.clone());
            let mover = |n, vuelta| ESTADO.with_borrow_mut(|s| s.mover(n, vuelta));
            match w as u16 {
                VK_ESCAPE if matches!(cambio, Some(Cambio::Eligiendo(_))) => return { dejar_de_elegir(h); 0 },
                VK_ESCAPE => return { ocultar(h, true); 0 },
                VK_RETURN if l >> 30 & 1 == 1 => return 0, // Enter mantenido no abre lo que acaba de encender
                VK_RETURN if matches!(cambio, Some(Cambio::Listo(_))) => return { ocultar(h, true); 0 },
                VK_RETURN => return { abrir_elegida(h); 0 },
                VK_RIGHT => return { ver_acciones(h); 0 },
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
                match s.cambio {
                    Some(Cambio::Eligiendo(_)) => return false,
                    Some(Cambio::Listo(_)) if w >= 32 => s.cambio = None, // sigue buscando
                    _ => {}
                }
                match char::from_u32(w as u32) {
                    Some('\u{8}') => drop(s.texto.pop()),
                    Some('\u{7f}') => s.texto.clear(), // Ctrl + Retroceso
                    Some(c) if !c.is_control() && s.texto.chars().count() < 80 => s.texto.push(c),
                    _ => return false,
                }
                s.tecleado = Some(Instant::now());
                s.orden = None;
                s.filtrar();
                true
            });
            if cambio {
                redibujar(h);
                if MEDIR.load(Relaxed) {
                    // Las pruebas comprueban aquí que nadie más está escribiendo.
                    ESTADO.with_borrow(|s| SetWindowTextW(h, wide(&s.texto).as_ptr()));
                }
                if ESTADO.with_borrow(|s| s.archivos.is_none()) {
                    leer_archivos(h);
                }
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
                    Some((f, _)) if f != s.sel => { (s.sel, s.orden) = (f, None); true }
                    _ => false,
                }
            });
            if cambio {
                redibujar(h);
            }
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let toca = ESTADO.with_borrow_mut(|s| {
                let (f, en_flecha) = s.fila_en(mx, my)?;
                if std::mem::replace(&mut s.sel, f) != f {
                    s.orden = None;
                }
                Some((s.proyecto().is_some() || s.archivo().is_some()) && (en_flecha || msg == WM_RBUTTONUP))
            });
            match toca {
                Some(true) => ver_acciones(h),
                Some(false) if msg == WM_LBUTTONUP => abrir_elegida(h),
                _ => {}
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

/// Lee la lista y añade las acciones de Atajo.
fn cargar(s: &mut Estado) {
    s.apps.clear();
    s.cargar();
    s.poner_propias();
    s.filtrar();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--indexar") => std::process::exit(indice::indexar(args.get(1).is_some_and(|a| a == "nombres")).is_err() as i32),
        Some("--archivos") => std::process::exit(archivos::indexar(&args[1..]).is_err() as i32),
        Some("--papelera") => {
            if let Some((n, b)) = ordenes::papelera() {
                println!("{n} {b}");
            }
            return;
        }
        Some("--vaciar") => std::process::exit(!ordenes::vaciar() as i32),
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
            // Ya está en marcha: abrirlo otra vez, por ejemplo desde el menú Inicio, muestra la barra.
            let mut pid = 0;
            GetWindowThreadProcessId(abierta, &mut pid);
            AllowSetForegroundWindow(pid);
            PostMessageW(abierta, WM_MOSTRAR, 0, 0);
            return;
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
        VENTANA.store(h as isize, Relaxed);
        let tecla = Tecla::leer();
        // Si otra aplicación la tiene, Atajo sigue: se abre desde el menú Inicio, lo dice y deja elegir otra.
        let ocupada = !demo && usar(h, tecla).is_err();
        ESTADO.with_borrow_mut(|s| {
            (s.tecla, s.sin_tecla) = (tecla, ocupada);
            s.uso = Uso::leer();
            cargar(s);
        });
        // Al iniciar sesión hay mucho cargando: la lista guardada sirve y se actualiza más tarde.
        let espera = if args.iter().any(|a| a == "--inicio") { 60 } else { 0 };
        reindexar(h, Duration::from_secs(espera));
        // Si lo abrió una persona, la barra aparece; al iniciar sesión o al medir, espera la tecla.
        if demo || args.is_empty() {
            PostMessageW(h, WM_MOSTRAR, 0, 0);
        }
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        UnhookWindowsHookEx(GANCHO.load(Relaxed) as HHOOK);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn estado() -> Estado {
        let mut s = Estado { enchufe: true, ..Default::default() };
        s.apps = ["Reloj", "Terminal", "Tiempo"].map(|n| App::propia(n, n)).into();
        s.apps.iter_mut().for_each(|a| a.relleno = false);
        s.proyectos = proyectos::leer(proyectos::pruebas::MUESTRA).unwrap().0;
        s
    }

    fn escribe(s: &mut Estado, t: &str) -> Vec<String> {
        s.texto = t.into();
        s.filtrar();
        let nombre = |v: &Visto| match v {
            Visto::App(i) => s.apps[*i].nombre.clone(),
            Visto::Proyecto(i) => format!("{} {}", s.proyectos[*i].proyecto, s.proyectos[*i].servicio),
            Visto::Docker => "Docker".into(),
            Visto::Archivo(i) => s.archivos.as_ref().unwrap().todos[*i].nombre().into(),
            Visto::Terminal(i) => format!("> {}", s.archivos.as_ref().unwrap().todos[*i].nombre()),
            Visto::Calculo => format!("= {}", s.calculo.as_ref().unwrap().texto),
        };
        s.vistos.iter().map(nombre).collect()
    }

    #[test]
    fn mezcla_aplicaciones_y_proyectos_solo_al_escribir() {
        let mut s = estado();
        assert_eq!(escribe(&mut s, ""), ["Reloj", "Terminal", "Tiempo"]);
        assert_eq!(escribe(&mut s, "tienda")[0], "Tienda Web");
        assert_eq!(escribe(&mut s, "reloj"), ["Reloj"]);
        assert_eq!(escribe(&mut s, "ti")[0], "Tiempo", "a igual coincidencia, primero la aplicación");
    }

    #[test]
    fn ofrece_encender_docker_solo_si_viene_al_caso() {
        let mut s = estado();
        let todos = std::mem::take(&mut s.proyectos);
        assert!(escribe(&mut s, "tienda").is_empty(), "con Docker encendido no se ofrece");
        s.motor = Motor::Encendible;
        assert!(!escribe(&mut s, "").contains(&"Docker".into()));
        assert_eq!(escribe(&mut s, "reloj"), ["Reloj"]);
        assert_eq!(escribe(&mut s, "tienda"), ["Docker"]);
        assert_eq!(escribe(&mut s, "rlj"), ["Reloj", "Docker"], "las letras sueltas van antes, pero no lo tapan");
        assert!(escribe(&mut s, "zz").is_empty(), "todavía es poco texto");
        s.apps.push(App::propia("Docker Desktop", "dd"));
        assert_eq!(escribe(&mut s, "encender"), ["Docker"]);
        assert_eq!(escribe(&mut s, "docker").len(), 2);

        // Al encender, la fila sigue elegida; cuando llegan los proyectos, queda el que buscabas.
        escribe(&mut s, "tienda");
        s.motor = Motor::Encendiendo;
        s.recibir(vec![]);
        assert_eq!(s.vistos, [Visto::Docker]);
        s.motor = Motor::Encendido;
        s.recibir(todos);
        assert_eq!(s.proyecto().unwrap().proyecto, "Tienda");
    }

    #[test]
    fn los_archivos_van_despues_de_lo_que_coincide_de_verdad() {
        let mut s = estado();
        s.archivos = Some(archivos::pruebas::lista(&["C:\\D\\terminal de buses.pdf", "C:\\D\\Tienda", "C:\\D\\Tienda\\logo tienda.png", "C:\\D\\rosa el jardin.txt"]));
        assert_eq!(escribe(&mut s, "terminal"), ["Terminal", "terminal de buses.pdf"]);
        assert_eq!(escribe(&mut s, "te"), ["Terminal"], "con dos letras saldría demasiado");
        assert_eq!(escribe(&mut s, "tienda")[3..], ["Tienda Base de datos", "Tienda", "logo tienda.png"]);
        assert!(!escribe(&mut s, "").contains(&"Tienda".into()));
        s.proyectos.clear();
        s.motor = Motor::Encendible;
        assert_eq!(escribe(&mut s, "tienda"), ["Tienda", "logo tienda.png", "Docker"], "una carpeta con ese nombre no oculta Docker");
        s.archivos = Some(archivos::pruebas::lista(&["C:\\tienda.txt"; 50]));
        let v = escribe(&mut s, "tienda");
        assert_eq!((v.len(), v[FILAS - 1].as_str()), (ARCHIVOS + 1, "Docker"));
    }

    #[test]
    fn al_llegar_los_archivos_respeta_la_fila_elegida() {
        let mut s = estado();
        s.proyectos.clear();
        escribe(&mut s, "ti");
        let n = s.vistos.len();
        assert!(n > 0);
        let elegida = s.vistos[n - 1];
        s.mover(n as isize - 1, false);
        s.sumar_archivos(archivos::pruebas::lista(&["C:\\tira.txt"]));
        assert_eq!(s.vistos[s.sel], elegida);
    }

    #[test]
    fn las_cuentas_van_primero() {
        let mut s = estado();
        s.motor = Motor::Encendible;
        assert_eq!(escribe(&mut s, "15% de 200"), ["= 30"]);
        assert!(escribe(&mut s, "4000").iter().all(|x| !x.starts_with('=')));
        escribe(&mut s, "reloj");
        assert!(s.calculo.is_none());
    }

    #[test]
    fn las_ordenes_salen_solo_al_buscarlas() {
        let mut s = estado();
        s.poner_propias();
        assert_eq!(escribe(&mut s, "").len(), 3);
        assert_eq!(escribe(&mut s, "bloquear")[0], "Bloquear el equipo");
        assert_eq!(escribe(&mut s, "dormir")[0], "Suspender el equipo");
        assert_eq!(escribe(&mut s, "papelera")[0], "Vaciar la papelera");
        assert_eq!(escribe(&mut s, "ti")[0], "Tiempo", "una aplicación va antes");

        // Moverse a otra fila retira la pregunta.
        escribe(&mut s, "equipo");
        s.orden = Some((SUSPENDER, Fase::Pregunta(Instant::now(), String::new())));
        s.mover(1, true);
        assert!(s.orden.is_none());
    }

    #[test]
    fn abre_una_terminal_en_la_carpeta() {
        let mut s = estado();
        let mut l = archivos::pruebas::lista(&["C:\\D\\tienda fotos", "C:\\D\\tienda.pdf", "C:\\P\\tienda-web"]);
        l.todos[2].codigo = true;
        s.archivos = Some(l);
        assert_eq!(escribe(&mut s, "terminal tienda"), ["> tienda-web", "> tienda fotos"], "primero el código, y sin archivos");
        assert_eq!(escribe(&mut s, "terminal")[0], "Terminal");
        assert!(escribe(&mut s, "terminal nada").is_empty());
    }

    #[test]
    fn cambiar_teclas_sale_solo_al_buscarlo() {
        let mut s = estado();
        s.poner_propias();
        s.poner_propias();
        let fila = "Cambiar teclas · Win + Espacio".to_string();
        assert!(!escribe(&mut s, "").contains(&fila));
        for t in ["teclas", "cambiar", "combinación", "atajo"] {
            assert_eq!(escribe(&mut s, t).iter().filter(|x| **x == fila).count(), 1, "{t}");
        }
        assert!(!escribe(&mut s, "").iter().any(|x| x.starts_with("Salir")));
        s.archivos = Some(archivos::pruebas::lista(&["C:\\teclas.txt"; 50]));
        assert_eq!(escribe(&mut s, "teclas")[0], fila, "los archivos no la tapan");

        // Mientras eliges, una lista que llega tarde no cambia la barra.
        s.cambio = Some(Cambio::Eligiendo(String::new()));
        s.recibir(vec![]);
        s.sumar_archivos(archivos::pruebas::lista(&["C:\\teclas.txt"]));
        assert!(s.vistos.is_empty());
    }

    #[test]
    fn la_lista_nueva_no_cambia_lo_elegido() {
        let mut s = estado();
        let todos = std::mem::take(&mut s.proyectos);
        escribe(&mut s, "te");
        assert_eq!(s.vistos[s.sel], Visto::App(1));
        s.recibir(todos);
        assert_eq!(s.vistos[s.sel], Visto::App(1));
        s.recibir(vec![]);
        assert_eq!(s.vistos[s.sel], Visto::App(1));
    }

    #[test]
    fn al_encender_se_pasa_a_sus_servicios() {
        let mut s = estado();
        escribe(&mut s, "reservas");
        assert!(!s.proyecto().unwrap().encendido);
        let mas = "1\t1\ncr:4100\t\tReservas\tWeb\t4100\tew\t\t0\t\t\n";
        s.recibir(proyectos::leer(mas).unwrap().0);
        assert_eq!(s.proyecto().unwrap().enlace().unwrap(), "http://localhost:4100/");
        s.recibir(vec![]);
        assert!(s.proyecto().is_none() && s.sel == 0);
    }
}
