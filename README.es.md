<p align="center"><img src="logo/logo_128.png" alt="Logotipo de Midway of Madness Plus" width="96"></p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <b>Español</b> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh-CN.md">简体中文</a></p>

# Midway of Madness Plus

Un ayudante en vivo para el evento **Midway of Madness** de Dota 2. Sigue tu partida y te dice qué héroe elegir, qué
comprar en cada tienda y en qué orden, qué recompensa tomar y qué habilidad aprender. La aplicación lo dibuja sobre
el propio juego.

**[Descarga la última versión](https://github.com/umidsodikov/midway-of-madness-plus/releases/latest)**, descomprímela y abre
`Midway of Madness Plus v2.exe`. Windows 10/11, sin instalación.

[![ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/A3V32CX8CF)

![Compras marcadas en orden sobre la tienda de Dota](docs/screenshots/es/shop-marks.png)

*En las imágenes la aplicación está en español y Dota en inglés.*

## Funciones

### En la tienda
Las compras aparecen numeradas sobre la propia tienda de Dota: **COMPRAR 1, 2, 3**, en el orden que encaja con tu oro. Las
marcas son solo una imagen: los clics pasan al juego y desaparecen en cuanto se cierra la tienda.

- **Objetos enteros**: si hay que hacer clic en el icono grande de arriba, la marca está en ese icono. **ACABAR** significa
  que ya tienes las piezas.
- **FIJAR** una columna que querrás más tarde, y **RENOVAR** cuando ya no queda nada para tu equipamiento.
- Los **aumentos** solo se sugieren cuando valen su oro, con el objeto donde ponerlos cuando importa.
- **Sin adivinar**: un precio que no se puede leer con certeza lleva un **?**, no un mal consejo.

<img src="docs/screenshots/es/buy-next.png" alt="El mismo plan en la ventana, con lo que falta" width="560">

### Un equipamiento que puedes completar
Un equipamiento objetivo para tu héroe que cabe en el oro de una partida, cuánto falta para cada objeto y qué pieza va
después. Los objetos para el oro sobrante se muestran aparte.

**Más opciones** abre los demás objetos que puedes montar, con sus componentes. **Objetos ganadores del final** muestra con
qué frecuencia se ganaron las partidas públicas con cada objeto completo en tu héroe. Los caros parecen mejores, porque las
partidas ganadas duran más.

Haz clic en uno de esos objetos para ver cómo se construye. Señala cualquier objeto, aumento o recuerdo para ver qué hace.

<img src="docs/screenshots/es/target-build.png" alt="Equipamiento objetivo, objeto en construcción, extras y objetos del final" width="480">
<img src="docs/screenshots/es/more-options.png" alt="Más opciones: cada objeto con sus componentes" width="480">
<img src="docs/screenshots/es/late-game-items.png" alt="Un objeto del final: qué hace y cómo se construye" width="640">

### Elección de héroe
Los mejores héroes para el equipo que tienes, con el motivo, en la pantalla de elección y en la ventana. Los héroes que aún
necesitas para el logro suben en la lista.

<img src="docs/screenshots/es/hero-popup.png" alt="Los tres mejores héroes en la pantalla de elección" width="700">
<img src="docs/screenshots/es/pick-a-hero.png" alt="La lista más larga en la ventana" width="700">

### Recompensas
Qué elegir con Crumpy, los payasos y otros visitantes como Smitty, Ditto o Eggmund.

<img src="docs/screenshots/es/reward-popup.png" alt="La mejor recompensa está marcada" width="700">

### Habilidades, consejos del héroe y próximo jefe
Un pequeño aviso cuando tienes un punto de habilidad libre, el orden para los próximos niveles y qué ayuda contra el
próximo jefe.

<img src="docs/screenshots/es/skill-popup.png" alt="Aviso de habilidad junto al héroe" width="700">
<img src="docs/screenshots/es/skills-and-boss.png" alt="Consejos del héroe, orden de habilidades y próximo jefe" width="460">

### Tu equipo
En qué es bueno el equipo y qué le falta. Haz clic en un aliado en el juego y sus objetos aparecen
aquí. **El equipo ya tiene** marca solo las auras y los objetos de equipo, y también puedes marcarlos a mano. Lo marcado
no se te sugiere.

<img src="docs/screenshots/es/team.png" alt="Objetos de los aliados, lo que el equipo ya tiene y sus puntos fuertes" width="560">

### Todo en una ventana
Para un segundo monitor. También hay una ventana compacta con solo la próxima compra, habilidad y recompensa, y un panel
grande sobre el juego para quien tiene una sola pantalla.

<img src="docs/screenshots/es/main-window.png" alt="La ventana durante una partida" width="800">
<img src="docs/screenshots/es/compact-window.png" alt="La ventana compacta" width="320">

### Colección y logros
Las antigüedades y los Souvenirs se marcan cuando los consigues. Haz clic en una antigüedad para ver sus bonificaciones, su receta y los héroes
a los que les va bien. Señala un logro en Dota y se copia tu progreso, o añade una captura con **Añadir captura**. La aplicación siempre busca ganar: lo que
te falta solo va primero cuando es casi igual de bueno. **Mis estadísticas** muestra tus partidas
anteriores, solo a ti.

<img src="docs/screenshots/es/collection.png" alt="Antigüedades y Souvenirs" width="700">
<img src="docs/screenshots/es/achievements.png" alt="Progreso de los logros" width="700">

### Última partida
Cuando no hay ninguna partida en curso, la ventana muestra cómo fue la última: duración, muertes, oro, qué salió bien, qué
salió mal y cada tienda. El valor de tus objetos se compara con partidas públicas de la misma dificultad.

<img src="docs/screenshots/es/last-run.png" alt="La última partida" width="800">

### Idiomas
La aplicación está en español, inglés, ruso, portugués de Brasil y chino simplificado, con los nombres oficiales de Dota. El idioma se toma de
Dota y se puede cambiar en **Ajustes > Idioma**. Para leer Dota también existe la opción de español de Latinoamérica.

La aplicación lee los textos de Dota en la pantalla, así que el idioma de Dota también importa:

| Idioma de Dota | Lectura de la pantalla |
|---|---|
| Inglés | probada con capturas de partidas reales |
| Español, ruso, portugués de Brasil | nueva: probada solo con capturas en las que se cambiaron las palabras inglesas por las de Dota, todavía no en una partida real |
| Chino simplificado | nueva: probada de la misma forma, todavía no en una partida real. Aparece un **?** en lugar del precio algo más a menudo |

**¿Juegas a Dota en ruso o en chino?** La aplicación necesita el reconocimiento de texto de Windows en ese idioma. Un Windows
en el mismo idioma suele tenerlo ya. Si no, abre la configuración de Windows, **Hora e idioma > Idioma y región** (**Idioma**
en Windows 10), elige **Agregar un idioma** y añade **ruso** o **chino (simplificado, China)**. No hace falta cambiar el
idioma de Windows. Si falta, la aplicación avisa y tiene un botón que abre esa configuración.

Si algo se lee mal, [avísanos](https://github.com/umidsodikov/midway-of-madness-plus/issues) con una captura. Mientras tanto
puedes jugar a Dota en inglés y dejar la aplicación en español.

### Ajustes
Cada función tiene su propio interruptor.

<img src="docs/screenshots/es/settings.png" alt="Ajustes" width="800">

### Aprende de partidas reales
Los objetos, Souvenirs, aumentos, héroes y equipos enteros se clasifican con cientos de miles de partidas públicas del
evento, ganadas y perdidas, y las más difíciles cuentan más. La mayoría viene de
[DC Build Brain](https://github.com/madonchik123/dc-build-brain), que lee repeticiones públicas y comparte los resultados. La
aplicación descarga sola los datos nuevos.

**Ninguna guía gana todas las partidas.** La aplicación sigue lo que más ganó en partidas públicas. Esta tabla muestra con
qué frecuencia ganaron allí. Esos jugadores no usaban esta aplicación, y los buenos jugadores quizá también eligen mejor,
así que indica qué esperar y no es una promesa.

| Dificultad | Victorias en todas las partidas | Victorias de quienes llegaron al jefe final | Lo mismo, con las elecciones mejor valoradas |
|---|---|---|---|
| Payaso | 76 % | 85 % | 95 % |
| Bromista | 69 % | 82 % | 93 % |
| Bufón | 43 % | 62 % | 79 % |
| Arlequín | 21 % | 43 % | 60 % |
| Rey Marioneta | 35 % | 57 % | 74 % |
| Demencia (6) | 21 % | 40 % | 59 % |
| Nivel 7 | 20 % | 37 % | 52 % |
| Nivel 8 o más | 28 % | 46 % | 65 % |

Las «elecciones mejor valoradas» son el 20 % de jugadores cuyos objetos, Souvenirs y aumentos puntúa más alto el modelo,
comparados con jugadores del mismo héroe, dificultad y oro parecido. Medido en partidas de las que el modelo no aprendió.

## Lo que no hace

Dota no da a las aplicaciones tu progreso en el evento, así que la aplicación no puede cargarlo todo por sí sola:

- **Los logros no se sincronizan solos.** Abre en Dota la pantalla de logros del evento y pasa el ratón por un logro: la aplicación
  copia el progreso del recuadro que aparece. También sirve una captura con la lista abierta. Repítelo para actualizarlo.
- **Tu colección no se carga al iniciar por primera vez.** Pasa el ratón por los logros de antigüedades y de Souvenirs para copiar lo
  que ya tienes, o márcalos con un clic en la aplicación.
- **Faltan las partidas anteriores al uso de la aplicación.** **Mis estadísticas** solo muestra partidas en las que estaba abierta.
- **Las antigüedades y los Souvenirs nuevos solo se registran con la aplicación abierta.** Un Souvenir cuenta tras vencer al primer jefe.
- **Puede pasar algo por alto**, porque los logros y los Souvenirs se leen de la pantalla. Además, dos parejas de Souvenirs tienen
  exactamente la misma imagen, así que alguna vez tendrás que marcar uno a mano.

## Configuración

1. Descarga el zip desde [Releases](https://github.com/umidsodikov/midway-of-madness-plus/releases/latest) y descomprímelo.
2. Abre **`Midway of Madness Plus v2.exe`**. La ventana «Configuración» muestra qué falta, con un botón junto a cada punto.
3. Dota necesita un parámetro de lanzamiento o no envía datos de la partida. En Steam: **Biblioteca** > clic derecho en
   **Dota 2** > **Propiedades** > **Parámetros de lanzamiento**, y añade `-gamestateintegration`. Después reinicia Dota.
4. En los ajustes de vídeo de Dota elige **Ventana sin bordes**, para que las marcas se vean encima.

Después, simplemente juega. Tu héroe y tu partida se detectan solos.

**¿Vienes de una versión anterior?** Pon la carpeta `v2` descomprimida dentro de la carpeta del programa antiguo antes del
primer inicio. Tu colección, tus logros y tus partidas anteriores se copian, y los archivos antiguos quedan como están.
Cierra antes el programa antiguo: con los dos abiertos, las marcas salen dos veces.

| Teclas | Efecto |
|---|---|
| Ctrl+Alt+M | mostrar u ocultar marcas |
| Ctrl+Alt+K | mostrar u ocultar el panel grande |
| Ctrl+Alt+J | leer la tienda otra vez |

Puedes cambiar las teclas en Ajustes. Si otro programa ya usa una, la ventana lo indica.

## Linux

Es nueva y todavía no se ha probado en una partida real: se probó en X11, GNOME, KDE Plasma y sway con capturas de tiendas reales.
[Cuéntanos](https://github.com/umidsodikov/midway-of-madness-plus/issues) qué funciona y qué no.

1. Descarga el archivo `linux` de [Releases](https://github.com/umidsodikov/midway-of-madness-plus/releases/latest), descomprímelo e inicia `./midway-of-madness-plus` en una terminal.
   `./add-to-menu.sh` lo añade al menú de programas.
2. En Steam, pon como parámetros de lanzamiento de Dota `SDL_VIDEO_DRIVER=x11 %command% -gamestateintegration`. En escritorios Wayland, sin la primera parte no se pueden dibujar las marcas sobre Dota.
3. En la ventana de configuración pulsa el botón junto al archivo de Dota, reinicia Dota y elige la ventana sin bordes en sus ajustes de vídeo.

La ventana se abre en Chrome, Chromium, Brave, Vivaldi o Edge sin pestañas, o si no en tu navegador habitual. En Steam Deck solo
funciona en el modo escritorio. Para leer Dota en ruso o chino no hace falta instalar nada más aquí.

## Preguntas frecuentes

**¿Es seguro?** Solo usa lo que Dota envía por la Game State Integration oficial de Valve y lo que se ve en tu pantalla. No
lee la memoria del juego, no inyecta nada y no hace clic ni escribe por ti.

**No muestra datos de la partida.** Revisa el parámetro del paso 3 y reinicia Dota. **Ajustes > Comprobar la configuración**
muestra qué paso falta. La aplicación solo escucha en tu propio PC (`localhost:3040`).

**No se ven las marcas.** Pon Dota en «Ventana sin bordes» y revisa **Marcas en la tienda de Dota** en Ajustes.

**No se inicia.** Necesita Microsoft Edge WebView2, que ya está en la mayoría de los PC con Windows 10/11.

**Windows avisa de un editor desconocido.** El programa no está firmado. Todo el código fuente está aquí si prefieres
compilarlo.

**¿Dónde están mis datos?** En la carpeta `data`, junto al programa. Para actualizar, reemplaza el programa y conserva esa
carpeta.

## Para desarrolladores

La estructura del proyecto y cómo compilarlo están en inglés: [For developers](README.md#for-developers).

## Apoyar

La aplicación es gratis. Si te ayuda, puedes apoyarla en Ko-fi, con el botón o escaneando el código.

[![ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/A3V32CX8CF)

<a href="https://ko-fi.com/A3V32CX8CF"><img src="docs/support-qr.png" alt="Código QR que abre la página de Ko-fi" width="160"></a>

## Créditos

- **[DC Build Brain](https://github.com/madonchik123/dc-build-brain)**, de madonchik123: la fuente principal de los datos de
  partidas de los que aprende la aplicación. Gracias por compartirlos.
- [OpenDota](https://www.opendota.com): datos públicos de partidas.
- [Midway of Madness wiki](https://midway-of-madness-wiki.pages.dev/): objetos, Souvenirs, aumentos e imágenes.

Sin relación con Valve ni respaldo suyo. Dota 2 es una marca registrada de Valve Corporation.

## Licencia

[MIT](LICENSE). Los archivos del cargador de WebView2 en `src/vendor-wv` son de Microsoft y conservan su propia licencia.
