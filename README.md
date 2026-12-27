# TrackTarkov

Tracker local de misiones, objetos y hideout de Escape from Tarkov para el personaje de temporada. Escrito en Rust con egui.

## Usarlo

```
cargo build --release
target\release\tracktarkov.exe
```

La primera vez descarga los datos y pregunta por tu personaje. Después funciona también sin conexión.

## Pantallas

- **Raid**: eliges mapa y ves juntos los objetivos pendientes, dónde están y lo que te falta por llevar. En el plano, un número relleno es una misión lista y uno solo con borde dorado, una a la que le falta algo. La rueda o los botones acercan, se arrastra para moverlo y doble clic vuelve al plano entero. Al lado se elige la planta. **Filtros** enciende o apaga las salidas de PMC y de Scav, los pasos a otros mapas, las cerraduras, las palancas y los jefes. Una salida rellena está abierta sin más; una hueca pide algo, y al pasar el ratón dice qué.
- **Misiones**: todas, con filtros, requisitos y la guía de la wiki. Los comerciantes que abre la historia cuentan como cerrados hasta que dices que los tienes, y las condiciones que el programa no puede comprobar (karma, pasos de la historia) se marcan a mano.
- **Objetos**: los iconos de lo que falta, con la cantidad. También salen las llaves y lo que hay que colocar durante la raid. El dibujo de la esquina dice para qué es: una hoja, para entregar en una misión; una chincheta, para colocarlo; una llave, para abrir una zona; una casa, para el hideout. Arriba se puede ocultar cada tipo. Al pulsar un icono salen el nombre, para qué es y los botones para apuntar los que tienes. Debajo, cómo conseguirlo: precio en el mercado y en los comerciantes, trueques y fabricación en el hideout, con lo que ya puedes usar primero y de más barato a más caro.
- **Hideout**: un plano con todos los módulos. Al pulsar uno salen sus niveles y materiales, y el botón para subirlo. Una flecha marca los que ya puedes subir. Es un esquema, no la distribución exacta del juego.
- **Árbol**: qué misión lleva a cuál.
- **Novedades**: qué ha cambiado en las misiones.

Las misiones, objetos, módulos y extracciones se nombran siempre en inglés, como en la wiki. Arriba a la derecha están los iconos de actualizar los datos, versión del programa, nivel, idioma y personaje; al pasar el ratón dicen qué hacen. El del idioma cambia el idioma de lo que hay que hacer en cada misión.

La letra crece con la ventana, para leerla en un segundo monitor. Las animaciones duran menos de un segundo y en reposo la ventana no se redibuja; se pueden quitar en Personaje.

## Marcado automático

Se activa en **Personaje**. Mientras está encendido, el programa lee los registros que el juego deja en su carpeta `Logs` y:

- marca las misiones cuando las entregas o las fallas, también las de esta temporada que ya hayas hecho;
- enseña cuáles tienes en curso y avisa de las que aún no has aceptado;
- abre el mapa al entrar en una raid.

Solo cuenta lo del personaje de temporada y no hace caso de las misiones diarias. Los objetivos sueltos no aparecen en los registros, así que se marcan a mano. Lo que corrijas no se vuelve a marcar solo.

Son archivos de texto que se abren para leer: el juego no se toca ni se envía nada fuera. Battlestate no ha dicho si lo permite, y por eso viene apagado.

## Versiones nuevas

Al abrirse, el programa mira si hay una versión nueva en [GitHub](https://github.com/adrmoralf/TrackTarkov/releases) y, si la hay, la ofrece arriba con el botón **Actualizar**. También se puede buscar a mano con el icono de la flecha. Al actualizar, se descarga, se cierra y se vuelve a abrir solo; el progreso no se toca.

Solo se instala un archivo bajado por HTTPS de este repositorio, más nuevo que el instalado y cuya huella SHA-256 coincide con la que publica GitHub. La versión anterior queda al lado como `tracktarkov.anterior` hasta que la nueva se abre bien. El programa no está firmado, así que Windows puede avisar la primera vez que lo bajes a mano.

Para publicar una versión: cambia `version` en `Cargo.toml`, haz el commit y sube una etiqueta con lo que cambia. GitHub la compila y la publica.

```
git tag -a v0.3.0 -m "Lo que cambia"
git push origin main v0.3.0
```

## Tu progreso

Está en `%APPDATA%\TrackTarkov\progreso.json`, fuera del programa: al cambiar de versión se sigue usando el mismo. Cada vez que lo abres se guarda una copia en la carpeta `copias` si algo ha cambiado (las últimas 20). Solo puede haber una ventana abierta a la vez.

## De dónde salen los datos

- **[Wiki oficial](https://escapefromtarkov.fandom.com)**: qué misiones están vigentes, misiones de temporada, niveles de lealtad, orden de las misiones, acceso a los comerciantes, guías, y qué salidas tiene cada mapa y qué piden.
- **[tarkov.dev](https://tarkov.dev)**: objetivos y su posición, objetos, recompensas, hideout, mapas, precios, trueques, fabricación y textos en español. Se usan sus datos de temporada: las misiones, salidas y precios no son los del modo normal, y el mercado va en euros.

Se comprueban al abrir el programa y cada hora. Solo se descarga lo que ha cambiado. Los cambios aparecen en la pestaña Novedades.

End of the Line no tiene plano: ahí se ve la lista de salidas. De Terminal hay plano, pero no la posición de sus salidas.

## Licencias

- Textos e imágenes de la wiki: CC BY-NC-SA.
- Planos: [tarkov-dev-svg-maps](https://github.com/the-hideout/tarkov-dev-svg-maps), por Shebuka y colaboradores, CC BY-NC-SA 4.0. Se descargan al actualizar y se muestran con otros colores. Su licencia prohíbe usarlos en trampas.
- Planos de The Lab, The Labyrinth e Icebreaker: imágenes de [tarkov.dev](https://tarkov.dev), con los colores cambiados.
- Letras: [Source Serif 4](https://github.com/adobe-fonts/source-serif) y [Source Sans 3](https://github.com/adobe-fonts/source-sans), de Adobe, OFL (`assets/*-OFL.txt`).

## Dónde se guarda

En `%APPDATA%\TrackTarkov`:

- `progreso.json`: tu progreso.
- `archivo\`: copias que se guardan al empezar una temporada nueva.
- `cache\`: datos e imágenes descargados. Se puede borrar.

La variable `TRACKTARKOV_DIR` cambia esa carpeta.

## Código

| Archivo | Contenido |
| --- | --- |
| `src/tarkovdev.rs` | Descarga y conversión de tarkov.dev |
| `src/wiki.rs` | Lectura de la wiki y unión con lo anterior |
| `src/exits.rs` | Qué salidas existen y qué piden, según la wiki |
| `src/sync.rs` | Actualización y detección de cambios |
| `src/progress.rs` | Progreso, requisitos y objetos necesarios |
| `src/logs.rs` | Lectura de los registros del juego |
| `src/auto.rs` | Qué se marca con ellos |
| `src/update.rs` | Versiones nuevas del programa |
| `src/market.rs` | Comprar, cambiar o fabricar un objeto |
| `src/raid.rs` | Qué hacer y qué llevar en cada mapa |
| `src/images.rs` | Imágenes y planos |
| `src/ui/` | Interfaz (`theme.rs` tiene los colores) |

El diseño está descrito en `DESIGN.md`.

## Pruebas

```
cargo test
```

Las que usan la red y la GPU se lanzan aparte, con una carpeta de pruebas:

```
$env:TRACKTARKOV_DIR = "$env:TEMP\tktest"
cargo test live -- --ignored
cargo test tour -- --ignored
cargo test motion -- --ignored
cargo test published -- --ignored
```

`tour` recorre la interfaz sin abrir ventanas y deja capturas en `capturas`. `motion` deja fotogramas de las animaciones en `animaciones`.
