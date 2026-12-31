<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
    <img src="docs/images/logo-light.svg" width="112" alt="Atajo">
  </picture>
</p>
<h1 align="center">Atajo <a href="https://visox.tech">by Visox</a></h1>
<p align="center">Win + Espacio, unas letras y Enter: abre tus aplicaciones, archivos y proyectos, y da órdenes al equipo sin soltar el teclado.</p>
<p align="center"><a href="#inicio">Inicio rápido</a> · <a href="#galeria">Capturas</a> · <a href="#datos">Permisos y datos</a> · <a href="#desarrollo">Desarrollo</a> · <a href="https://github.com/visox-tech/atajo/releases/latest">Descargar</a></p>

![Atajo abierto sobre el escritorio, con las aplicaciones más usadas y sus iconos](docs/images/portada.png)

<a id="inicio"></a>

## Inicio rápido

Necesitas Windows 11 de 64 bits. Descarga `atajo-v0.6.0-windows-x64.zip` de [Versiones](https://github.com/visox-tech/atajo/releases/latest), descomprímelo y ejecuta en esa carpeta:

```powershell
powershell -ExecutionPolicy Bypass -File instalar.ps1
```

Lo copia a `%LOCALAPPDATA%\Programs\Atajo`, lo agrega al menú Inicio, lo enciende y lo deja arrancando con Windows. No pide permisos de administrador. Pulsa **Win + Espacio** y escribe. ¿Prefieres [otra combinación](#teclas)? Se cambia desde la barra.

El programa no está firmado, así que Windows puede mostrar un aviso al abrirlo. Si prefieres no confiar en el archivo, [compílalo tú](#desarrollo). Para quitarlo: el mismo comando con `-Quitar`.

<a id="galeria"></a>

## En acción

### Escribe como te salga

![Al escribir «clcu» aparece Calculadora](docs/images/buscar.png)

Busca por nombre, por palabras (`stu cod`), por iniciales (`vsc`) y con letras faltantes (`clcu`). No importan los acentos. Sin escribir nada, muestra primero lo que más abres.

### Encuentra tus archivos

![Al escribir «presup» aparecen un PDF, un Word y un Excel, cada uno con su carpeta](docs/images/archivos.png)

Desde la tercera letra busca por nombre en Escritorio, Descargas, Documentos, Imágenes, Videos y Música. `Enter` lo abre y `→` lo muestra en su carpeta. No importa el orden de las palabras.

### Haz cuentas y convierte

![Al escribir «15% de 1,250» aparece 187.5](docs/images/cuentas.png)

`1500*12`, `15% de 1,250`, `118 - 18%`, `raiz(144)`, `5 km a millas`, `30 c a f`, `2 gb en mb`. `Enter` copia el resultado.

### Abre una terminal donde la necesitas

![Al escribir «terminal rec» aparecen las carpetas recetas-web y recetas-app](docs/images/terminal.png)

Escribe `terminal` y parte del nombre de una carpeta. `Enter` abre ahí Windows Terminal o, si no lo tienes, PowerShell. Tus carpetas de código salen primero, aunque estén fuera de Documentos.

### Da órdenes al equipo

![Atajo pregunta antes de vaciar la papelera: 37 elementos, 1.3 GB](docs/images/ordenes.png)

`bloquear`, `suspender` y `vaciar`. Suspender y vaciar la papelera piden un segundo `Enter`; `Esc` o seguir escribiendo cancelan.

### Tus proyectos, en la misma barra

![Al escribir «tienda» aparecen la web, la API y la base de datos del proyecto, con su puerto](docs/images/proyectos.png)

Si tienes [Enchufe](https://github.com/visox-tech/enchufe) 0.2.0 o posterior encendido, Atajo también busca en tus proyectos: por nombre, servicio, puerto o ruta guardada. `Enter` abre el servicio en el navegador o enciende el proyecto si está apagado. `→` o clic derecho muestra sus acciones en Enchufe, donde también se detiene o se leen los errores.

Sin Enchufe, Atajo funciona igual, con aplicaciones, archivos y cuentas.

### Enciende Docker sin salir de la barra

![Con Docker apagado, al escribir «tienda» aparece la opción de encenderlo](docs/images/docker.png)

Si Docker está apagado y ninguna aplicación coincide con lo que escribes, Atajo ofrece encenderlo. Pulsa `Enter` y, cuando responda, tus proyectos aparecen ahí mismo. También sale al escribir `docker`. Necesita Enchufe 0.3.0 y Docker Desktop.

<a id="teclas"></a>

### Elige tu combinación

![La barra espera la nueva combinación y sugiere Ctrl + Espacio](docs/images/teclas.png)

Escribe `teclas`, pulsa `Enter` y luego la combinación que quieras. Vale desde ese momento y se conserva al reiniciar. Atajo rechaza las que ya usa otra aplicación, las comunes como `Ctrl` + `C` y las que escriben un símbolo en tu teclado, como `Ctrl` + `Alt` + `Q` si ahí tienes la `@`.

Para volver a la original, repite los pasos y pulsa `Win` + `Espacio`.

### Cristal que sigue el fondo

![La misma barra sobre un fondo claro, con el texto legible](docs/images/fondo-claro.png)

El fondo se ve en vivo a través de la barra y se oscurece lo necesario para que el texto siempre se lea.

| Tecla | Qué hace |
|---|---|
| `Win` + `Espacio`, o la que elijas | Abre y cierra |
| `↑` `↓` `Tab` `AvPág` `RePág` | Elige |
| `Enter` o clic | Abre lo elegido, enciende el proyecto o Docker, copia el resultado o da la orden |
| `→` o clic derecho | Muestra el archivo en su carpeta, o las acciones del proyecto en Enchufe |
| `Esc` o clic fuera | Cierra |
| `teclas` + `Enter` | Cambia la combinación |
| `salir` + `Enter` | Apaga Atajo |

Las capturas son de la aplicación real con una lista corta de programas de Windows, y archivos y proyectos inventados.

<a id="datos"></a>

## Permisos y datos

- **Teclado:** Windows reserva Win + Espacio, así que para usarla Atajo necesita un gancho de teclado. Solo actúa ante esa combinación: no guarda ni envía lo que escribes. Con cualquier otra no hay gancho, salvo mientras eliges una nueva. El código está en [`gancho`](src/main.rs).
- **Cambio de idioma:** con Win + Espacio en Atajo, esas teclas no cambian la distribución del teclado. Si eliges otra combinación, vuelven a hacerlo.
- **Pantalla:** lee lo que hay detrás de la barra solo mientras está abierta, para dibujar el cristal. No lo guarda.
- **Datos:** en `%LOCALAPPDATA%\VisoxKit\Atajo` quedan la lista de aplicaciones, la de nombres y rutas de tus archivos, cuántas veces abres cada cosa y tu combinación de teclas. No usa internet.
- **Archivos:** solo lee nombres, fechas y ubicación, nunca el contenido. No incluye los ocultos y, en carpetas de código, solo los documentos cercanos. En el resto de tu carpeta de usuario solo anota dónde hay proyectos de código. Los de OneDrive no se descargan hasta que los abras.
- **Órdenes:** bloquear, suspender y vaciar la papelera usan las funciones de Windows, sin permisos de administrador. Vaciar borra lo de todos los discos y no se puede deshacer.
- **Portapapeles:** solo escribe en él cuando copias un resultado.
- **Enchufe:** se hablan con mensajes de Windows dentro de tu sesión. Atajo solo abre direcciones de `localhost` y solo puede pedirle encender un proyecto o Docker, o mostrar; nunca detener.
- **Capturas:** la barra no sale en capturas, grabaciones ni pantalla compartida.

### Límites conocidos

- En los portátiles con suspensión moderna (S0), Atajo suspende apagando la pantalla, que es como se entra en ese modo. Un programa que mantenga despierto el equipo puede retrasarlo.
- La combinación lleva Ctrl, Alt o Win más Espacio, una letra, un número o de F1 a F11.
- La lista de archivos se rehace como mucho cada dos horas. Lo nuevo directamente en Escritorio y Descargas aparece al momento; en otras carpetas puede tardar.
- No busca dentro de los archivos ni en otros discos, y no convierte monedas.
- Al terminar de arrancar, Docker Desktop abre su ventana y la barra se cierra. Para evitarlo, desactiva en Docker Desktop, Settings → General, la apertura del Dashboard al iniciar.
- No abre encima de ventanas ejecutadas como administrador.
- No se ha probado con juegos que usan anti-cheat. Apágalo antes de jugar.
- No se ha probado con monitores de escalas distintas.

### Consumo

Medido en un portátil con i5-13420H y otras aplicaciones abiertas, con 208 aplicaciones instaladas y 34 000 archivos y carpetas en la lista.

| Medida | Resultado |
|---|---|
| Hasta verse en pantalla | De 60 a 125 ms de mediana, según la carga del equipo |
| Cada letra, buscando archivos | De 5 a 35 ms |
| Cerrado | 0 % de CPU, 4 MB de memoria privada |
| Mientras buscas archivos | 19 MB, que se sueltan al cerrar |
| Rehacer la lista de archivos | 5 s en segundo plano; la primera vez, de 30 a 100 s |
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
| [`src/tecla.rs`](src/tecla.rs) | Combinación que abre la barra |
| [`src/cristal.rs`](src/cristal.rs) | Cristal por CPU |
| [`src/buscar.rs`](src/buscar.rs) | Búsqueda por nombre |
| [`src/indice.rs`](src/indice.rs) | Lista de aplicaciones e iconos |
| [`src/archivos.rs`](src/archivos.rs) | Lista de archivos y carpetas |
| [`src/cuentas.rs`](src/cuentas.rs) | Cuentas y unidades |
| [`src/ordenes.rs`](src/ordenes.rs) | Bloquear, suspender, papelera y terminal |
| [`src/proyectos.rs`](src/proyectos.rs) | Proyectos que cuenta Enchufe |
| [`src/kit.rs`](src/kit.rs) | Mensajes entre Atajo y Enchufe, igual en los dos |

Los scripts de [`pruebas/`](pruebas) necesitan Python con `psutil` y `pillow`. `medir.py`, `vivo.py`, `abrir.py`, `archivos.py`, `ordenes.py`, `tecla.py` y `proyectos.py` simulan teclas en tu escritorio y esperan a que no lo uses; si lo tocas, se detienen. Salvo `tecla.py`, suponen Win + Espacio. `capturas.py` rehace las imágenes de esta página. Para probar los proyectos, `capturas.py` y `proyectos.py` necesitan el repo de Enchufe compilado al lado.

Atajo es parte de **Visox Kit**, utilidades de escritorio pequeñas y abiertas. La otra es [Enchufe](https://github.com/visox-tech/enchufe), para ver tus proyectos y puertos locales.

## Licencia y soporte

[MIT](LICENSE). El aspecto de cristal se inspira en el dock de [rustyfiles](https://github.com/gelenmedya/rustyfiles). Proyecto independiente, sin afiliación con Microsoft.

Dudas, errores e ideas: [abre un issue](https://github.com/visox-tech/atajo/issues) o escribe a [contacto@visox.tech](mailto:contacto@visox.tech).
