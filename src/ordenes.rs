//! Órdenes al equipo: bloquear, suspender, vaciar la papelera y abrir una terminal en una carpeta.

use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HWND};
use windows_sys::Win32::Security::{AdjustTokenPrivileges, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY};
use windows_sys::Win32::System::Power::{GetPwrCapabilities, SetSuspendState, SYSTEM_POWER_CAPABILITIES};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RETURN};
use windows_sys::Win32::UI::Shell::{SHEmptyRecycleBinW, SHQueryRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHQUERYRBINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, SC_MONITORPOWER, WM_SYSCOMMAND};

pub const SALIR: &str = "atajo:salir";
pub const CAMBIAR: &str = "atajo:teclas";
pub const BLOQUEAR: &str = "atajo:bloquear";
pub const SUSPENDER: &str = "atajo:suspender";
pub const PAPELERA: &str = "atajo:papelera";

/// Acciones de Atajo: identificador, nombre, palabras con las que se encuentra y dibujo en Segoe Fluent Icons.
pub const PROPIAS: [(&str, &str, &str, &str); 5] = [
    (BLOQUEAR, "Bloquear el equipo", "bloquear equipo laptop pantalla sesion", "\u{E72E}"),
    (SUSPENDER, "Suspender el equipo", "suspender equipo laptop dormir reposo", "\u{E708}"),
    (PAPELERA, "Vaciar la papelera", "vaciar papelera reciclaje basura", "\u{E74D}"),
    (CAMBIAR, "Cambiar teclas", "cambiar teclas combinacion teclado atajo", "\u{E765}"),
    (SALIR, "Salir de Atajo", "salir atajo", "\u{E7E8}"),
];
pub const TERMINAL: &str = "\u{E756}";

pub fn dibujo(id: &str) -> Option<&'static str> {
    PROPIAS.iter().find(|p| p.0 == id).map(|p| p.3)
}

/// Lo que se busca en «terminal tienda»: `None` si no se está pidiendo una terminal en una carpeta.
pub fn carpeta_para_terminal(busca: &str) -> Option<&str> {
    let q = busca.trim_start().strip_prefix("terminal ")?.trim();
    (q.chars().count() > 1).then_some(q)
}

/// Cómo va una orden que pide confirmación.
#[derive(Clone, Debug, PartialEq)]
pub enum Fase {
    Contando,
    /// Desde cuándo se ve la pregunta y qué se va a perder.
    Pregunta(Instant, String),
    Haciendo,
    Fin(String),
}

impl Fase {
    /// Un doble clic o dos Enter seguidos no llegan a leer la pregunta.
    pub fn confirmable(&self) -> bool {
        matches!(self, Fase::Pregunta(t, _) if t.elapsed() > Duration::from_millis(500))
    }
}

/// Nombre, detalle y nota de la fila mientras la orden avanza.
pub fn textos<'a>(id: &str, nombre: &'a str, fase: Option<&'a Fase>) -> [&'a str; 3] {
    match fase {
        None => [nombre, "", ""],
        Some(Fase::Contando) => [nombre, "contando…", ""],
        Some(Fase::Pregunta(_, d)) => [if id == PAPELERA { "¿Vaciar la papelera?" } else { "¿Suspender el equipo?" }, d, "Enter confirma"],
        Some(Fase::Haciendo) => ["Vaciando la papelera…", "", ""],
        Some(Fase::Fin(t)) => [t, "", ""],
    }
}

/// Elementos y bytes de la papelera, de todos los discos.
pub fn papelera() -> Option<(i64, i64)> {
    let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    (unsafe { SHQueryRecycleBinW(null(), &mut i) } == 0).then_some((i.i64NumItems, i.i64Size))
}

pub fn vaciar() -> bool {
    unsafe { SHEmptyRecycleBinW(null_mut(), null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) == 0 }
}

pub fn contenido(n: i64, bytes: i64) -> String {
    let b = bytes as f64;
    let t = match b {
        _ if b >= 1e9 => format!("{:.1} GB", b / 1e9),
        _ if b >= 1e6 => format!("{:.0} MB", b / 1e6),
        _ => format!("{:.0} KB", (b / 1e3).ceil()),
    };
    format!("{n} {}, {t}", if n == 1 { "elemento" } else { "elementos" })
}

/// Los portátiles recientes suspenden de otra forma (S0): se entra apagando la pantalla.
pub fn suspension_moderna() -> bool {
    let mut c = SYSTEM_POWER_CAPABILITIES::default();
    unsafe { GetPwrCapabilities(&mut c) && c.AoAc }
}

/// Suspende sin hibernar. Espera a que sueltes la tecla: soltarla despertaría la pantalla.
pub unsafe fn suspender(h: HWND) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(5) && [VK_RETURN, VK_LBUTTON].iter().any(|k| GetAsyncKeyState(*k as i32) < 0) {
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(700));
    if suspension_moderna() {
        // SetSuspendState hibernaría estos equipos.
        const APAGAR: isize = 2;
        PostMessageW(h, WM_SYSCOMMAND, SC_MONITORPOWER as usize, APAGAR);
        return;
    }
    let mut ficha = null_mut();
    if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut ficha) != 0 {
        let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
        p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        let nombre: Vec<u16> = "SeShutdownPrivilege\0".encode_utf16().collect();
        if LookupPrivilegeValueW(null(), nombre.as_ptr(), &mut p.Privileges[0].Luid) != 0 {
            AdjustTokenPrivileges(ficha, 0, &p, 0, null_mut(), null_mut());
        }
        CloseHandle(ficha);
    }
    SetSuspendState(false, false, false);
}

/// Abre Windows Terminal en la carpeta o, si no está, PowerShell. La carpeta va como directorio de trabajo
/// y no como argumento: Windows Terminal tomaría un `;` en su nombre como otra orden.
pub fn terminal(carpeta: &str) -> io::Result<()> {
    let base = |v: &str| std::env::var_os(v).map(PathBuf::from).unwrap_or_default();
    let wt = base("LOCALAPPDATA").join(r"Microsoft\WindowsApps\wt.exe");
    let lanzar = |c: &mut Command| c.current_dir(carpeta).spawn().map(drop);
    if std::fs::symlink_metadata(&wt).is_ok() && lanzar(Command::new(&wt).args(["-d", "."])).is_ok() {
        return Ok(());
    }
    const CONSOLA_NUEVA: u32 = 0x10;
    lanzar(Command::new(base("WINDIR").join(r"System32\WindowsPowerShell\v1.0\powershell.exe")).creation_flags(CONSOLA_NUEVA))
}

pub fn es_carpeta(ruta: &str) -> bool {
    Path::new(ruta).is_dir()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cuenta_lo_que_se_va_a_perder() {
        assert_eq!(contenido(37, 1_288_490_188), "37 elementos, 1.3 GB");
        assert_eq!(contenido(1, 10), "1 elemento, 1 KB");
        assert_eq!(contenido(2, 34_000_000), "2 elementos, 34 MB");
    }

    #[test]
    fn la_pregunta_tiene_que_verse_antes_de_confirmar() {
        let hace = |ms| Fase::Pregunta(Instant::now() - Duration::from_millis(ms), String::new());
        assert!(!hace(100).confirmable());
        assert!(hace(600).confirmable());
        assert!(!Fase::Contando.confirmable() && !Fase::Haciendo.confirmable());
    }

    #[test]
    fn distingue_la_terminal_de_una_carpeta() {
        assert_eq!(carpeta_para_terminal("terminal tienda web"), Some("tienda web"));
        for t in ["terminal", "terminal ", "terminal t", "terminales tienda", "tienda"] {
            assert_eq!(carpeta_para_terminal(t), None, "{t}");
        }
    }
}
