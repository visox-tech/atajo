//! Lista de aplicaciones. La lee del menú Inicio un proceso aparte (`--indexar`) que termina enseguida:
//! así la barra residente no carga las librerías del shell de Windows.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use windows::core::{Interface, HRESULT, PWSTR};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::*;

use crate::{buscar, cristal};

pub const LADO: usize = 48;
const FIRMA: &[u8; 8] = b"ATAJO\0\0\x02";
/// Cada cuánto se vuelven a pedir todos los iconos, por si una aplicación cambió el suyo.
const ICONOS_CADA: u64 = 7 * 24 * 3600;

pub struct App {
    pub nombre: String,
    pub id: String,
    pub clave: String,
    pub relleno: bool,
    icono: u64,
}

impl App {
    /// Acción del propio Atajo, sin entrada en el índice.
    pub fn propia(nombre: &str, id: &str) -> Self {
        App { clave: buscar::normalizar(nombre), nombre: nombre.into(), id: id.into(), relleno: true, icono: 0 }
    }
}

pub fn carpeta() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("VisoxKit").join("Atajo")
}

fn segundos() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn hay_lista() -> bool {
    leer().is_ok_and(|a| !a.is_empty())
}

fn archivo() -> PathBuf {
    carpeta().join("apps.bin")
}

fn numero(f: &mut impl Read) -> io::Result<usize> {
    let mut b = [0; 4];
    f.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b) as usize)
}

fn texto(f: &mut impl Read) -> io::Result<String> {
    let n = numero(f)?;
    if n > 8192 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut b = vec![0; n];
    f.read_exact(&mut b)?;
    String::from_utf8(b).map_err(|_| io::ErrorKind::InvalidData.into())
}

pub fn leer() -> io::Result<Vec<App>> {
    let mut f = io::BufReader::new(File::open(archivo())?);
    let mut firma = [0; 8];
    f.read_exact(&mut firma)?;
    if &firma != FIRMA {
        return Err(io::ErrorKind::InvalidData.into());
    }
    f.read_exact(&mut [0; 8])?; // fecha de los iconos
    let n = numero(&mut f)?.min(10_000);
    let mut apps = Vec::with_capacity(n);
    for i in 0..n {
        let (nombre, id) = (texto(&mut f)?, texto(&mut f)?);
        apps.push(App {
            clave: buscar::normalizar(&nombre),
            relleno: buscar::es_relleno(&nombre, &id),
            nombre,
            id,
            icono: (i * LADO * LADO * 4) as u64,
        });
    }
    let base = f.stream_position()?;
    apps.iter_mut().for_each(|a| a.icono += base);
    Ok(apps)
}

/// Los iconos se leen del disco solo cuando se van a ver.
pub fn icono(app: &App, lado: usize) -> Option<Vec<u32>> {
    let mut f = File::open(archivo()).ok()?;
    f.seek(SeekFrom::Start(app.icono)).ok()?;
    let mut b = vec![0; LADO * LADO * 4];
    f.read_exact(&mut b).ok()?;
    let px: Vec<u32> = b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    Some(cristal::escalar(&px, LADO, lado))
}

unsafe fn cadena(p: PWSTR) -> String {
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as _));
    s
}

unsafe fn pixeles(b: HBITMAP) -> Option<Vec<u32>> {
    let mut info = BITMAP::default();
    GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut info as *mut _ as _));
    let (w, h) = (info.bmWidth as usize, info.bmHeight.unsigned_abs() as usize);
    if w == 0 || h == 0 || w != h {
        return None;
    }
    let mut bi = BITMAPINFO::default();
    bi.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w as i32,
        biHeight: -(h as i32),
        biPlanes: 1,
        biBitCount: 32,
        ..Default::default()
    };
    let mut px = vec![0u32; w * h];
    let dc = GetDC(None);
    let filas = GetDIBits(dc, b, 0, h as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if filas == 0 {
        return None;
    }
    if px.iter().all(|p| p >> 24 == 0) {
        px.iter_mut().for_each(|p| *p |= 0xFF00_0000); // icono antiguo, sin transparencia
    }
    Some(cristal::escalar(&px, w, LADO))
}

/// Iconos ya guardados y su fecha.
fn guardados() -> (HashMap<(String, String), Vec<u32>>, u64) {
    let fecha = fs::read(archivo()).ok().and_then(|b| Some(u64::from_le_bytes(b.get(8..16)?.try_into().ok()?)));
    let (Ok(apps), Some(fecha)) = (leer(), fecha) else { return Default::default() };
    if segundos().saturating_sub(fecha) > ICONOS_CADA {
        return Default::default();
    }
    let con_icono = |a: App| {
        let px = icono(&a, LADO)?;
        px.iter().any(|p| *p != 0).then_some(((a.nombre, a.id), px))
    };
    (apps.into_iter().filter_map(con_icono).collect(), fecha)
}

/// Guarda la lista. Con `solo_nombres` no pide iconos: sirve para mostrar algo enseguida la primera vez.
pub fn indexar(solo_nombres: bool) -> Result<usize, Box<dyn std::error::Error>> {
    let (mut previos, fecha) = guardados();
    let fecha = if previos.is_empty() { segundos() } else { fecha };
    let mut apps: Vec<(String, String, Vec<u32>)> = Vec::new();
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let raiz: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let lista: IEnumShellItems = raiz.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut uno = [None];
            let mut n = 0;
            let _ = lista.Next(&mut uno, Some(&mut n));
            let Some(item) = uno[0].take() else { break };
            let (Ok(nombre), Ok(id)) = (item.GetDisplayName(SIGDN_NORMALDISPLAY), item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)) else {
                continue;
            };
            let (nombre, id) = (cadena(nombre), cadena(id));
            if nombre.is_empty() || id.is_empty() {
                continue;
            }
            let clave = (nombre, id);
            if let Some(px) = previos.remove(&clave) {
                apps.push((clave.0, clave.1, px));
                continue;
            }
            let (nombre, id) = clave;
            if solo_nombres {
                apps.push((nombre, id, vec![0; LADO * LADO]));
                continue;
            }
            let lado = LADO as i32;
            let px = item
                .cast::<IShellItemImageFactory>()
                .and_then(|f| {
                    // El shell puede pedir otro intento mientras prepara el icono.
                    let pedir = || f.GetImage(SIZE { cx: lado, cy: lado }, SIIGBF_ICONONLY);
                    pedir().or_else(|e| if e.code() == HRESULT(0x8000000Au32 as i32) { pedir() } else { Err(e) })
                })
                .ok()
                .and_then(|b| {
                    let px = pixeles(b);
                    let _ = DeleteObject(b.into());
                    px
                });
            apps.push((nombre, id, px.unwrap_or_else(|| vec![0; LADO * LADO])));
        }
    }
    if apps.is_empty() {
        return Err("el menú Inicio no devolvió aplicaciones".into());
    }
    apps.sort_by_cached_key(|a| buscar::normalizar(&a.0));

    let mut b = FIRMA.to_vec();
    b.extend(fecha.to_le_bytes());
    b.extend((apps.len() as u32).to_le_bytes());
    for (nombre, id, _) in &apps {
        for s in [nombre, id] {
            b.extend((s.len() as u32).to_le_bytes());
            b.extend(s.as_bytes());
        }
    }
    apps.iter().flat_map(|a| &a.2).for_each(|p| b.extend(p.to_le_bytes()));
    fs::create_dir_all(carpeta())?;
    let nuevo = archivo().with_extension("nuevo");
    File::create(&nuevo)?.write_all(&b)?;
    fs::rename(&nuevo, archivo())?;
    Ok(apps.len())
}

/// Veces que se abrió cada aplicación y cuándo fue la última. Solo en esta laptop.
#[derive(Default)]
pub struct Uso(HashMap<String, (u32, u64)>);

impl Uso {
    pub fn leer() -> Self {
        let t = fs::read_to_string(carpeta().join("uso.tsv")).unwrap_or_default();
        Uso(t
            .lines()
            .filter_map(|l| {
                let mut c = l.split('\t');
                Some((c.next()?.to_owned(), (c.next()?.parse().ok()?, c.next()?.parse().ok()?)))
            })
            .collect())
    }

    pub fn sumar(&mut self, id: &str) {
        let u = self.0.entry(id.to_owned()).or_default();
        *u = (u.0.saturating_add(1), segundos());
        let t: String = self.0.iter().map(|(k, (n, c))| format!("{k}\t{n}\t{c}\n")).collect();
        let _ = fs::create_dir_all(carpeta()).and_then(|_| fs::write(carpeta().join("uso.tsv"), t));
    }

    pub fn veces(&self, id: &str) -> (u32, u64) {
        self.0.get(id).copied().unwrap_or_default()
    }
}
