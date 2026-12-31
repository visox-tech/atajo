<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
    <img src="docs/images/logo-light.svg" width="112" alt="Atajo">
  </picture>
</p>
<h1 align="center">Atajo <a href="https://visox.tech">by Visox</a></h1>
<p align="center">Win + Espacio, unas letras y Enter: abre tus aplicaciones y tus proyectos locales sin soltar el teclado.</p>
<p align="center"><a href="#inicio">Inicio rápido</a> · <a href="#galeria">Capturas</a> · <a href="#datos">Permisos y datos</a> · <a href="#desarrollo">Desarrollo</a> · <a href="https://github.com/visox-tech/atajo/releases/latest">Descargar</a></p>

![Atajo abierto sobre el escritorio, con las aplicaciones más usadas y sus iconos](docs/images/portada.png)

<a id="inicio"></a>

## Inicio rápido

Necesitas Windows 11 de 64 bits. Descarga `atajo-v0.3.0-windows-x64.zip` de [Versiones](https://github.com/visox-tech/atajo/releases/latest), descomprímelo y ejecuta en esa carpeta:

```powershell
powershell -ExecutionPolicy Bypass -File instalar.ps1
```

Lo copia a `%LOCALAPPDATA%\Programs\Atajo`, lo agrega al menú Inicio, lo enciende y lo deja arrancando con Windows. No pide permisos de administrador. Pulsa **Win + Espacio** y escribe.

El programa no está firmado, así que Windows puede mostrar un aviso al abrirlo. Si prefieres no confiar en el archivo, [compílalo tú](#desarrollo). Para quitarlo: el mismo comando con `-Quitar`.

<a id="galeria"></a>

## En acción

### Escribe como te salga

![Al escribir «clcu» aparece Calculadora](docs/images/buscar.png)

Busca por nombre, por palabras (`stu cod`), por iniciales (`vsc`) y con letras faltantes (`clcu`). No importan los acentos. Sin escribir nada, muestra primero lo que más abres.

### Tus proyectos, en la misma barra

![Al escribir «tienda» aparecen la web, la API y la base de datos del proyecto, con su puerto](docs/images/proyectos.png)

Si tienes [Enchufe](https://github.com/visox-tech/enchufe) 0.2.0 o posterior encendido, Atajo también busca en tus proyectos: por nombre, servicio, puerto o ruta guardada. `Enter` abre el servicio en el navegador o enciende el proyecto si está apagado. `→` o clic derecho muestra sus acciones en Enchufe, donde también se detiene o se leen los errores.

Sin Enchufe, Atajo funciona igual, solo con aplicaciones.

### Enciende Docker sin salir de la barra

![Con Docker apagado, al escribir «tienda» aparece la opción de encenderlo](docs/images/docker.png)

Si Docker está apagado y lo que escribes no coincide con nada, Atajo ofrece encenderlo. Pulsa `Enter` y, cuando responda, tus proyectos aparecen ahí mismo. También sale al escribir `docker`. Necesita Enchufe 0.3.0 y Docker Desktop.

### Cristal que sigue el fondo

![La misma barra sobre un fondo claro, con el texto legible](docs/images/fondo-claro.png)

El fondo se ve en vivo a través de la barra y se oscurece lo necesario para que el texto siempre se lea.

| Tecla | Qué hace |
|---|---|
| `Win` + `Espacio` | Abre y cierra |
| `↑` `↓` `Tab` `AvPág` `RePág` | Elige |
| `Enter` o clic | Abre la aplicación o el proyecto, o enciende el proyecto o Docker |
| `→` o clic derecho | Acciones del proyecto en Enchufe |
| `Esc` o clic fuera | Cierra |
| `salir` + `Enter` | Apaga Atajo |

Las capturas son de la aplicación real con una lista corta de programas de Windows y proyectos inventados.

<a id="datos"></a>

## Permisos y datos

- **Teclado:** Windows reserva Win + Espacio, así que Atajo usa un gancho de teclado. Solo actúa ante esa combinación: no guarda ni envía lo que escribes. El código está en [`gancho`](src/main.rs).
- **Cambio de idioma:** mientras está encendido, Win + Espacio no cambia la distribución del teclado.
- **Pantalla:** lee lo que hay detrás de la barra solo mientras está abierta, para dibujar el cristal. No lo guarda.
- **Datos:** en `%LOCALAPPDATA%\VisoxKit\Atajo` quedan la lista de aplicaciones y cuántas veces abres cada una, también los proyectos. No usa internet.
- **Enchufe:** se hablan con mensajes de Windows dentro de tu sesión. Atajo solo abre direcciones de `localhost` y solo puede pedirle encender un proyecto o Docker, o mostrar; nunca detener.
- **Capturas:** la barra no sale en capturas, grabaciones ni pantalla compartida.

### Límites conocidos

- Al terminar de arrancar, Docker Desktop abre su ventana y la barra se cierra. Para evitarlo, desactiva en Docker Desktop, Settings → General, la apertura del Dashboard al iniciar.
- No abre encima de ventanas ejecutadas como administrador.
- No se ha probado con juegos que usan anti-cheat. Apágalo antes de jugar.
- No se ha probado con monitores de escalas distintas.

### Consumo

Medido en un portátil con i5-13420H y otras aplicaciones abiertas, con 208 aplicaciones instaladas.

| Medida | Resultado |
|---|---|
| Hasta verse en pantalla | 68 ms de mediana |
| Cerrado | 0 % de CPU, 3 MB de memoria privada |
| Abierto | 0,3 % de CPU con el fondo quieto, 5 % con movimiento detrás |

<a id="desarrollo"></a>

## Desarrollo

Rust y la API de Windows, sin navegador ni framework de interfaz. Con [Rust](https://rustup.rs) y las herramientas de C++ de Visual Studio:

```powershell
cargo test --release
cargo build --release
powershell -ExecutionPolicy Bypass -File instalar.ps1
```

| Archivo | Qué hace |
|---|---|
| [`src/main.rs`](src/main.rs) | Ventana, teclado y dibujo |
| [`src/cristal.rs`](src/cristal.rs) | Cristal por CPU |
| [`src/buscar.rs`](src/buscar.rs) | Búsqueda por nombre |
| [`src/indice.rs`](src/indice.rs) | Lista de aplicaciones e iconos |
| [`src/proyectos.rs`](src/proyectos.rs) | Proyectos que cuenta Enchufe |
| [`src/kit.rs`](src/kit.rs) | Mensajes entre Atajo y Enchufe, igual en los dos |

Los scripts de [`pruebas/`](pruebas) necesitan Python con `psutil` y `pillow`. `medir.py`, `vivo.py`, `abrir.py` y `proyectos.py` simulan teclas en tu escritorio y esperan a que no lo uses. `capturas.py` rehace las imágenes de esta página. Para probar los proyectos, `capturas.py` y `proyectos.py` necesitan el repo de Enchufe compilado al lado.

Atajo es parte de **Visox Kit**, utilidades de escritorio pequeñas y abiertas. La otra es [Enchufe](https://github.com/visox-tech/enchufe), para ver tus proyectos y puertos locales.

## Licencia y soporte

[MIT](LICENSE). El aspecto de cristal se inspira en el dock de [rustyfiles](https://github.com/gelenmedya/rustyfiles). Proyecto independiente, sin afiliación con Microsoft.

Dudas, errores e ideas: [abre un issue](https://github.com/visox-tech/atajo/issues) o escribe a [contacto@visox.tech](mailto:contacto@visox.tech).
