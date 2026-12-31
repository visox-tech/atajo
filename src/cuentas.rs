//! Cuentas y conversiones escritas en la barra. Si el texto no es una cuenta completa, no dice nada.

use crate::buscar;

#[derive(Clone, Debug, PartialEq)]
pub struct Calculo {
    /// Para leer: con separador de miles y unidad.
    pub texto: String,
    /// Para pegar: solo el número.
    pub copia: String,
}

pub fn calcular(t: &str) -> Option<Calculo> {
    let t = buscar::normalizar(t.trim());
    if !t.chars().any(|c| c.is_ascii_digit()) || es_fecha(&t) {
        return None;
    }
    convertir(&t).or_else(|| {
        let v = cuenta(&t, true)?;
        Some(Calculo { texto: miles(&cifra(v, 12)), copia: cifra(v, 12) })
    })
}

/// «2026-12-31» o «31/12/2026» se escriben para buscar, no para restar.
fn es_fecha(t: &str) -> bool {
    let p: Vec<&str> = t.split(['-', '/']).collect();
    p.len() == 3 && p.iter().all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit())) && (p[0].len() == 4 || p[2].len() == 4)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pieza {
    Numero(f64),
    Signo(char),
    Raiz,
}

/// Como se escribe en Perú: punto decimal y coma de miles. «3,5» también vale como decimal.
fn numero(t: &str) -> Option<f64> {
    let (coma, punto) = (t.rfind(','), t.rfind('.'));
    let grupos = |s: char| {
        let p: Vec<&str> = t.split(s).collect();
        p.len() > 1 && (1..=3).contains(&p[0].len()) && p[1..].iter().all(|g| g.len() == 3)
    };
    let limpio = match (coma, punto) {
        (Some(c), Some(p)) if c > p => t.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => t.replace(',', ""),
        (Some(_), None) if grupos(',') && !t.starts_with('0') => t.replace(',', ""),
        (Some(_), None) => t.replace(',', "."),
        (None, Some(_)) if t.matches('.').count() > 1 && grupos('.') => t.replace('.', ""),
        _ => t.to_owned(),
    };
    limpio.parse().ok()
}

fn piezas(t: &str) -> Option<Vec<Pieza>> {
    let mut v = Vec::new();
    let mut resto = t;
    while let Some(c) = resto.chars().next() {
        let largo = |f: fn(char) -> bool| resto.find(|c| !f(c)).unwrap_or(resto.len());
        let mut n = c.len_utf8();
        match c {
            ' ' => {}
            '0'..='9' | '.' | ',' => {
                n = largo(|c| c.is_ascii_digit() || c == '.' || c == ',');
                v.push(Pieza::Numero(numero(&resto[..n])?));
            }
            '+' | '-' | '/' | '^' | '%' | '(' | ')' | '*' => v.push(Pieza::Signo(c)),
            '×' | '·' => v.push(Pieza::Signo('*')),
            '÷' => v.push(Pieza::Signo('/')),
            '−' | '–' => v.push(Pieza::Signo('-')),
            _ => {
                n = largo(char::is_alphabetic);
                match &resto[..n] {
                    "x" => v.push(Pieza::Signo('*')),
                    "de" if v.last() == Some(&Pieza::Signo('%')) => v.push(Pieza::Signo('*')),
                    "raiz" | "sqrt" => v.push(Pieza::Raiz),
                    "pi" => v.push(Pieza::Numero(std::f64::consts::PI)),
                    _ => return None,
                }
            }
        }
        resto = &resto[n..];
    }
    Some(v)
}

/// Resuelve la cuenta. Con `operando` exige al menos una operación: un número suelto se busca, no se calcula.
fn cuenta(t: &str, operando: bool) -> Option<f64> {
    let mut l = Lector { v: piezas(t)?, i: 0, operaciones: 0 };
    let v = l.suma()?;
    (l.i == l.v.len() && (l.operaciones > 0 || !operando) && v.is_finite()).then_some(v)
}

struct Lector {
    v: Vec<Pieza>,
    i: usize,
    operaciones: usize,
}

impl Lector {
    fn signo(&mut self, cuales: &str) -> Option<char> {
        match self.v.get(self.i) {
            Some(Pieza::Signo(c)) if cuales.contains(*c) => {
                self.i += 1;
                Some(*c)
            }
            _ => None,
        }
    }

    fn suma(&mut self) -> Option<f64> {
        let mut a = self.producto()?.0;
        while let Some(s) = self.signo("+-") {
            let (b, porcentaje) = self.producto()?;
            self.operaciones += 1;
            let b = if porcentaje { a * b } else { b }; // 200 + 10% es 220
            a = if s == '+' { a + b } else { a - b };
        }
        Some(a)
    }

    /// Valor y si es solo un porcentaje.
    fn producto(&mut self) -> Option<(f64, bool)> {
        let (mut a, mut porcentaje) = self.negativo()?;
        while let Some(s) = self.signo("*/") {
            let b = self.negativo()?.0;
            self.operaciones += 1;
            a = if s == '*' { a * b } else { a / b };
            porcentaje = false;
        }
        Some((a, porcentaje))
    }

    fn negativo(&mut self) -> Option<(f64, bool)> {
        match self.signo("+-") {
            Some(s) => self.negativo().map(|(a, p)| (if s == '-' { -a } else { a }, p)),
            None => self.potencia(),
        }
    }

    fn potencia(&mut self) -> Option<(f64, bool)> {
        let mut a = match *self.v.get(self.i)? {
            Pieza::Numero(n) => {
                self.i += 1;
                n
            }
            Pieza::Raiz => {
                self.i += 1;
                self.operaciones += 1;
                self.potencia()?.0.sqrt()
            }
            _ => {
                self.signo("(")?;
                let a = self.suma()?;
                self.signo(")")?;
                a
            }
        };
        let mut porcentaje = false;
        while self.signo("%").is_some() {
            a /= 100.0;
            porcentaje = true;
        }
        if self.signo("^").is_some() {
            self.operaciones += 1;
            return Some((a.powf(self.negativo()?.0), false));
        }
        Some((a, porcentaje))
    }
}

/// Número sin ceros de más, con las cifras significativas que pidan: 0.1 + 0.2 es 0.3.
fn cifra(v: f64, cifras: i32) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let orden = v.abs().log10().floor() as i32;
    if !(-9..15).contains(&orden) {
        return format!("{v:.6e}");
    }
    let t = format!("{v:.*}", (cifras - 1 - orden).clamp(0, 12) as usize);
    let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.') } else { &t };
    if t == "-0" { "0".into() } else { t.into() }
}

fn miles(t: &str) -> String {
    if t.contains('e') {
        return t.into();
    }
    let (entero, decimal) = t.split_once('.').map_or((t, None), |(a, b)| (a, Some(b)));
    let (signo, entero) = entero.strip_prefix('-').map_or(("", entero), |e| ("-", e));
    let mut r = String::new();
    for (i, c) in entero.chars().enumerate() {
        if i > 0 && (entero.len() - i) % 3 == 0 {
            r.push(',');
        }
        r.push(c);
    }
    format!("{signo}{r}{}", decimal.map(|d| format!(".{d}")).unwrap_or_default())
}

/// Qué mide, cuánto vale en su unidad base, cómo se muestra y cómo se escribe.
const UNIDADES: &[(u8, f64, &str, &[&str])] = &[
    (0, 0.001, "mm", &["mm", "milimetro", "milimetros"]),
    (0, 0.01, "cm", &["cm", "centimetro", "centimetros"]),
    (0, 1.0, "m", &["m", "metro", "metros"]),
    (0, 1000.0, "km", &["km", "kilometro", "kilometros"]),
    (0, 0.0254, "in", &["in", "pulgada", "pulgadas", "\""]),
    (0, 0.3048, "ft", &["ft", "pie", "pies"]),
    (0, 0.9144, "yd", &["yd", "yarda", "yardas"]),
    (0, 1609.344, "mi", &["mi", "milla", "millas"]),
    (1, 1e-6, "mg", &["mg", "miligramo", "miligramos"]),
    (1, 0.001, "g", &["g", "gr", "gramo", "gramos"]),
    (1, 1.0, "kg", &["kg", "kilo", "kilos", "kilogramo", "kilogramos"]),
    (1, 1000.0, "t", &["t", "tonelada", "toneladas"]),
    (1, 0.028349523125, "oz", &["oz", "onza", "onzas"]),
    (1, 0.45359237, "lb", &["lb", "lbs", "libra", "libras"]),
    (2, 0.001, "ml", &["ml", "mililitro", "mililitros"]),
    (2, 1.0, "L", &["l", "litro", "litros"]),
    (2, 3.785411784, "gal", &["gal", "galon", "galones"]),
    (3, 1.0, "B", &["b", "byte", "bytes"]),
    (3, 1e3, "KB", &["kb"]),
    (3, 1e6, "MB", &["mb", "mega", "megas"]),
    (3, 1e9, "GB", &["gb", "giga", "gigas"]),
    (3, 1e12, "TB", &["tb", "tera", "teras"]),
    (3, 1024.0, "KiB", &["kib"]),
    (3, 1048576.0, "MiB", &["mib"]),
    (3, 1073741824.0, "GiB", &["gib"]),
    (4, 1.0, "s", &["s", "seg", "segundo", "segundos"]),
    (4, 60.0, "min", &["min", "minuto", "minutos"]),
    (4, 3600.0, "h", &["h", "hora", "horas"]),
    (4, 86400.0, "días", &["d", "dia", "dias"]),
    (5, 1.0, "m²", &["m2", "m²"]),
    (5, 10000.0, "ha", &["ha", "hectarea", "hectareas"]),
    (5, 1e6, "km²", &["km2", "km²"]),
    // La temperatura no es una proporción: el factor solo distingue la escala.
    (9, 0.0, "°C", &["c", "°c", "celsius"]),
    (9, 1.0, "°F", &["f", "°f", "fahrenheit"]),
    (9, 2.0, "K", &["k", "kelvin"]),
];

/// «5 km a millas», «30 c en f».
fn convertir(t: &str) -> Option<Calculo> {
    let (izq, der) = [" a ", " en ", " to ", " = "].iter().find_map(|s| t.split_once(s))?;
    let unidad = |n: &str| UNIDADES.iter().find(|u| u.3.contains(&n.trim()));
    let corte = izq.char_indices().find(|(_, c)| c.is_alphabetic() || *c == '°' || *c == '"')?.0;
    let (de, a) = (unidad(&izq[corte..])?, unidad(der)?);
    if de.0 != a.0 {
        return None;
    }
    let n = cuenta(&izq[..corte], false)?;
    let v = if de.0 == 9 {
        let c = [n, (n - 32.0) / 1.8, n - 273.15][de.1 as usize];
        [c, c * 1.8 + 32.0, c + 273.15][a.1 as usize]
    } else {
        n * de.1 / a.1
    };
    v.is_finite().then(|| Calculo { texto: format!("{} {}", miles(&cifra(v, 7)), a.2), copia: cifra(v, 7) })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn r(t: &str) -> String {
        calcular(t).map(|c| c.texto).unwrap_or_default()
    }

    #[test]
    fn hace_cuentas() {
        for (t, v) in [
            ("2+2", "4"), ("0.1+0.2", "0.3"), ("2+3*4", "14"), ("(2+3)*4", "20"), ("10/4", "2.5"), ("2^10", "1,024"), ("2^3^2", "512"),
            ("-3+5", "2"), ("12 x 3", "36"), ("7 × 6 ÷ 2", "21"), ("1500*12", "18,000"), ("1/3", "0.333333333333"), ("5-8", "-3"), ("-2^2", "-4"),
            ("raíz(144)", "12"), ("raiz 9 + 1", "4"), ("2*pi", "6.28318530718"), ("1-1", "0"), ("999999*999999", "999,998,000,001"),
        ] {
            assert_eq!(r(t), v, "{t}");
        }
    }

    #[test]
    fn porcentajes_como_en_una_calculadora() {
        assert_eq!(r("15% de 200"), "30");
        assert_eq!(r("200 + 10%"), "220");
        assert_eq!(r("118 - 18%"), "96.76");
        assert_eq!(r("50*20%"), "10");
    }

    #[test]
    fn entiende_comas_y_puntos() {
        assert_eq!(r("1,500+1"), "1,501");
        assert_eq!(r("3,5*2"), "7");
        assert_eq!(r("0,125*8"), "1");
        assert_eq!(r("1,234.50*2"), "2,469");
        assert_eq!(r("1.234,50*2"), "2,469");
        assert_eq!(calcular("1500*1000").unwrap().copia, "1500000", "para pegar, sin separadores");
    }

    #[test]
    fn convierte_unidades() {
        for (t, v) in [
            ("5 km a millas", "3.106856 mi"), ("10 lb en kg", "4.535924 kg"), ("30 c a f", "86 °F"), ("0 k a c", "-273.15 °C"), ("2 gb en mb", "2,000 MB"),
            ("1 gib a mib", "1,024 MiB"), ("1.5 horas a min", "90 min"), ("2*3 m a cm", "600 cm"), ("6 pies en m", "1.8288 m"), ("-40 °f a °c", "-40 °C"),
        ] {
            assert_eq!(r(t), v, "{t}");
        }
        assert_eq!(r("5 km a kg"), "");
    }

    #[test]
    fn lo_que_no_es_una_cuenta_se_busca() {
        for t in ["", "42", "7-zip", "2026-12-31", "31/12/2026", "c++", "1+", "(2+3", "2+3)", "()", "%", "5%", "1/0", "raiz(0-4)", "1..2+1", "3000", "word 2", "+-", "9^999", "°", "5 a b", "é 1+"] {
            assert_eq!(r(t), "", "{t}");
        }
    }
}
