# TrackTarkov

Tracker local de misiones, objetos y hideout de Escape from Tarkov para el personaje de temporada. Escrito en Rust con egui.

## Usarlo

```
cargo build --release
target\release\tracktarkov.exe
```

La primera vez descarga los datos y pregunta por tu personaje. Después funciona también sin conexión.

## Pantallas

- **Raid**: eliges mapa y ves juntos los objetivos pendientes, dónde están y lo que te falta por llevar. En el plano, un número relleno es una misión lista y uno solo con borde dorado, una a la que le falta algo. La rueda acerca y doble clic vuelve al plano entero.
- **Misiones**: todas, con filtros, requisitos y la guía de la wiki. Los comerciantes que abre la historia cuentan como cerrados hasta que dices que los tienes, y las condiciones que el programa no puede comprobar (karma, pasos de la historia) se marcan a mano.
- **Objetos**: los iconos de lo que falta, con la cantidad. Una hoja indica que es para misiones y una casa, que es para el hideout. Al pulsar un icono salen el nombre, para qué es y los botones para apuntar los que tienes.
- **Árbol**: qué misión lleva a cuál.
- **Hideout**: un plano con todos los módulos. Al pulsar uno salen sus niveles y materiales, y el botón para subirlo. Una flecha marca los que ya puedes subir. Es un esquema, no la distribución exacta del juego.
- **Novedades**: qué ha cambiado en las misiones.

Las misiones, objetos, módulos y extracciones se nombran siempre en inglés, como en la wiki. El botón ES/EN cambia el idioma de lo que hay que hacer en cada misión.

La letra crece con la ventana, para leerla en un segundo monitor.

## De dónde salen los datos

- **[Wiki oficial](https://escapefromtarkov.fandom.com)**: qué misiones están vigentes, misiones de temporada, niveles de lealtad, orden de las misiones, acceso a los comerciantes y guías.
- **[tarkov.dev](https://tarkov.dev)**: objetivos y su posición, objetos, recompensas, hideout, mapas y textos en español.

Se comprueban al abrir el programa y cada hora. Solo se descarga lo que ha cambiado. Los cambios aparecen en la pestaña Novedades.

The Lab, The Labyrinth, Icebreaker y End of the Line no tienen plano: ahí solo se ve la lista.

## Licencias

- Textos e imágenes de la wiki: CC BY-NC-SA.
- Planos: [tarkov-dev-svg-maps](https://github.com/the-hideout/tarkov-dev-svg-maps), por Shebuka y colaboradores, CC BY-NC-SA 4.0. Se descargan al actualizar y se muestran con otros colores. Su licencia prohíbe usarlos en trampas.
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
| `src/sync.rs` | Actualización y detección de cambios |
| `src/progress.rs` | Progreso, requisitos y objetos necesarios |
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
```

`tour` recorre la interfaz sin abrir ventanas y deja capturas en `capturas`.
