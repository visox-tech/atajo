//! Proyectos locales que cuenta Enchufe, si está encendido.

use crate::{buscar, kit};

#[derive(Clone, Debug, Default)]
pub struct Proyecto {
    pub id: String,
    pub ruta: String,
    pub proyecto: String,
    pub servicio: String,
    pub puerto: u16,
    pub encendido: bool,
    pub web: bool,
    pub mal: bool,
    /// Qué se le está haciendo, por ejemplo «encendiendo…».
    pub avance: String,
    pub fallos: usize,
    /// Por qué no se pudo encender.
    pub nota: String,
    nombre: String,
    clave: String,
}

/// Cómo está Docker, según Enchufe.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Motor {
    #[default]
    Encendido,
    /// Apagado, y Enchufe no puede encenderlo.
    Apagado,
    Encendible,
    Encendiendo,
}

/// Fila para encender Docker, con la misma forma que un proyecto apagado. `nota` dice por qué no se pudo.
pub fn docker(motor: Motor, nota: &str) -> Proyecto {
    let encendiendo = motor == Motor::Encendiendo;
    Proyecto {
        proyecto: "Docker".into(),
        servicio: if encendiendo { "puede tardar un minuto" } else { "para ver tus proyectos" }.into(),
        avance: if encendiendo { "encendiendo…" } else { "" }.into(),
        nota: nota.into(),
        ..Default::default()
    }
}

/// Lee la lista, cómo está Docker y por qué no se pudo encender. `None` si es de una versión que no conocemos.
pub fn leer(t: &str) -> Option<(Vec<Proyecto>, Motor, String)> {
    let mut lineas = t.lines();
    let mut c = lineas.next()?.split('\t');
    let (version, motor, nota) = (c.next()?, c.next()?, c.next().unwrap_or_default());
    if version != kit::VERSION {
        return None;
    }
    let v = lineas
        .take(2000)
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            let [id, ruta, proyecto, servicio, puerto, marcas, avance, fallos, nota, otros] = c[..] else { return None };
            if id.is_empty() || proyecto.is_empty() {
                return None;
            }
            let puerto = puerto.parse().ok()?;
            let n = if puerto > 0 { format!("{puerto}") } else { String::new() };
            Some(Proyecto {
                nombre: buscar::normalizar(proyecto),
                clave: buscar::normalizar(&format!("{proyecto} {servicio} {ruta} {n} {otros}")),
                id: id.into(),
                ruta: ruta.into(),
                proyecto: proyecto.into(),
                servicio: servicio.into(),
                puerto,
                encendido: marcas.contains('e'),
                web: marcas.contains('w'),
                mal: marcas.contains('m'),
                avance: avance.into(),
                fallos: fallos.parse().unwrap_or(0),
                nota: nota.into(),
            })
        })
        .collect();
    let motor = match motor {
        "1" => Motor::Encendido,
        "2" => Motor::Encendible,
        "3" => Motor::Encendiendo,
        _ => Motor::Apagado,
    };
    Some((v, motor, nota.into()))
}

impl Proyecto {
    /// Dirección para el navegador. Se arma aquí: nunca sale de esta laptop, diga lo que diga la lista.
    pub fn enlace(&self) -> Option<String> {
        let ruta: String = self.ruta.chars().filter(|c| !c.is_whitespace() && !c.is_control() && !"\"<>\\^`{|}".contains(*c)).collect();
        (self.encendido && self.web && self.puerto > 0 && self.avance.is_empty()).then(|| format!("http://localhost:{}/{ruta}", self.puerto))
    }

    /// Distingue la misma fila aunque cambie el contenedor.
    pub fn uso(&self) -> String {
        format!("proyecto:{}/{}/{}", self.proyecto, self.servicio, self.ruta)
    }

    pub fn fila(&self) -> (&str, &str) {
        (&self.id, &self.ruta)
    }

    /// Puntos para `busca`, ya normalizado. Las letras sueltas no cuentan: se colarían al buscar aplicaciones.
    pub fn puntos(&self, busca: &str) -> Option<i32> {
        let b = busca.trim();
        let p = if b.is_empty() {
            return None;
        } else if self.nombre == b {
            990
        } else if self.nombre.starts_with(b) {
            820
        } else {
            buscar::puntos(&self.clave, b).filter(|p| *p >= 300)?.min(700)
        };
        Some(p - if self.encendido { 0 } else { 150 })
    }
}

#[cfg(test)]
pub mod pruebas {
    use super::*;

    /// La misma muestra está en las pruebas de Enchufe: si cambia el formato, fallan las dos.
    pub const MUESTRA: &str = "1\t1\n\
        cweb:3000\t\tTienda\tWeb\t3000\tew\t\t0\t\t\n\
        capi:4000\t\tTienda\tAPI\t4000\tewm\t\t0\t\t\n\
        capi:4000\tadmin/\tTienda\tAPI\t4000\tewm\t\t0\t\t\n\
        cdb:5432\t\tTienda\tBase de datos\t5432\te\t\t0\t\t\n\
        greservas\t\tReservas\t2 servicios\t0\t\tencendiendo…\t1\tSu puerto está ocupado\tAPI Web\n";

    #[test]
    fn lee_lo_que_manda_enchufe() {
        let (v, motor, _) = leer(MUESTRA).unwrap();
        assert_eq!(motor, Motor::Encendido);
        assert_eq!(v.len(), 5);
        assert_eq!(v[2].enlace().as_deref(), Some("http://localhost:4000/admin/"));
        assert!(v[1].mal && v[3].enlace().is_none());
        assert_eq!((v[4].encendido, v[4].fallos, v[4].avance.as_str(), v[4].nota.as_str()), (false, 1, "encendiendo…", "Su puerto está ocupado"));
    }

    #[test]
    fn descarta_lo_que_no_entiende() {
        assert!(leer("").is_none());
        assert!(leer("2\t1\nx").is_none());
        assert_eq!(leer("1\t0\n\nuna línea rara\na\tb\n\t\t\t\t\t\t\t\t\t\n").unwrap().0.len(), 0);
        assert_eq!(leer("1\t9").unwrap().1, Motor::Apagado);
    }

    /// Los mismos textos están en las pruebas de Enchufe.
    #[test]
    fn sabe_como_esta_docker() {
        let l = |t| leer(t).map(|x| (x.1, x.2)).unwrap();
        assert_eq!(l("1\t0\n"), (Motor::Apagado, "".into()), "también Enchufe 0.2");
        assert_eq!(l("1\t2\t\n"), (Motor::Encendible, "".into()));
        assert_eq!(l("1\t2\tNo pudo\n"), (Motor::Encendible, "No pudo".into()));
        assert_eq!(l("1\t3\n"), (Motor::Encendiendo, "".into()));
        assert_eq!(l("1\t1\n"), (Motor::Encendido, "".into()));
    }

    #[test]
    fn el_enlace_siempre_es_local() {
        let l = "1\t1\nx\t@otro.com/ \"a\tP\tWeb\t80\tew\t\t0\t\t\nx\t\tP\tWeb\t99999\tew\t\t0\t\t\n";
        let v = leer(l).unwrap().0;
        assert_eq!(v.len(), 1, "un puerto imposible se descarta");
        assert_eq!(v[0].enlace().unwrap(), "http://localhost:80/@otro.com/a");
    }

    #[test]
    fn busca_por_proyecto_servicio_puerto_y_ruta() {
        let v = leer(MUESTRA).unwrap().0;
        let ve = |b: &str| v.iter().filter(|p| p.puntos(b).is_some()).map(|p| p.servicio.as_str()).collect::<Vec<_>>();
        assert_eq!(ve("tienda").len(), 4);
        assert_eq!(ve("tie api"), ["API", "API"]);
        assert_eq!(ve("tienda admin"), ["API"]);
        assert_eq!(ve("5432"), ["Base de datos"]);
        assert_eq!(ve("reservas api"), ["2 servicios"], "también por los servicios apagados");
        assert!(ve("tnd").is_empty(), "sin letras sueltas");
        assert!(ve("").is_empty());
        assert!(v[0].puntos("tienda") > v[4].puntos("reservas"), "lo encendido va antes");
    }
}
