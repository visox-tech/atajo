//! La combinación que abre Atajo: cuál es, cuáles se aceptan y dónde se guarda.

use std::fs;
use std::io;
use std::path::PathBuf;

use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

use crate::indice;

/// `mods` usa los valores de `RegisterHotKey`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tecla {
    pub mods: u32,
    pub vk: u16,
}

impl Default for Tecla {
    fn default() -> Self {
        Tecla { mods: MOD_WIN, vk: VK_SPACE }
    }
}

const MODIFICADORES: [(u32, &str); 4] = [(MOD_WIN, "Win"), (MOD_CONTROL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Mayús")];

impl Tecla {
    /// Windows se queda con Win + Espacio: solo se le puede ganar con un gancho de teclado.
    pub fn con_gancho(self) -> bool {
        self == Tecla::default()
    }

    /// Dice por qué no conviene esta combinación.
    pub fn revisar(self) -> Result<(), String> {
        let letra = matches!(self.vk, 0x30..=0x39 | 0x41..=0x5A);
        // Windows reserva F12 para depurar.
        if self.vk != VK_SPACE && !letra && !(VK_F1..=VK_F11).contains(&self.vk) {
            return Err("Usa Espacio, una letra, un número o de F1 a F11".into());
        }
        let fuertes = self.mods & (MOD_WIN | MOD_CONTROL | MOD_ALT);
        if fuertes == 0 {
            return Err(format!("Suma Ctrl, Alt o Win a {self}"));
        }
        if fuertes.count_ones() == 1 && fuertes != MOD_WIN && (letra || self.vk == VK_F4) {
            return Err(format!("{self} se usa en otros programas. Prueba otra")); // Ctrl + C, Alt + F4
        }
        if self == (Tecla { mods: MOD_WIN | MOD_ALT, vk: VK_SPACE }) {
            return Err(format!("{self} abre Enchufe. Prueba otra"));
        }
        if let Some(c) = self.escribe() {
            return Err(format!("{self} escribe {c} en tu teclado. Prueba otra"));
        }
        Ok(())
    }

    /// Ctrl + Alt es AltGr: en muchos teclados AltGr + Q escribe @.
    fn escribe(self) -> Option<char> {
        if self.mods & !MOD_SHIFT != MOD_CONTROL | MOD_ALT {
            return None;
        }
        let mut teclas = [0u8; 256];
        for (m, vk) in [(MOD_CONTROL, VK_CONTROL), (MOD_ALT, VK_MENU), (MOD_SHIFT, VK_SHIFT)] {
            teclas[vk as usize] = if self.mods & m != 0 { 0x80 } else { 0 };
        }
        const SIN_CAMBIAR_ESTADO: u32 = 4;
        unsafe {
            let mut teclados = [std::ptr::null_mut(); 16];
            let n = GetKeyboardLayoutList(16, teclados.as_mut_ptr()).clamp(0, 16) as usize;
            teclados[..n].iter().find_map(|&t| {
                let mut b = [0u16; 8];
                let codigo = MapVirtualKeyExW(self.vk as u32, MAPVK_VK_TO_VSC, t);
                let n = ToUnicodeEx(self.vk as u32, codigo, teclas.as_ptr(), b.as_mut_ptr(), 8, SIN_CAMBIAR_ESTADO, t);
                let c = char::decode_utf16(b).next()?.ok()?;
                (n != 0 && !c.is_control() && !c.is_whitespace()).then_some(c)
            })
        }
    }

    fn entender(t: &str) -> Option<Self> {
        let t = t.trim().to_lowercase();
        let mut partes: Vec<&str> = t.split('+').map(str::trim).collect();
        let vk = match partes.pop()? {
            "espacio" | "space" => VK_SPACE,
            x if x.len() == 1 && x.as_bytes()[0].is_ascii_alphanumeric() => x.as_bytes()[0].to_ascii_uppercase() as u16,
            x => VK_F1 - 1 + x.strip_prefix('f')?.parse::<u16>().ok().filter(|n| (1..=24).contains(n))?,
        };
        let mut mods = 0;
        for p in partes {
            mods |= match p {
                "win" | "windows" => MOD_WIN,
                "ctrl" | "control" => MOD_CONTROL,
                "alt" => MOD_ALT,
                "mayús" | "mayus" | "shift" => MOD_SHIFT,
                _ => return None,
            };
        }
        Some(Tecla { mods, vk })
    }

    /// La guardada, o Win + Espacio si no hay o no se entiende.
    pub fn leer() -> Self {
        fs::read_to_string(archivo()).ok().and_then(|t| Self::entender(&t)).filter(|t| t.revisar().is_ok()).unwrap_or_default()
    }

    pub fn guardar(self) -> io::Result<()> {
        fs::create_dir_all(indice::carpeta())?;
        fs::write(archivo(), format!("{self}\n"))
    }
}

impl std::fmt::Display for Tecla {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for (m, n) in MODIFICADORES {
            if self.mods & m != 0 {
                write!(f, "{n} + ")?;
            }
        }
        match self.vk {
            VK_SPACE => f.write_str("Espacio"),
            VK_F1..=VK_F24 => write!(f, "F{}", self.vk - VK_F1 + 1),
            0x30..=0x39 | 0x41..=0x5A => write!(f, "{}", self.vk as u8 as char),
            _ => f.write_str("esa tecla"),
        }
    }
}

fn archivo() -> PathBuf {
    indice::carpeta().join("tecla.txt")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_lee_como_se_escribe() {
        for t in ["Win + Espacio", "Ctrl + Espacio", "Win + Ctrl + Alt + Mayús + K", "Ctrl + F5", "Win + 7"] {
            assert_eq!(Tecla::entender(t).unwrap().to_string(), t);
        }
        assert_eq!(Tecla::entender("shift+CONTROL+space\r\n").unwrap().to_string(), "Ctrl + Mayús + Espacio");
        for t in ["", "+", "Ctrl +", "Hyper + A", "Ctrl + ñ", "Ctrl + F0", "Ctrl + F25", "Ctrl + f", "Ctrl + Enter"] {
            assert_eq!(Tecla::entender(t).is_some(), t == "Ctrl + f", "{t}");
        }
    }

    #[test]
    fn no_acepta_las_que_molestan() {
        let r = |t: &str| Tecla::entender(t).unwrap().revisar().err().unwrap_or_default();
        for t in ["Win + Espacio", "Ctrl + Espacio", "Alt + Espacio", "Ctrl + Mayús + Espacio", "Ctrl + Alt + Espacio", "Win + J", "Win + Ctrl + K", "Ctrl + F9"] {
            assert_eq!(r(t), "", "{t}");
        }
        assert_eq!(r("Espacio"), "Suma Ctrl, Alt o Win a Espacio");
        assert_eq!(r("Mayús + A"), "Suma Ctrl, Alt o Win a Mayús + A");
        for t in ["Ctrl + C", "Ctrl + Mayús + T", "Alt + F4", "Alt + 1"] {
            assert!(r(t).contains("otros programas"), "{t}");
        }
        assert!(r("Win + Alt + Espacio").contains("Enchufe"));
        assert!(r("Win + F12").contains("F11"));
        assert!(Tecla { mods: MOD_CONTROL, vk: VK_RETURN }.revisar().is_err());
    }
}
