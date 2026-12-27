<div align="center">

<img src="assets/icono-ventana.png" alt="Icono de TrackTarkov: un hombre con ushanka, sonrisa de loco y un cigarro" width="128">

# TrackTarkov

Qué hacer, qué llevar y qué te falta en Escape from Tarkov, en tu segundo monitor.

[![Última versión](https://img.shields.io/github/v/release/adrmoralf/TrackTarkov?label=versi%C3%B3n&color=5b7fa6)](https://github.com/adrmoralf/TrackTarkov/releases/latest)

**[Descargar para Windows](https://github.com/adrmoralf/TrackTarkov/releases/latest/download/tracktarkov.exe)** · [Novedades de cada versión](https://github.com/adrmoralf/TrackTarkov/releases)

</div>

![Pantalla Raid con el plano de Customs: objetivos numerados sobre el mapa, la lista de misiones a la derecha y los objetos que hay que llevar debajo](docs/capturas/raid.png)

TrackTarkov lleva la cuenta de las misiones, los objetos y el hideout de tu **personaje de temporada**. Es un solo programa en español, sin cuenta ni navegador, y tu progreso se queda en tu ordenador. Los datos salen de la wiki oficial y de tarkov.dev, y se actualizan solos.

## Empezar

1. Descarga [`tracktarkov.exe`](https://github.com/adrmoralf/TrackTarkov/releases/latest/download/tracktarkov.exe) y ponlo en la carpeta que quieras. No se instala.
2. Ábrelo. La primera vez necesita conexión para bajar los datos; después también funciona sin ella.
3. Di tu facción, tu nivel y cómo tienes el hideout.

> [!NOTE]
> El programa no está firmado, así que Windows puede avisar la primera vez. Para abrirlo, pulsa **Más información** y **Ejecutar de todas formas**.

## Qué hace

### Raid

Eliges mapa y ves juntos los objetivos pendientes, dónde están y lo que te falta por llevar. Un número relleno es una misión lista; uno solo con borde dorado, una a la que le falta algo.

<img src="docs/capturas/filtros.png" alt="Menú de filtros del plano: objetivos, salidas de PMC y de Scav, pasos a otros mapas, nombres de zonas, cerraduras, palancas y jefes" width="261" align="right">

- La rueda acerca, se arrastra para mover el plano y con doble clic vuelve entero.
- **Plantas:** en Reserve, Interchange, Factory, The Lab e Icebreaker, unos botones cambian de una a otra y dicen cuántas de tus misiones pasan por cada una.
- **El Resort de Shoreline y los Dorms de Customs** tienen su propio plano, planta por planta, con el número de cada habitación con llave y tus objetivos. Se abren con su botón o pulsándolos en el mapa.
- **The Labyrinth** lleva una guía: eliges la cámara en la que has aparecido y ves los pasos para salir de ella, con las fotos de la wiki al lado y la ruta a cada salida sobre el plano.
- **Filtros** enciende o apaga las salidas de PMC y de Scav, los pasos a otros mapas, las cerraduras, las palancas y los jefes.
- Una salida rellena está abierta sin más. Una hueca pide algo, y al pasar el ratón dice qué.
- **Te conviene** señala el mapa en el que más avanzas con lo que ya tienes. En cada mapa se lee qué misiones puedes terminar y cuáles se abren después.

<br clear="both">

![Los Dorms de Customs planta por planta: la segunda, con un objetivo y el número de cada habitación con llave](docs/capturas/dorms.png)

### Misiones

Todas las de la temporada, con lo que falta para desbloquear cada una, sus objetivos, las recompensas y la guía de la wiki.

![Pantalla Misiones: comerciantes a la izquierda, lista de misiones con lo que falta para cada una y la ficha de Shortage a la derecha](docs/capturas/misiones.png)

Los comerciantes que abre la historia cuentan como cerrados hasta que dices que los tienes. Lo que el programa no puede comprobar, como el karma, se marca a mano.

### Objetos

Solo los iconos de lo que te falta, con la cantidad. El dibujo de la esquina dice para qué es: una hoja, para entregarlo; una chincheta, para colocarlo en raid; una llave, para abrir una zona; una casa, para el hideout.

![Pantalla Objetos: cuadrícula de iconos con la cantidad que falta de cada uno y la ficha de una llave abierta](docs/capturas/objetos.png)

<img src="docs/capturas/como-conseguirlo.png" alt="Ficha de la mira REAP-IR: misiones que la piden, cómo fabricarla en el Workbench y el trueque con Mechanic" width="300" align="right">

**No vender** enseña lo que te van a pedir las misiones, de lo más próximo a lo más lejano, para que no lo vendas antes de tiempo.

Al pulsar uno ves qué misión o módulo lo pide y **cómo conseguirlo**:

- precio en el mercado y en los comerciantes;
- trueques;
- fabricación en el hideout.

Primero sale lo que ya puedes usar, de más barato a más caro. De lo demás, dice qué te falta para tenerlo.

<br clear="both">

### Hideout

Un plano con todos los módulos. Al pulsar uno salen sus niveles, los materiales y el botón para subirlo; una flecha marca los que ya puedes subir. Es un esquema, no la distribución exacta del juego.

![Pantalla Hideout: plano con los módulos y, a la derecha, los materiales de los niveles 2 y 3 del Generator](docs/capturas/hideout.png)

### Árbol

Qué misión lleva a cuál, por comerciante o para una misión concreta.

![Pantalla Árbol: cadenas de misiones de Prapor unidas por líneas](docs/capturas/arbol.png)

### Y además

- **Novedades** enseña qué ha cambiado en las misiones desde la última actualización.
- **Deshacer**: si marcas algo sin querer, puedes volver atrás paso a paso.
- Los nombres de misiones, objetos y salidas van siempre en inglés, como en la wiki. Lo que hay que hacer en cada misión se lee en español o en inglés, con el icono de idioma.
- La letra crece con la ventana. Las animaciones se pueden quitar en **Personaje**.

## Marcado automático

Viene apagado y se activa en **Personaje**. El programa lee los registros que el juego deja en su carpeta `Logs` y:

- marca las misiones cuando las entregas o las fallas, también las que ya hayas hecho esta temporada;
- enseña cuáles tienes en curso y avisa de las que aún no has aceptado;
- abre el mapa al entrar en una raid;
- pone arriba el tiempo que queda y avisa cuando se abre una salida, puede llegar el tren o faltan 10 y 5 minutos.

Los objetivos sueltos no aparecen en los registros, así que se marcan a mano. Las misiones diarias no cuentan. Lo que corrijas no se vuelve a marcar solo. El reloj es aproximado: cuenta desde que los registros dicen que empieza la raid. Con el Scav entras a mitad, así que solo dice cuánto llevas dentro.

> [!IMPORTANT]
> Solo abre esos archivos de texto para leerlos: no toca el juego ni envía nada fuera. Battlestate no ha dicho si lo permite, así que actívalo solo si te parece bien.

## Tu posición en el plano

También viene apagada y se activa en **Personaje**. Al hacer una captura de pantalla en la raid, el plano te señala con una flecha hacia donde miras y elige la planta, el Resort, los Dorms o la cámara de The Labyrinth en la que estás. Se actualiza con cada captura.

El juego escribe la posición en el nombre de la captura. El programa solo lee ese nombre: no abre la imagen ni la borra. El mapa lo sabe por el marcado automático; sin él, usa el que tengas a la vista.

> [!IMPORTANT]
> Battlestate tampoco ha dicho si permite esto. Actívalo solo si te parece bien.

## ¿Es para ti?

Está hecho para una persona, un personaje de temporada y Windows. Si juegas en equipo, quieres ver tu progreso en varios dispositivos o llevas el personaje normal o PvE, te conviene más [TarkovTracker](https://tarkovtracker.org), que es una web y hace todo eso.

Lo que todavía no tiene:

- End of the Line no tiene plano: se ve la lista de salidas.
- De Terminal hay plano, pero no la posición de sus salidas.
- Los precios son los de la temporada, en euros, y aún hay pocos.

## Tu progreso y tus datos

Todo está en `%APPDATA%\TrackTarkov`, fuera del programa, así que al cambiar de versión sigues donde estabas:

| Dentro | Qué es |
| --- | --- |
| `progreso.json` | Tu progreso |
| `copias\` | Las últimas 20 copias; se guarda una al abrir si algo ha cambiado |
| `archivo\` | El progreso de temporadas anteriores |
| `cache\` | Datos e imágenes descargados. Se puede borrar |

Solo se conecta para descargar: los datos de tarkov.dev y de la wiki, y las versiones nuevas de GitHub.

## Versiones nuevas

Al abrirse, mira si hay una versión nueva y la ofrece arriba con el botón **Actualizar**. La descarga, se cierra y se vuelve a abrir solo, sin tocar tu progreso.

Solo instala un archivo bajado por HTTPS de este repositorio, más nuevo que el que tienes y cuya huella SHA-256 coincide con la que publica GitHub. La versión anterior queda al lado como `tracktarkov.anterior` hasta que la nueva se abre bien.

## Compilarlo

Hace falta [Rust](https://rustup.rs) 1.95 o posterior.

```
git clone https://github.com/adrmoralf/TrackTarkov
cd TrackTarkov
cargo build --release
target\release\tracktarkov.exe
```

Está escrito en Rust con [egui](https://github.com/emilk/egui). En [docs/desarrollo.md](docs/desarrollo.md) está cómo se reparte el código, las pruebas y cómo se publica una versión; en [DESIGN.md](DESIGN.md), el diseño.

## De dónde sale todo

- **[Wiki oficial](https://escapefromtarkov.fandom.com)**: qué misiones están vigentes y en qué orden, niveles de lealtad, guías, y qué salidas tiene cada mapa y qué piden. Textos e imágenes con licencia CC BY-NC-SA.
- **[tarkov.dev](https://tarkov.dev)**: objetivos y su posición, objetos, recompensas, hideout, precios, trueques, fabricación y textos en español. También los planos de The Lab, The Labyrinth e Icebreaker, con los colores cambiados. Los búnkeres de Reserve están dibujados a partir de sus imágenes.
- **[tarkov-dev-svg-maps](https://github.com/the-hideout/tarkov-dev-svg-maps)**, por Shebuka y colaboradores: los demás planos, con los colores cambiados. CC BY-NC-SA 4.0; su licencia prohíbe usarlos en trampas.
- **[re3mr](https://re3mr.com)**: su mapa de The Labyrinth, que publica la wiki, señala las trampas que rodean las rutas. CC BY-NC-SA 4.0.
- **[Source Serif 4](https://github.com/adobe-fonts/source-serif)** y **[Source Sans 3](https://github.com/adobe-fonts/source-sans)**, de Adobe: las letras. OFL (`assets/*-OFL.txt`).

El código tiene licencia [MIT](LICENSE). No cubre lo de la lista de arriba ni las imágenes del juego que salen en las capturas, que siguen con la suya.

TrackTarkov es un proyecto de aficionado, sin relación con Battlestate Games; Escape from Tarkov y sus imágenes son de Battlestate Games.
