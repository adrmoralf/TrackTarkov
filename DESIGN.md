---
name: TrackTarkov
description: La próxima raid como una carta de navegación, con el plano en el centro y el equipo al pie.
colors:
  noche: "#121a26"
  noche-honda: "#0d131c"
  noche-ficha: "#1c2737"
  noche-elegida: "#27364b"
  linea: "#293649"
  borde: "#6d8199"
  texto: "#e8edf3"
  texto-suave: "#a9b8c9"
  acento: "#c5d4e3"
  hielo: "#a3bdd6"
  falta: "#dcc27f"
  hecho: "#94c2a8"
  error: "#e6988e"
  temporada: "#96c0e6"
typography:
  display:
    fontFamily: "Source Serif 4"
    fontSize: "62px"
    fontWeight: 500
  headline:
    fontFamily: "Source Serif 4"
    fontSize: "32px"
    fontWeight: 600
  title:
    fontFamily: "Source Serif 4"
    fontSize: "19px"
    fontWeight: 600
  body:
    fontFamily: "Source Sans 3"
    fontSize: "15.5px"
    fontWeight: 400
  label:
    fontFamily: "Source Sans 3"
    fontSize: "15px"
    fontWeight: 600
rounded:
  panel: "8px"
  control: "5px"
  casilla: "4px"
spacing:
  hueco: "24px"
  margen: "26px"
---

# Design System: TrackTarkov

Los valores viven en `src/ui/theme.rs` y los del plano, en `PLAN_CSS` y `tones` (`src/images.rs`). Si cambian allí, hay que cambiarlos aquí.

## Overview

**Idea: la carta de navegación.** El plano ocupa el centro. A la derecha está lo que hay que hacer y al pie, lo que hay que llevar. Todo lo demás es azul noche, líneas finas y texto.

Es sobria a propósito: el usuario pidió algo elegante y serio en lugar de la versión anterior, de esquinas redondas y una caja grande de color.

## Colors

- **Noche:** fondo (`noche`), barra y franja de equipo (`noche-honda`), ratón encima (`noche-ficha`) y fila elegida (`noche-elegida`).
- **Acento:** la pestaña y el filtro elegidos, el botón principal y los números listos. Lleva texto oscuro.
- **Hielo:** enlaces, foco del teclado y extracciones.
- **Falta (oro pálido):** solo para algo que falta.
- **Hecho (verde apagado):** completado o listo para entregar.

**Regla del oro:** si no falta nada, no hay oro en la pantalla.

**Planos:** usan tonos parecidos a los de los mapas de la wiki, con el terreno verde, el agua azul y los edificios ocres. Algunos mapas cambian la base: Reserve lleva edificios amarillos, Interchange es verde oscuro, Factory y The Lab son grises, Ground Zero tiene edificios negros con borde claro y Streets lleva en ocre lo que se puede visitar y en marrón apagado lo que es solo fachada. Las marcas llevan borde oscuro para leerse sobre cualquiera.

## Typography

Source Serif 4 para títulos y nombres de misión en la raid; Source Sans 3 para todo lo demás, también las cifras. Source Sans se agranda un 6 % al cargarla porque se ve más pequeña que otras. El nombre del mapa va a 62 px y baja si no cabe.

## Layout

Base de 1440 × 860 puntos; `fit` agranda todo con la ventana, de 0.85 a 1.7.

- **Raid:** nombre y lista de mapas a la izquierda, plano en el centro, misiones a la derecha y equipo al pie. El plano se pone al lado del nombre o debajo, donde quepa más grande.
- Sin nada que llevar, la franja de equipo se reduce a una línea.
- Las listas se separan con una línea fina, no con fichas.

## Elevation & Depth

Sin sombras en las pantallas. La profundidad es de tono: hondo, fondo, ficha, elegido.

## Shapes

Esquinas poco redondas y casillas cuadradas. En el plano, un número relleno es una misión lista, uno solo con borde es que falta algo y un triángulo es una extracción: la forma dice lo mismo que el color.

## Components

- **Objeto (`slot`):** icono, cantidad, botones y nombre. Si falta, la cantidad va en oro; si está, el icono se apaga y lleva una marca verde. La cantidad se puede pulsar para escribirla.
- **Icono de objeto (`items::tile`):** cuadrado con lo que falta abajo a la derecha y para qué es arriba a la izquierda (`mark`: hoja para misiones, casa para hideout). Una marca azul junto al número indica encontrado en raid. Al pulsarlo se abre su ficha; el nombre no se ve antes.
- **Plano del hideout (`hideout.rs`):** habitaciones con paredes, puertas y pasillos. Hondo si no está construido, ficha si lo está, borde claro el elegido. Una flecha clara indica que se puede subir ya.
- **Plantas (`raid.rs`, `column`):** una columna de botones entre la lista de mapas y el plano, con la más alta arriba. El número es cuántas de tus misiones pasan por esa planta. Al elegir una, las marcas de las demás se apagan. Solo en los mapas donde cambia algo importante.
- **Plano de un sitio (Resort y Dorms):** un recuadro con su nombre en el mapa; al pulsarlo, el mismo dibujo de cerca, con la planta elegida en claro y lo demás apagado. Las cerraduras llevan su número sobre una placa oscura. Las primeras filas de la columna eligen mapa o sitio y las demás, la planta.
- **Guía de The Labyrinth (`labyrinth.rs`):** en la columna de la derecha, las cinco cámaras; la elegida se abre con sus pasos y miniaturas de la wiki, que crecen al pasar el ratón. Sus números van en círculos para no confundirlos con las misiones. En el plano, la ruta a The Way Up es azul y la de Ariadne's Path, dorada y a trazos, porque pide una llave.
- **Reloj (`show_clock`):** en la barra, a la izquierda de los iconos. La cifra es lo más grande y pasa a rojo en los últimos 5 minutos. Si cabe, delante va lo siguiente que se abre. Los avisos salen abajo, como los demás, y duran 20 segundos.
- **El jugador (`person`):** círculo verde con una punta hacia donde mira y «Tú» al lado. Va encima de todo.
- **Te conviene (`maps`, `advice`):** el mapa recomendado va el primero, separado por una línea. El motivo se lee encima de las misiones.
- **No vender (`items::later`):** los mismos iconos, en grupos por lo cerca que está la misión.
- **Nada de fotos en los planos:** lo que solo está en imágenes se dibuja como suelo y paredes (`images.rs`, `draw`).
- **Fila (`row_fill`):** línea fina al pie; relleno al pasar el ratón o elegirla.
- **Casilla (`check`):** marca algo como hecho con un clic. Siempre sale el aviso con Deshacer.
- **Contador (`stepper`, `sign`):** menos, cantidad y más.
- **Etiqueta (`tag`):** una condición, como Kappa.

- **Icono de la barra (`tool`, `Glyph`):** dibujo de línea de 2 px sin fondo; el nombre sale al pasar el ratón. El nivel va dentro de un galón y el idioma, dentro de un bocadillo. Con fondo de acento, pide atención (hay versión nueva).

## Motion

Las piezas están en `theme.rs`: `since`, `ease`, `pop`, `flip`, `glide` y `chase`.

- La pantalla entra desde el lado de su pestaña y el fondo de la pestaña elegida se desliza hasta ella.
- Al abrir un mapa aparece el plano y luego saltan las marcas, una tras otra. Los botones de zoom mueven la vista poco a poco.
- Marcar algo hecho lanza una onda; las barras y los puntos de nivel se llenan.
- **Todas acaban**, en menos de un segundo. En reposo la ventana no se redibuja, porque hay un juego al lado; con el reloj, una vez por segundo.
- «Quitar las animaciones», en Personaje, las deja en cero.

## Do's and Don'ts

- **Sí:** enseñar primero lo que falta y decir qué no se puede comprobar.
- **Sí:** acompañar cada color con una forma, un número o un texto.
- **Sí:** mantener a la vista el crédito de los planos.
- **No:** usar oro para decorar o destacar.
- **No:** usar la letra con remates en controles, cifras o textos largos.
- **No:** meter cada cosa en su propia ficha.
