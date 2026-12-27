# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(App de escritorio para Windows en Rust con egui. No es una web ni usa HTML; se registra como `web` porque es el valor del esquema para pantallas de ordenador.)

## Users

Un jugador de Escape from Tarkov con personaje de temporada. Lo tiene en un segundo monitor, a pantalla completa o casi, y lo consulta de un vistazo mientras juega o entre raids.

## Product Purpose

Decidir la próxima raid: elegir un mapa y ver juntos los objetivos pendientes ahí y lo que hay que llevar. También lleva la cuenta de misiones, objetos que guardar y hideout. Funciona bien si la respuesta se encuentra en segundos sin dejar de prestar atención al juego.

## Positioning

Local, sin cuenta ni servidor propio. Une la wiki oficial, que decide qué misiones están vigentes, con los datos estructurados de tarkov.dev, e incluye las misiones de temporada.

## Operating Context

Sesiones largas junto al juego. El progreso se marca con el ratón entre raids. Las temporadas terminan y el progreso empieza de cero.

## Capabilities and Constraints

- Misiones, objetos, árbol, hideout y novedades. Nombres siempre en inglés; las explicaciones de las misiones, en español o inglés.
- Todo se dibuja con egui: sin HTML, CSS ni JavaScript.
- Las guías de la wiki y las misiones de temporada solo están en inglés.
- Los costes de Ref's Builders los anota el usuario.
- Términos del juego: raid, encontrado en raid, NL (nivel de lealtad), alijo, hideout, PMC.

## Evidence on Hand

Retratos de comerciantes, iconos de objetos y de módulos (tarkov.dev); imágenes de las guías (wiki, CC BY-NC-SA).

## Product Principles

1. El mapa de la próxima raid es la primera pregunta.
2. Se lee de un vistazo y a distancia.
3. Marcar algo cuesta un clic y siempre se puede deshacer.
4. Lo que el programa no puede comprobar, lo dice.
