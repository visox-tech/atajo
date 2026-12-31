//! Tus archivos y carpetas. Los recorre un proceso aparte (`--archivos`) con la prioridad mínima; la barra lee
//! la lista al empezar a escribir y la suelta al cerrarse. Solo nombres: nunca abre ni descarga un archivo.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use windows::core::{GUID, HSTRING};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::*;

use crate::buscar;
use crate::indice::{carpeta, imagen, numero, segundos, texto, LADO};

const FIRMA: &[u8; 8] = b"ATAJOF\0\x02";
/// El Escritorio y Descargas se leen al momento: el resto cambia menos.
const CADA: Duration = Duration::from_secs(2 * 3600);
/// Cada cuánto se vuelven a pedir los iconos, por si cambió el programa de un tipo de archivo.
const ICONOS_CADA: u64 = 7 * 24 * 3600;
const TOPE: usize = 200_000;
/// Archivo que marca una carpeta de código: de ahí solo interesan los documentos, y de cerca.
const PROYECTO: [&str; 8] = [".git", "package.json", "cargo.toml", "composer.json", "pyproject.toml", "pubspec.yaml", "go.mod", "pom.xml"];
const NIVELES: u8 = 3;
const GENERADAS: [&str; 7] = ["node_modules", "__pycache__", "venv", "target", "dist", "build", "vendor"];
const DOCUMENTOS: [&str; 14] = ["pdf", "docx", "doc", "xlsx", "xls", "pptx", "ppt", "odt", "ods", "odp", "md", "csv", "psd", "fig"];
/// Hasta dónde se buscan carpetas de código fuera de las tuyas, y qué no se mira.
const HONDURA: u8 = 5;
const AJENAS: [&str; 2] = ["AppData", "pkg"];
const SIN_INTERES: [&str; 8] = ["lnk", "url", "ini", "tmp", "part", "crdownload", "db", "dat"];

pub struct Archivo {
    pub ruta: String,
    pub carpeta: bool,
    /// Carpeta con un proyecto de código.
    pub codigo: bool,
    clave: String,
}

/// Lista de archivos, con lo más reciente primero, y el icono de cada tipo.
#[derive(Default)]
pub struct Lista {
    pub todos: Vec<Archivo>,
    iconos: Vec<Vec<u32>>,
    tipos: HashMap<String, usize>,
    /// Cuándo se pidieron los iconos, en segundos.
    fecha: u64,
}

impl Archivo {
    fn nuevo(ruta: String, carpeta: bool) -> Self {
        let clave = buscar::normalizar(nombre(&ruta));
        Archivo { ruta, carpeta, codigo: false, clave }
    }

    pub fn nombre(&self) -> &str {
        nombre(&self.ruta)
    }

    /// Las dos carpetas que lo contienen: «UNIVERSIDAD › Tesis».
    pub fn lugar(&self) -> String {
        let mut p: Vec<&str> = self.ruta.rsplit('\\').skip(1).take(2).filter(|p| !p.ends_with(':')).collect();
        p.reverse();
        p.join(" › ")
    }

    pub fn uso(&self) -> String {
        format!("archivo:{}", self.ruta)
    }

    /// Por debajo de una aplicación que coincide de verdad y por encima de las letras sueltas.
    pub fn puntos(&self, busca: &str) -> Option<i32> {
        let c = &self.clave;
        let sin_tipo = c.rsplit_once('.').map_or(c.as_str(), |x| x.0);
        if c == busca || sin_tipo == busca {
            return Some(290);
        } else if c.starts_with(busca) {
            return Some(275);
        }
        let mut inicios = true;
        for p in busca.split_whitespace() {
            let i = c.find(p)?;
            inicios &= i == 0 || c[..i].chars().next_back().is_some_and(|x| !x.is_alphanumeric());
        }
        Some(if inicios { 260 } else { 245 })
    }
}

impl Lista {
    pub fn icono(&self, a: &Archivo) -> Option<(usize, &[u32])> {
        let i = self.tipos.get(tipo(a.nombre(), a.carpeta).as_str()).copied().unwrap_or(1);
        self.iconos.get(i).map(|px| (i, px.as_slice()))
    }
}

fn nombre(ruta: &str) -> &str {
    ruta.rsplit('\\').next().unwrap_or(ruta)
}

fn extension(n: &str) -> String {
    n.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default()
}

/// Clave del icono: `/` es carpeta y vacío, un archivo cualquiera.
fn tipo(n: &str, carpeta: bool) -> String {
    if carpeta { "/".into() } else { extension(n) }
}

fn fecha(f: &mut impl Read) -> io::Result<u64> {
    let mut b = [0; 8];
    f.read_exact(&mut b)?;
    Ok(u64::from_le_bytes(b))
}

fn archivo() -> PathBuf {
    carpeta().join("archivos.bin")
}

/// Lee la lista guardada y le suma lo que haya ahora en el Escritorio y en Descargas.
pub fn leer() -> io::Result<Lista> {
    let mut f = BufReader::with_capacity(1 << 16, File::open(archivo())?);
    let mut firma = [0; 8];
    f.read_exact(&mut firma)?;
    if &firma != FIRMA {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut l = Lista { fecha: fecha(&mut f)?, ..Default::default() };
    let frescas = [texto(&mut f)?, texto(&mut f)?];
    for i in 0..numero(&mut f)?.min(1000) {
        l.tipos.insert(texto(&mut f)?, i);
        let mut b = vec![0; LADO * LADO * 4];
        f.read_exact(&mut b)?;
        l.iconos.push(b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect());
    }
    for _ in 0..numero(&mut f)?.min(TOPE) {
        let t = texto(&mut f)?;
        let (es, ruta) = t.split_at_checked(1).ok_or(io::ErrorKind::InvalidData)?;
        l.todos.push(Archivo { codigo: es == ">", ..Archivo::nuevo(ruta.into(), es != " ") });
    }
    let mut nuevos: Vec<(SystemTime, String, bool)> = Vec::new();
    for r in frescas.iter().filter(|r| !r.is_empty()) {
        entradas(Path::new(r), None, |e| nuevos.push((e.fecha, e.ruta, e.carpeta)));
    }
    {
        let ya: HashSet<&str> = l.todos.iter().map(|a| a.ruta.as_str()).collect();
        nuevos.retain(|n| !ya.contains(n.1.as_str()));
    }
    nuevos.sort_by(|a, b| b.0.cmp(&a.0));
    l.todos.splice(0..0, nuevos.into_iter().map(|n| Archivo::nuevo(n.1, n.2)));
    Ok(l)
}

struct Entrada {
    fecha: SystemTime,
    ruta: String,
    carpeta: bool,
    codigo: bool,
}

/// Entrega lo que hay en una carpeta. `proyecto` son los niveles que quedan dentro de una carpeta de código.
/// Devuelve los niveles que valen para sus subcarpetas.
fn entradas(d: &Path, proyecto: Option<u8>, mut dar: impl FnMut(Entrada)) -> Option<u8> {
    let Ok(it) = fs::read_dir(d) else { return proyecto };
    let es: Vec<_> = it.flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e)).collect();
    let marca = || es.iter().any(|(n, _)| PROYECTO.contains(&n.to_lowercase().as_str()));
    let dentro = proyecto.or_else(|| marca().then_some(NIVELES));
    for (n, e) in es {
        let Ok(m) = e.metadata() else { continue };
        const OCULTO_O_SISTEMA: u32 = 2 | 4;
        if m.file_attributes() & OCULTO_O_SISTEMA != 0 || m.file_type().is_symlink() || n.starts_with(['.', '$', '~']) {
            continue;
        }
        let x = extension(&n);
        let sobra = if m.is_dir() {
            GENERADAS[..3].contains(&n.as_str()) || (dentro.is_some() && GENERADAS.contains(&n.as_str()))
        } else {
            SIN_INTERES.contains(&x.as_str()) || (dentro.is_some() && !DOCUMENTOS.contains(&x.as_str()))
        };
        // Una ruta que no se puede escribir como texto no se podría volver a abrir.
        if let (false, Some(ruta)) = (sobra, e.path().to_str()) {
            dar(Entrada { fecha: m.modified().unwrap_or(SystemTime::UNIX_EPOCH), ruta: ruta.into(), carpeta: m.is_dir(), codigo: false });
        }
    }
    dentro
}

/// Carpetas de código en el resto de la carpeta de usuario. Solo la carpeta, no lo de dentro.
fn codigo(base: &Path, evitar: &[PathBuf]) -> Vec<Entrada> {
    let mut v = Vec::new();
    let mut pila = vec![(base.to_path_buf(), 0)];
    while let Some((d, nivel)) = pila.pop() {
        let mut dentro = Vec::new();
        let es_codigo = entradas(&d, None, |e| dentro.push(e)).is_some();
        if es_codigo && nivel > 0 {
            if let (Some(ruta), Ok(m)) = (d.to_str(), fs::metadata(&d)) {
                v.push(Entrada { fecha: m.modified().unwrap_or(SystemTime::UNIX_EPOCH), ruta: ruta.into(), carpeta: true, codigo: true });
            }
        } else if nivel < HONDURA {
            let sirve = |e: &Entrada| {
                let n = nombre(&e.ruta);
                e.carpeta && !AJENAS.contains(&n) && !GENERADAS.contains(&n) && !n.starts_with("OneDrive") && !evitar.contains(&PathBuf::from(&e.ruta))
            };
            pila.extend(dentro.iter().filter(|e| sirve(e)).map(|e| (PathBuf::from(&e.ruta), nivel + 1)));
        }
    }
    v
}

fn recorrer(raices: &[PathBuf]) -> Vec<Entrada> {
    let mut v: Vec<Entrada> = Vec::new();
    let mut proyectos: HashSet<PathBuf> = HashSet::new();
    let mut pila: Vec<(PathBuf, Option<u8>)> = raices.iter().map(|r| (r.clone(), None)).collect();
    while let Some((d, niveles)) = pila.pop() {
        let desde = v.len();
        let dentro = entradas(&d, niveles, |e| v.push(e));
        if niveles.is_none() && dentro.is_some() {
            proyectos.insert(d);
        }
        if v.len() > TOPE {
            break;
        }
        if dentro != Some(0) {
            pila.extend(v[desde..].iter().filter(|e| e.carpeta).map(|e| (PathBuf::from(&e.ruta), dentro.map(|n| n - 1))));
        }
    }
    v.truncate(TOPE);
    v.iter_mut().filter(|e| e.carpeta).for_each(|e| e.codigo = proyectos.contains(Path::new(&e.ruta)));
    v
}

/// Una lista de otra versión no se entiende: hay que rehacerla ya.
fn entendible() -> bool {
    let mut firma = [0; 8];
    File::open(archivo()).and_then(|mut f| f.read_exact(&mut firma)).is_ok() && &firma == FIRMA
}

/// Escritorio, Descargas, Documentos, Imágenes, Videos y Música, estén donde estén.
fn conocidas() -> Vec<PathBuf> {
    let ruta = |id: &GUID| unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let t = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        t.map(PathBuf::from)
    };
    [FOLDERID_Desktop, FOLDERID_Downloads, FOLDERID_Documents, FOLDERID_Pictures, FOLDERID_Videos, FOLDERID_Music].iter().filter_map(ruta).collect()
}

/// Rehace la lista si ya es vieja. Con `raices` recorre solo esas, siempre.
pub fn indexar(raices: &[String]) -> Result<usize, Box<dyn std::error::Error>> {
    let edad = fs::metadata(archivo()).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    if raices.is_empty() && entendible() && edad.is_some_and(|e| e < CADA) {
        return Ok(0);
    }
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let casa = std::env::var_os("USERPROFILE").filter(|_| raices.is_empty()).map(PathBuf::from);
    let raices: Vec<PathBuf> = if raices.is_empty() { conocidas() } else { raices.iter().map(PathBuf::from).collect() };
    let mut v = recorrer(&raices);
    if let Some(casa) = casa {
        v.extend(codigo(&casa, &raices));
        let mut ya = HashSet::new();
        v.retain(|e| ya.insert(e.ruta.clone()));
    }
    v.sort_by(|a, b| b.fecha.cmp(&a.fecha));

    // Un icono por tipo, tomado de cualquier archivo suyo. Los dos primeros sirven de reserva.
    let mut previos = leer().ok().filter(|l| segundos().saturating_sub(l.fecha) < ICONOS_CADA).unwrap_or_default();
    let desde = if previos.tipos.is_empty() { segundos() } else { previos.fecha };
    let mut tipos: Vec<(String, Vec<u32>)> = Vec::new();
    let sistema = std::env::var("WINDIR").unwrap_or_default();
    let mut vistos = HashSet::new();
    let fijos = [("/".to_owned(), sistema.clone()), (String::new(), format!("{sistema}\\System32\\drivers\\etc\\hosts"))];
    for (t, muestra) in fijos.into_iter().chain(v.iter().map(|e| (tipo(nombre(&e.ruta), e.carpeta), e.ruta.clone()))) {
        if tipos.len() < 150 && t.len() < 12 && vistos.insert(t.clone()) {
            let previo = previos.tipos.get(&t).and_then(|i| previos.iconos.get_mut(*i)).map(std::mem::take);
            let pedir = || unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(&muestra), None) }.ok().and_then(|i| unsafe { imagen(&i) });
            if let Some(px) = previo.or_else(pedir) {
                tipos.push((t, px));
            }
        }
    }

    let mut b = FIRMA.to_vec();
    b.extend(desde.to_le_bytes());
    let poner = |b: &mut Vec<u8>, s: &str| {
        b.extend((s.len() as u32).to_le_bytes());
        b.extend(s.as_bytes());
    };
    for i in 0..2 {
        poner(&mut b, raices.get(i).and_then(|r| r.to_str()).unwrap_or_default());
    }
    b.extend((tipos.len() as u32).to_le_bytes());
    for (t, px) in &tipos {
        poner(&mut b, t);
        px.iter().for_each(|p| b.extend(p.to_le_bytes()));
    }
    b.extend((v.len() as u32).to_le_bytes());
    v.iter().for_each(|e| poner(&mut b, &format!("{}{}", if e.codigo { ">" } else if e.carpeta { "/" } else { " " }, e.ruta)));
    fs::create_dir_all(carpeta())?;
    let nuevo = archivo().with_extension("nuevo");
    File::create(&nuevo)?.write_all(&b)?;
    fs::rename(&nuevo, archivo())?;
    Ok(v.len())
}

#[cfg(test)]
pub mod pruebas {
    use super::*;

    pub fn lista(rutas: &[&str]) -> Lista {
        Lista { todos: rutas.iter().map(|r| Archivo::nuevo(r.to_string(), !r.contains('.'))).collect(), ..Default::default() }
    }

    #[test]
    fn puntua_por_el_nombre() {
        let p = |r: &str, b: &str| Archivo::nuevo(r.into(), false).puntos(b);
        let t = "C:\\Docs\\Informe Final - Tesis.docx";
        assert_eq!(p("C:\\Docs\\Tesis.docx", "tesis"), Some(290));
        assert!(p(t, "informe") > p(t, "final") && p(t, "final") > p(t, "orme"));
        assert_eq!(p(t, "tesis final"), p(t, "final"), "en cualquier orden");
        assert!(p(t, "docx").is_some());
        assert_eq!(p(t, "docs"), None, "la carpeta no cuenta");
        assert_eq!(p("C:\\Año\\Índice.pdf", "indice"), Some(290));
    }

    #[test]
    fn dice_donde_esta() {
        let l = |r: &str| Archivo::nuevo(r.into(), false).lugar();
        assert_eq!(l("D:\\Ana\\Documentos\\Tesis\\a.docx"), "Documentos › Tesis");
        assert_eq!(l("D:\\a.docx"), "");
    }

    #[test]
    fn recorre_sin_basura_ni_codigo() {
        let d = std::env::temp_dir().join(format!("atajo-archivos-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for a in [
            "Tesis/capitulo 1.docx", "Tesis/~$capitulo 1.docx", "Tesis/node_modules/x/leeme.md", "foto.png", "acceso.lnk", ".oculto/a.pdf", "build/plano.pdf",
            "app/package.json", "app/src/main.ts", "app/README.md", "app/build/salida.pdf", "app/a/b/c/hondo.pdf", "app/a/b/c/d/mas.pdf",
        ] {
            let p = d.join(a);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, "").unwrap();
        }
        let mut v: Vec<String> = recorrer(&[d.clone()]).iter().filter(|e| !e.carpeta).map(|e| e.ruta[d.to_str().unwrap().len() + 1..].replace('\\', "/")).collect();
        v.sort();
        let es = |v: Vec<Entrada>| v.into_iter().filter(|e| e.codigo).map(|e| nombre(&e.ruta).to_owned()).collect::<Vec<_>>();
        assert_eq!(es(recorrer(&[d.clone()])), ["app"]);
        assert_eq!(es(codigo(&d, &[])), ["app"]);
        assert!(es(codigo(&d, &[d.join("app")])).is_empty(), "lo que ya se recorrió no se repite");
        fs::remove_dir_all(&d).unwrap();
        assert_eq!(v, ["Tesis/capitulo 1.docx", "app/README.md", "app/a/b/c/hondo.pdf", "build/plano.pdf", "foto.png"]);
    }
}
