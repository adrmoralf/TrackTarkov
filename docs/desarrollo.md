# Desarrollo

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
| `src/shots.rs` | Posición del jugador, por el nombre de las capturas |
| `src/update.rs` | Versiones nuevas del programa |
| `src/market.rs` | Comprar, cambiar o fabricar un objeto |
| `src/raid.rs` | Qué hacer y qué llevar en cada mapa, cuál conviene y avisos de la raid |
| `src/images.rs` | Imágenes y planos |
| `src/labyrinth.rs` | Pasos y rutas para salir de The Labyrinth |
| `src/ui/` | Interfaz (`theme.rs` tiene los colores) |

El diseño está descrito en [DESIGN.md](../DESIGN.md).

## Datos

Se usan los datos de temporada de tarkov.dev: las misiones, salidas y precios no son los del modo normal, y el mercado va en euros. Se comprueban al abrir el programa y cada hora, y solo se descarga lo que ha cambiado.

La variable `TRACKTARKOV_DIR` cambia la carpeta donde se guarda todo (`%APPDATA%\TrackTarkov`). Solo puede haber una ventana abierta a la vez. En reposo, la ventana no se redibuja; con el reloj de la raid, una vez por segundo.

## Pruebas

```
cargo test
```

Las que usan la red y la GPU se lanzan aparte, con una carpeta de pruebas:

```
$env:TRACKTARKOV_DIR = "$env:TEMP\tktest"
cargo test live -- --ignored
cargo test tour -- --ignored
cargo test ui::tests::raid -- --ignored
cargo test floors -- --ignored
cargo test motion -- --ignored
cargo test published -- --ignored
```

`tour`, `raid` y `floors` recorren la interfaz sin abrir ventanas y dejan capturas en `capturas`. `motion` deja fotogramas de las animaciones en `animaciones`.

Las capturas del README (`docs/capturas`) salen de `raid` (`raid-a`, `raid-t-filtros`), de `floors` (`p-Dorms-2`) y de `tour`: `3-detalle`, `6-objetos-ficha`, `6-objetos-formas`, `9-hideout-generador` y `8-arbol`, algunas recortadas. No uses `16-marcado-automatico`: enseña la ruta de tu usuario.

## Publicar una versión

Cambia `version` en `Cargo.toml`, haz el commit y sube una etiqueta con lo que cambia. GitHub la compila y la publica.

```
git tag -a v0.4.0 -m "Lo que cambia"
git push origin main v0.4.0
```
