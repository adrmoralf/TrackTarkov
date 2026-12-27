# TrackTarkov

Tracker local de misiones, objetos y hideout de Escape from Tarkov para el personaje de temporada. Escrito en Rust con egui.

## Usarlo

```
cargo build --release
target\release\tracktarkov.exe
```

La primera vez descarga los datos y pregunta por tu personaje. Después funciona también sin conexión.

## De dónde salen los datos

- **[Wiki oficial](https://escapefromtarkov.fandom.com)**: qué misiones están vigentes, misiones de temporada, niveles de lealtad y guías.
- **[tarkov.dev](https://tarkov.dev)**: objetivos, objetos, recompensas, hideout y textos en español.

Se comprueban al abrir el programa y cada hora. Solo se descarga lo que ha cambiado. Los cambios aparecen en la pestaña Novedades.

Los textos e imágenes de la wiki tienen licencia CC BY-NC-SA.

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
| `src/ui/` | Interfaz |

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
