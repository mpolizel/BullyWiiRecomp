//! The launcher's and the settings menu's own words in the game's other languages.
//!
//! Every line of text the look draws, measures or wraps goes through [`Words::say`]: in English it
//! is left as it is, and in French or Spanish it is looked up in [`WORDS`], whole, or else as a
//! text with a value or two in it (a template such as `"{} fps"`, whose values are looked up in
//! turn, so a device or setting named in a sentence is said in the language too). What the table
//! does not have stays English: names (of songs, devices, upscalers, headsets), paths, and what
//! only a log or a file holds. The words are the port's own, not the game's: the game's message
//! text never comes into the repository. The game's message font has every letter they use.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use sb4_settings::Language;

/// The words in their languages: (English, French, Spanish). A `{...}` is a value put in where
/// the English has it; a translation has as many, in the same order.
pub const WORDS: &[(&str, &str, &str)] = &[
    // Pages, tabs and the buttons at the foot.
    ("Display", "Affichage", "Pantalla"),
    ("Graphics", "Graphismes", "Gráficos"),
    ("Audio", "Audio", "Audio"),
    ("Controls", "Commandes", "Controles"),
    ("Game", "Jeu", "Juego"),
    ("VR", "RV", "RV"),
    ("Change", "Changer", "Cambiar"),
    ("Menu", "Menu", "Menú"),
    ("Select", "Choisir", "Elegir"),
    ("Back", "Retour", "Atrás"),
    ("Move", "Déplacer", "Mover"),
    ("Saved", "Enregistré", "Guardado"),
    ("Reset This Page", "Réinitialiser cette page", "Restablecer esta página"),
    ("Done", "Terminé", "Listo"),
    ("Resume", "Reprendre", "Continuar"),
    ("Restart Game", "Redémarrer le jeu", "Reiniciar el juego"),
    ("Quit Game", "Quitter le jeu", "Salir del juego"),
    ("On", "Oui", "Sí"),
    ("Off", "Non", "No"),
    ("OK", "OK", "Aceptar"),
    ("Press...", "Appuyez...", "Pulsa..."),
    ("Auto", "Auto", "Auto"),
    ("Automatic", "Automatique", "Automático"),
    ("Custom", "Personnalisé", "Propio"),
    ("Clear", "Effacer", "Borrar"),
    ("Browse", "Parcourir", "Examinar"),
    // VR.
    ("VR theater", "Cinéma RV", "Cine RV"),
    ("VR mode", "Mode RV", "Modo RV"),
    (
        "Plays in your headset (SteamVR or Meta Link) on a big screen, in the game's own 16:9.",
        "Se joue dans votre casque (SteamVR ou Meta Link) sur un grand écran, dans le 16:9 du jeu.",
        "Se juega en tu visor (SteamVR o Meta Link) en una pantalla grande, en el 16:9 del juego.",
    ),
    ("Place", "Lieu", "Lugar"),
    (
        "You sit in the world map's own scenery, moving with its own animations.",
        "Vous êtes assis dans le décor de la carte du monde, avec ses propres animations.",
        "Te sientas en el paisaje del mapa del mundo, con sus propias animaciones.",
    ),
    ("Screen", "Écran", "Pantalla"),
    ("Width", "Largeur", "Anchura"),
    ("{v:.1} m  ({fills:.0}° of your view)", "{v:.1} m  ({fills:.0}° de la vue)", "{v:.1} m  ({fills:.0}° de la vista)"),
    ("Distance", "Distance", "Distancia"),
    ("{v:.2} m away", "à {v:.2} m", "a {v:.2} m"),
    ("Curve", "Courbure", "Curvatura"),
    ("Position", "Position", "Posición"),
    ("Recenter", "Recentrer", "Recentrar"),
    (
        "Puts the screen in front of where you are looking. In the game, hold both grips for a second.",
        "Place l'écran devant votre regard. En jeu, maintenez les deux gâchettes latérales une seconde.",
        "Pone la pantalla delante de donde miras. En el juego, mantén los dos gatillos laterales un segundo.",
    ),
    ("Headset", "Casque", "Visor"),
    ("Resolution per eye", "Résolution par œil", "Resolución por ojo"),
    (
        "Auto follows the size the runtime recommends per eye: SteamVR's resolution setting, or Meta Link's.",
        "Auto suit la taille recommandée par œil : le réglage de résolution de SteamVR ou de Meta Link.",
        "Auto sigue el tamaño recomendado por ojo: el ajuste de resolución de SteamVR o de Meta Link.",
    ),
    ("The screen is now in front of where you are looking.", "L'écran est maintenant devant votre regard.", "La pantalla está ahora delante de donde miras."),
    (
        "Recentering works while the game is running in VR.",
        "Le recentrage fonctionne pendant que le jeu tourne en RV.",
        "El recentrado funciona mientras el juego se ejecuta en RV.",
    ),
    ("Flat", "Plat", "Plana"),
    ("Slight", "Légère", "Ligera"),
    ("Curved", "Courbe", "Curva"),
    ("Strong", "Forte", "Fuerte"),
    ("Around you", "Tout autour", "A tu alrededor"),
    ("World 1", "Monde 1", "Mundo 1"),
    ("World 2", "Monde 2", "Mundo 2"),
    ("World 3", "Monde 3", "Mundo 3"),
    ("World 4", "Monde 4", "Mundo 4"),
    ("World 5", "Monde 5", "Mundo 5"),
    ("World 6", "Monde 6", "Mundo 6"),
    ("World S", "Monde S", "Mundo S"),
    ("Starship Mario", "Vaisseau Mario", "Nave Mario"),
    // Game page.
    ("Window", "Fenêtre", "Ventana"),
    ("In the background", "En arrière-plan", "En segundo plano"),
    (
        "The game goes on, with its sound, while another window is in use.",
        "Le jeu continue, avec le son, pendant qu'une autre fenêtre est utilisée.",
        "El juego sigue, con sonido, mientras se usa otra ventana.",
    ),
    (
        "The game holds still while another window is in use.",
        "Le jeu s'arrête pendant qu'une autre fenêtre est utilisée.",
        "El juego se detiene mientras se usa otra ventana.",
    ),
    (
        "The game goes on without its sound while another window is in use.",
        "Le jeu continue, sans le son, pendant qu'une autre fenêtre est utilisée.",
        "El juego sigue, sin sonido, mientras se usa otra ventana.",
    ),
    ("Language", "Langue", "Idioma"),
    ("Game language", "Langue du jeu", "Idioma del juego"),
    ("Start", "Démarrage", "Inicio"),
    ("Skip opening warnings", "Passer les avertissements", "Saltar avisos iniciales"),
    ("Widen the picture", "Élargir l'image", "Ensanchar la imagen"),
    ("The engine widens what the game draws: the world is seen further to the sides, the HUD stays in the middle. The game may leave things out at the edges.", "Le moteur élargit ce que dessine le jeu : on voit le monde plus loin sur les côtés, l'interface reste au milieu. Le jeu peut omettre des éléments sur les bords.", "El motor ensancha lo que dibuja el juego: el mundo se ve más allá por los lados y la interfaz queda en el centro. El juego puede omitir cosas en los bordes."),
    ("The game starts past the Wii Remote strap reminder and its other warnings.", "Le jeu démarre après le rappel de la dragonne de la Wiimote et ses autres avertissements.", "El juego empieza tras el aviso de la correa del mando de Wii y sus otros avisos."),
    ("This changes the next time the game starts.", "Le changement prendra effet au prochain démarrage du jeu.", "El cambio se aplicará la próxima vez que se inicie el juego."),
    (
        "The language changes the next time the game starts.",
        "La langue change au prochain démarrage du jeu.",
        "El idioma cambia la próxima vez que se inicie el juego.",
    ),
    ("Text", "Texte", "Texto"),
    ("Text speed", "Vitesse du texte", "Velocidad del texto"),
    ("How fast the words appear when someone talks.", "La vitesse d'affichage des mots quand quelqu'un parle.", "Lo rápido que aparecen las palabras cuando alguien habla."),
    ("Discord", "Discord", "Discord"),
    ("Discord status", "Statut Discord", "Estado de Discord"),
    (
        "Your Discord shows the level you are in, your stars and your lives, while the game runs.",
        "Votre Discord affiche le niveau où vous êtes, vos étoiles et vos vies, pendant que le jeu tourne.",
        "Tu Discord muestra el nivel en el que estás, tus estrellas y tus vidas mientras el juego está en marcha.",
    ),
    (
        "This build has no Discord application yet, so nothing is shown on Discord.",
        "Cette version n'a pas encore d'application Discord : rien n'est affiché sur Discord.",
        "Esta versión aún no tiene aplicación de Discord, así que no se muestra nada en Discord.",
    ),
    ("Fast-forward", "Avance rapide", "Avance rápido"),
    ("Speed", "Vitesse", "Velocidad"),
    (
        "Held, the game runs that much faster: through cutscenes, text and anything else.",
        "Maintenu, le jeu va d'autant plus vite : cinématiques, texte et tout le reste.",
        "Mientras se mantiene, el juego va así de rápido: escenas, texto y todo lo demás.",
    ),
    (
        "In a headset, hold the left controller's stick down.",
        "Dans un casque, maintenez le stick de la manette gauche enfoncé.",
        "Con un visor, mantén pulsado el stick del mando izquierdo.",
    ),
    ("Hold on the keyboard", "Maintenir au clavier", "Mantener en el teclado"),
    ("Hold on the gamepad", "Maintenir sur la manette", "Mantener en el mando"),
    ("Not bound", "Non attribué", "Sin asignar"),
    ("Normal", "Normale", "Normal"),
    ("Fast", "Rapide", "Rápida"),
    // Upscalers and frame generation.
    (
        "While DLSS is on, NVIDIA's driver updater runs at each start and contacts NVIDIA.",
        "Avec DLSS, l'outil de mise à jour de NVIDIA s'exécute à chaque démarrage et contacte NVIDIA.",
        "Con DLSS, el actualizador de NVIDIA se ejecuta en cada inicio y contacta con NVIDIA.",
    ),
    (
        "While DLSS is on, NVIDIA's driver updater runs at each start; it contacts NVIDIA where the system's NGX configuration allows it.",
        "Avec DLSS, l'outil de mise à jour de NVIDIA s'exécute à chaque démarrage ; il contacte NVIDIA là où la configuration NGX du système le permet.",
        "Con DLSS, el actualizador de NVIDIA se ejecuta en cada inicio; contacta con NVIDIA donde la configuración NGX del sistema lo permite.",
    ),
    (
        "Needs NVIDIA's kit (`sb4 build --dlss` fetches it) and an NVIDIA RTX card: drawn without it.",
        "Nécessite le kit de NVIDIA (`sb4 build --dlss` le télécharge) et une carte NVIDIA RTX : dessiné sans.",
        "Necesita el kit de NVIDIA (`sb4 build --dlss` lo descarga) y una tarjeta NVIDIA RTX: se dibuja sin él.",
    ),
    (
        "XeSS's kit is a Windows program: here the game is drawn without it.",
        "Le kit de XeSS est un programme Windows : ici, le jeu est rendu sans.",
        "El kit de XeSS es un programa de Windows: aquí el juego se dibuja sin él.",
    ),
    (
        "Needs NVIDIA's kit (`sb4 build --dlss` fetches it) and an NVIDIA RTX card: shown without it.",
        "Nécessite le kit de NVIDIA (`sb4 build --dlss` le télécharge) et une carte NVIDIA RTX : affiché sans.",
        "Necesita el kit de NVIDIA (`sb4 build --dlss` lo descarga) y una tarjeta NVIDIA RTX: se muestra sin él.",
    ),
    (
        "Its kit was not fetched (`sb4 build --fsr` fetches it): shown without it.",
        "Son kit n'a pas été téléchargé (`sb4 build --fsr` le télécharge) : affiché sans.",
        "Su kit no se ha descargado (`sb4 build --fsr` lo descarga): se muestra sin él.",
    ),
    (
        "XeSS's and DLSS's kits are Windows programs: here the game is drawn without them.",
        "Les kits de XeSS et de DLSS sont des programmes Windows : ici, le jeu est rendu sans eux.",
        "Los kits de XeSS y de DLSS son programas de Windows: aquí el juego se dibuja sin ellos.",
    ),
    (
        "FSR here is the game's own version of AMD's upscaler (AMD's source, MIT licence): nothing to download. AMD's own program, where it is fetched, is used instead.",
        "Ici, FSR est la version du jeu de la mise à l'échelle d'AMD (source d'AMD, licence MIT) : rien à télécharger. Le programme d'AMD, là où il est téléchargé, est utilisé à la place.",
        "Aquí, FSR es la versión propia del juego del escalador de AMD (código de AMD, licencia MIT): nada que descargar. El programa de AMD, donde se ha descargado, se usa en su lugar.",
    ),
    (
        "FSR here is the game's own version of AMD's upscaler (AMD's source, MIT licence): nothing to download.",
        "Ici, FSR est la version du jeu de la mise à l'échelle d'AMD (source d'AMD, licence MIT) : rien à télécharger.",
        "Aquí, FSR es la versión propia del juego del escalador de AMD (código de AMD, licencia MIT): nada que descargar.",
    ),
    (
        "FSR here is the game's own version of AMD's upscaler (AMD's source, MIT licence): nothing to download. On a Mac, Apple MetalFX is much faster.",
        "Ici, FSR est la version du jeu de la mise à l'échelle d'AMD (source d'AMD, licence MIT) : rien à télécharger. Sur un Mac, Apple MetalFX est bien plus rapide.",
        "Aquí, FSR es la versión propia del juego del escalador de AMD (código de AMD, licencia MIT): nada que descargar. En un Mac, Apple MetalFX es mucho más rápido.",
    ),
    (
        "MetalFX needs a MoltenVK that hands over its Metal objects (VK_EXT_metal_objects): drawn without it.",
        "MetalFX a besoin d'un MoltenVK qui fournit ses objets Metal (VK_EXT_metal_objects) : rendu sans.",
        "MetalFX necesita un MoltenVK que entregue sus objetos Metal (VK_EXT_metal_objects): se dibuja sin él.",
    ),
    (
        "MetalFX is Apple's, part of macOS: here the game is drawn without it.",
        "MetalFX est d'Apple et fait partie de macOS : ici, le jeu est rendu sans.",
        "MetalFX es de Apple y forma parte de macOS: aquí el juego se dibuja sin él.",
    ),
    (
        "This graphics card cannot run the game's own FSR (it cannot write 16-bit images from compute shaders): drawn without it.",
        "Cette carte graphique ne peut pas exécuter le FSR du jeu (elle ne sait pas écrire d'images 16 bits depuis des shaders de calcul) : rendu sans.",
        "Esta tarjeta gráfica no puede ejecutar el FSR propio del juego (no sabe escribir imágenes de 16 bits desde shaders de cálculo): se dibuja sin él.",
    ),
    (
        "Frame generation's kits are Windows programs: here the game is shown without it.",
        "Les kits de génération d'images sont des programmes Windows : ici, le jeu est affiché sans.",
        "Los kits de generación de fotogramas son programas de Windows: aquí el juego se muestra sin ella.",
    ),
    (
        "The upscaler's kit is not there, so neither is frame generation: shown without it.",
        "Le kit de mise à l'échelle manque, donc la génération d'images aussi : affiché sans.",
        "Falta el kit del escalador, así que también la generación de fotogramas: se muestra sin ella.",
    ),
    (
        "Needs an upscaler: it makes its pictures from what the upscaler is given.",
        "Nécessite une mise à l'échelle : ses images viennent de ce qu'elle reçoit.",
        "Necesita un escalador: crea sus imágenes a partir de lo que recibe el escalador.",
    ),
    (
        "DLSS frame generation works with the DLSS upscaler: shown without it.",
        "La génération d'images DLSS fonctionne avec la mise à l'échelle DLSS : affiché sans.",
        "La generación de fotogramas DLSS funciona con el escalador DLSS: se muestra sin ella.",
    ),
    (
        "FSR frame generation works with the FSR or XeSS upscaler: shown without it.",
        "La génération d'images FSR fonctionne avec la mise à l'échelle FSR ou XeSS : affiché sans.",
        "La generación de fotogramas FSR funciona con el escalador FSR o XeSS: se muestra sin ella.",
    ),
    (
        "Makes a picture between each two the game draws, so the screen shows twice as many (NVIDIA RTX 40 cards and newer). Frame interpolation is off with it, and Reflex on.",
        "Crée une image entre chaque paire que dessine le jeu : l'écran en montre deux fois plus (cartes NVIDIA RTX 40 et plus récentes). L'interpolation est alors désactivée, et Reflex activé.",
        "Crea una imagen entre cada dos que dibuja el juego: la pantalla muestra el doble (tarjetas NVIDIA RTX 40 y posteriores). La interpolación se desactiva con ella, y Reflex se activa.",
    ),
    (
        "Makes a picture between each two the game draws, so the screen shows twice as many. Frame interpolation is off with it.",
        "Crée une image entre chaque paire que dessine le jeu : l'écran en montre deux fois plus. L'interpolation est alors désactivée.",
        "Crea una imagen entre cada dos que dibuja el juego: la pantalla muestra el doble. La interpolación se desactiva con ella.",
    ),
    // Bindings.
    (
        "F2, F3, F4 and F12 are the game's own keys: choose another",
        "F2, F3, F4 et F12 sont des touches du jeu : choisissez-en une autre",
        "F2, F3, F4 y F12 son teclas del juego: elige otra",
    ),
    (
        "That was the fast-forward key: fast-forward is now unbound on the keyboard",
        "C'était la touche d'avance rapide : l'avance rapide n'a plus de touche au clavier",
        "Era la tecla de avance rápido: el avance rápido ya no tiene tecla en el teclado",
    ),
    (
        "That was the fast-forward button: fast-forward is now unbound on the gamepad",
        "C'était le bouton d'avance rapide : l'avance rapide n'a plus de bouton sur la manette",
        "Era el botón de avance rápido: el avance rápido ya no tiene botón en el mando",
    ),
    ("That was one of {}'s inputs: it keeps its other one", "C'était une des commandes de « {} » : elle garde l'autre", "Era uno de los controles de «{}»: conserva el otro"),
    ("That was {}'s input: {} is now unbound", "C'était la commande de « {} » : « {} » n'en a plus", "Era el control de «{}»: «{}» queda sin asignar"),
    (
        "That is {}'s input: choose another, or free it on the Controls page",
        "C'est la commande de « {} » : choisissez-en une autre, ou libérez-la dans la page Commandes",
        "Es el control de «{}»: elige otro, o libéralo en la página Controles",
    ),
    ("Press a key or a mouse button", "Appuyez sur une touche ou un bouton de la souris", "Pulsa una tecla o un botón del ratón"),
    ("Cancels by itself in {left} s", "Annulation automatique dans {left} s", "Se cancela solo en {left} s"),
    ("Press a button, or push a stick or trigger", "Appuyez sur un bouton, ou poussez un stick ou une gâchette", "Pulsa un botón, o mueve un stick o un gatillo"),
    (
        "Cancels by itself in {left} s, or click anywhere",
        "Annulation automatique dans {left} s, ou cliquez n'importe où",
        "Se cancela solo en {left} s, o haz clic en cualquier sitio",
    ),
    ("Binding: Fast-forward", "Attribution : Avance rapide", "Asignación: Avance rápido"),
    ("Binding: {}", "Attribution : {}", "Asignación: {}"),
    ("Bindings", "Attributions", "Asignaciones"),
    (
        "Each action takes two inputs on each device: either one does it.",
        "Chaque action a deux commandes par appareil : l'une ou l'autre suffit.",
        "Cada acción admite dos controles en cada dispositivo: cualquiera de los dos sirve.",
    ),
    (
        "Choose one, then press the key or button to use. Right-click one to clear it.",
        "Choisissez-en une, puis appuyez sur la touche ou le bouton voulu. Clic droit pour l'effacer.",
        "Elige uno y pulsa la tecla o el botón que quieras. Clic derecho para borrarlo.",
    ),
    ("Gamepad ({})", "Manette ({})", "Mando ({})"),
    ("Action", "Action", "Acción"),
    ("Keyboard and mouse", "Clavier et souris", "Teclado y ratón"),
    ("keyboard and mouse", "clavier et souris", "teclado y ratón"),
    ("Nothing on the {device} does: {}", "Rien sur {device} ne fait : {}", "Nada en {device} hace: {}"),
    ("Swap A and B", "Inverser A et B", "Intercambiar A y B"),
    ("Reset Keyboard and Mouse", "Réinitialiser clavier et souris", "Restablecer teclado y ratón"),
    ("Reset Gamepad", "Réinitialiser la manette", "Restablecer el mando"),
    ("Gamepad", "Manette", "Mando"),
    ("Keyboard", "Clavier", "Teclado"),
    ("No gamepad connected", "Aucune manette connectée", "No hay ningún mando conectado"),
    ("Left stick", "Stick gauche", "Stick izquierdo"),
    ("Right stick", "Stick droit", "Stick derecho"),
    // Display.
    ("Window mode", "Mode de fenêtre", "Modo de ventana"),
    (
        "The window mode changes the next time the game starts.",
        "Le mode de fenêtre change au prochain démarrage du jeu.",
        "El modo de ventana cambia la próxima vez que se inicie el juego.",
    ),
    ("Monitor", "Moniteur", "Monitor"),
    ("{} x {}  (desktop)", "{} x {}  (bureau)", "{} x {}  (escritorio)"),
    ("Window width", "Largeur de fenêtre", "Ancho de ventana"),
    ("Window height", "Hauteur de fenêtre", "Alto de ventana"),
    ("Picture", "Image", "Imagen"),
    ("Aspect ratio", "Format d'image", "Relación de aspecto"),
    ("Screen mode", "Mode d'écran", "Modo de pantalla"),
    ("Window size", "Taille de la fenêtre", "Tamaño de la ventana"),
    ("Other size", "Autre taille", "Otro tamaño"),
    ("Ratio", "Rapport", "Proporción"),
    ("Other", "Autre", "Otro"),
    ("Frames a second", "Images par seconde", "Imágenes por segundo"),
    ("Colour depth", "Profondeur de couleur", "Profundidad de color"),
    ("Resolution and smoothing", "Résolution et lissage", "Resolución y suavizado"),
    ("Render resolution", "Résolution de rendu", "Resolución de renderizado"),
    ("Your own", "Au choix", "A tu gusto"),
    ("Your own size", "Taille au choix", "Tamaño a tu gusto"),
    ("{} x {}  (desktop), at the desktop's rate", "{} x {}  (bureau), à la fréquence du bureau", "{} x {}  (escritorio), a la frecuencia del escritorio"),
    ("{} x {}, at the desktop's rate", "{} x {}, à la fréquence du bureau", "{} x {}, a la frecuencia del escritorio"),
    ("{} x {}  at {} Hz", "{} x {}  à {} Hz", "{} x {}  a {} Hz"),
    ("The window covers the whole monitor: {} x {}.", "La fenêtre couvre tout l'écran : {} x {}.", "La ventana cubre todo el monitor: {} x {}."),
    ("{}  {}%  ({} x {})", "{}  {} %  ({} x {})", "{}  {}%  ({} x {})"),
    ("Drawn at {} x {}, shown at {} x {}.", "Dessiné en {} x {}, affiché en {} x {}.", "Dibujado a {} x {}, mostrado a {} x {}."),
    (
        "The game is drawn smaller and the upscaler builds the window's picture from it and the ones before. It is the anti-aliasing too.",
        "Le jeu est dessiné plus petit et la mise à l'échelle construit l'image de la fenêtre à partir de celle-ci et des précédentes. Elle fait aussi l'anticrénelage.",
        "El juego se dibuja más pequeño y el escalador construye la imagen de la ventana a partir de ella y de las anteriores. También hace de antialiasing.",
    ),
    (
        "Above 100% the game is drawn larger than the window and shrunk to it: finer, and slower.",
        "Au-delà de 100 %, le jeu est dessiné plus grand que la fenêtre puis réduit : plus fin, et plus lent.",
        "Por encima del 100%, el juego se dibuja más grande que la ventana y se reduce a ella: más fino, y más lento.",
    ),
    (
        "The aspect ratio changes the next time the game starts.",
        "Le format d'image change au prochain démarrage du jeu.",
        "La relación de aspecto cambia la próxima vez que se inicie el juego.",
    ),
    (
        "This game is shown at 16:9 for now: it does not draw a wider picture yet.",
        "Ce jeu est affiché en 16:9 pour l'instant : il ne dessine pas encore d'image plus large.",
        "Este juego se muestra en 16:9 por ahora: aún no dibuja una imagen más ancha.",
    ),
    ("HUD placement", "Position du HUD", "Posición del HUD"),
    ("HDR", "HDR", "HDR"),
    ("Light the game adds to light is shown brighter than white.", "La lumière que le jeu ajoute à la lumière est plus vive que le blanc.", "La luz que el juego suma a la luz se muestra más brillante que el blanco."),
    ("The picture is shown as an ordinary screen shows it.", "L'image est affichée comme sur un écran ordinaire.", "La imagen se muestra como en una pantalla normal."),
    ("HDR changes the next time the game starts.", "Le HDR change au prochain démarrage du jeu.", "El HDR cambia la próxima vez que se inicie el juego."),
    ("Glow strength", "Force des lueurs", "Brillo"),
    (
        "Glows, sparkles and flames in the 3D scenes: 100% is as the game draws them.",
        "Lueurs, étincelles et flammes des scènes 3D : 100 % est tel que le jeu les dessine.",
        "Brillos, destellos y llamas en las escenas 3D: 100 % es como el juego los dibuja.",
    ),
    ("Calibration", "Calibrage", "Calibración"),
    ("Calibrate HDR", "Calibrer le HDR", "Calibrar el HDR"),
    (
        "The test pictures can be shown once the game has started with HDR on.",
        "Les mires s'affichent une fois le jeu lancé avec le HDR activé.",
        "Las imágenes de prueba se muestran cuando el juego se inicia con el HDR activado.",
    ),
    ("8-bit: the console's picture, as it always was.", "8 bits : l'image de la console, comme toujours.", "8 bits: la imagen de la consola, como siempre."),
    (
        "10-bit: drawn finer, so skies and glows shade without steps.",
        "10 bits : plus fin, les ciels et les lueurs se dégradent sans paliers.",
        "10 bits: más fino, los cielos y brillos se degradan sin escalones.",
    ),
    (
        "The colour depth changes the next time the game starts.",
        "La profondeur de couleur change au prochain démarrage du jeu.",
        "La profundidad de color cambia la próxima vez que se inicie el juego.",
    ),
    ("Preview", "Aperçu", "Vista previa"),
    ("{} x {} screen, {:.2}:1 picture", "Écran {} x {}, image {:.2}:1", "Pantalla {} x {}, imagen {:.2}:1"),
    ("{} x {} screen, {:.2}:1 picture fills the screen", "Écran {} x {}, l'image {:.2}:1 remplit l'écran", "Pantalla de {} x {}, la imagen {:.2}:1 llena la pantalla"),
    ("{} x {} screen, {:.2}:1 picture, bars above and below", "Écran {} x {}, image {:.2}:1, bandes en haut et en bas", "Pantalla {} x {}, imagen {:.2}:1, franjas arriba y abajo"),
    ("{} x {} screen, {:.2}:1 picture, bars at the sides", "Écran {} x {}, image {:.2}:1, bandes sur les côtés", "Pantalla {} x {}, imagen {:.2}:1, franjas a los lados"),
    ("HUD stays inside the centre 16:9 area", "Le HUD reste dans la zone 16:9 du centre", "El HUD se queda en la zona 16:9 central"),
    ("HUD is anchored to the picture's edges", "Le HUD suit les bords de l'image", "El HUD se ancla a los bordes de la imagen"),
    ("Windowed", "Fenêtré", "En ventana"),
    ("Borderless", "Sans bordure", "Sin bordes"),
    ("Fullscreen", "Plein écran", "Pantalla completa"),
    ("Centered 16:9", "16:9 centré", "16:9 centrado"),
    ("Screen edges", "Bords de l'écran", "Bordes de la pantalla"),
    // Frame rate.
    ("Frame rate", "Images par seconde", "Fotogramas por segundo"),
    ("Frame rate cap", "Limite d'IPS", "Límite de FPS"),
    ("{} fps", "{} ips", "{} fps"),
    ("VSync", "Synchro verticale", "Sincronización vertical"),
    (
        "A frame for every second refresh of the screen: half its rate, evenly.",
        "Une image tous les deux rafraîchissements : la moitié de la fréquence, régulièrement.",
        "Un fotograma cada dos actualizaciones de la pantalla: la mitad de su frecuencia, de forma regular.",
    ),
    ("Frame interpolation", "Interpolation d'images", "Interpolación de fotogramas"),
    (
        "The game ticks 60 times a second; interpolation draws the frames in between.",
        "Le jeu avance 60 fois par seconde ; l'interpolation dessine les images intermédiaires.",
        "El juego avanza 60 veces por segundo; la interpolación dibuja los fotogramas intermedios.",
    ),
    ("Low latency (Reflex)", "Faible latence (Reflex)", "Baja latencia (Reflex)"),
    ("Low latency", "Faible latence", "Baja latencia"),
    (
        "AMD Anti-Lag: the driver starts each frame just in time for the graphics card, so what you do shows sooner.",
        "AMD Anti-Lag : le pilote commence chaque image juste à temps pour la carte graphique, ce que vous faites s'affiche plus tôt.",
        "AMD Anti-Lag: el controlador empieza cada fotograma justo a tiempo para la tarjeta gráfica, así lo que haces se ve antes.",
    ),
    (
        "Keeps the fewest frames queued and starts each just in time for the screen, so what you do shows sooner. With VSync off, one frame at most is kept ahead. It needs a MoltenVK that can wait for a present, as recent ones can.",
        "Garde le moins d'images possible en attente et commence chacune juste à temps pour l'écran : ce que vous faites s'affiche plus tôt. Sans synchro verticale, une image au plus d'avance. Il faut un MoltenVK capable d'attendre une présentation, comme les versions récentes.",
        "Mantiene en cola el menor número de fotogramas y empieza cada uno justo a tiempo para la pantalla: lo que haces se ve antes. Sin sincronización vertical, se adelanta un fotograma como mucho. Necesita un MoltenVK que pueda esperar a una presentación, como los recientes.",
    ),
    (
        "NVIDIA Reflex: frames start just in time for the graphics card, so none wait in a queue.",
        "NVIDIA Reflex : les images commencent juste à temps pour la carte graphique, aucune n'attend.",
        "NVIDIA Reflex: los fotogramas empiezan justo a tiempo para la tarjeta gráfica, ninguno espera en cola.",
    ),
    ("FPS counter", "Compteur d'IPS", "Contador de FPS"),
    (
        "Dev adds frame times, 1% lows, a graph, and CPU, GPU and memory use. F3 switches in game.",
        "Dev ajoute les temps d'image, les 1 % les plus bas, un graphique et l'usage CPU, GPU et mémoire. F3 change en jeu.",
        "Dev añade tiempos de fotograma, el 1 % más bajo, una gráfica y el uso de CPU, GPU y memoria. F3 cambia en el juego.",
    ),
    ("Uncapped", "Sans limite", "Sin límite"),
    ("Monitor refresh", "Fréquence du moniteur", "Frecuencia del monitor"),
    ("Half rate", "Demi-fréquence", "Mitad de frecuencia"),
    ("Dev", "Dev", "Dev"),
    ("On + Boost", "Activé + Boost", "Sí + Boost"),
    // Quality.
    ("Quality", "Qualité", "Calidad"),
    ("Preset", "Préréglage", "Preajuste"),
    (
        "Sets the resolution, anti-aliasing, filtering and HD textures below together.",
        "Règle ensemble la résolution, l'anticrénelage, le filtrage et les textures HD ci-dessous.",
        "Ajusta a la vez la resolución, el antialiasing, el filtrado y las texturas HD de abajo.",
    ),
    ("Upscaler", "Mise à l'échelle", "Escalador"),
    ("FSR's Linux library is not there: drawn without it.", "La bibliothèque Linux de FSR est absente : dessiné sans.", "La biblioteca de Linux de FSR no está: se dibuja sin ella."),
    (
        "Its kit was not fetched (`sb4 build --fsr` fetches it): drawn without it.",
        "Son kit n'a pas été téléchargé (`sb4 build --fsr` le télécharge) : dessiné sans.",
        "Su kit no se ha descargado (`sb4 build --fsr` lo descarga): se dibuja sin él.",
    ),
    (
        "Its kit was not fetched (`sb4 build --xess` fetches it): drawn without it.",
        "Son kit n'a pas été téléchargé (`sb4 build --xess` le télécharge) : dessiné sans.",
        "Su kit no se ha descargado (`sb4 build --xess` lo descarga): se dibuja sin él.",
    ),
    (
        "Its kit was not fetched (`sb4 build --dlss` fetches it): drawn without it.",
        "Son kit n'a pas été téléchargé (`sb4 build --dlss` le télécharge) : dessiné sans.",
        "Su kit no se ha descargado (`sb4 build --dlss` lo descarga): se dibuja sin él.",
    ),
    (
        "Draws the game smaller and builds the picture from it and the ones before.",
        "Dessine le jeu plus petit et construit l'image à partir de celle-ci et des précédentes.",
        "Dibuja el juego más pequeño y forma la imagen a partir de él y de las anteriores.",
    ),
    (
        "The upscaler changes the next time the game starts.",
        "La mise à l'échelle change au prochain démarrage du jeu.",
        "El escalador cambia la próxima vez que se inicie el juego.",
    ),
    ("Frame generation", "Génération d'images", "Generación de fotogramas"),
    (
        "Frame generation changes the next time the game starts.",
        "La génération d'images change au prochain démarrage du jeu.",
        "La generación de fotogramas cambia la próxima vez que se inicie el juego.",
    ),
    ("Anti-aliasing (MSAA)", "Anticrénelage (MSAA)", "Antialiasing (MSAA)"),
    (
        "Anti-aliasing changes the next time the game starts.",
        "L'anticrénelage change au prochain démarrage du jeu.",
        "El antialiasing cambia la próxima vez que se inicie el juego.",
    ),
    ("Sharpening", "Netteté", "Nitidez"),
    ("Console line blending", "Fusion des lignes de la console", "Fusión de líneas de la consola"),
    (
        "Blends each line with the one above, as the console's own picture is: softer.",
        "Fusionne chaque ligne avec celle du dessus, comme l'image de la console : plus doux.",
        "Mezcla cada línea con la de arriba, como la imagen de la consola: más suave.",
    ),
    ("Anisotropic filtering", "Filtrage anisotrope", "Filtrado anisótropo"),
    ("Texture filtering", "Filtrage des textures", "Filtrado de texturas"),
    ("Game default", "Comme le jeu", "Como el juego"),
    ("Linear", "Linéaire", "Lineal"),
    ("Native", "Native", "Nativa"),
    ("Ultra performance", "Ultra performance", "Ultra rendimiento"),
    ("Performance", "Performance", "Fluido"),
    ("Balanced", "Équilibré", "Mixto"),
    ("Ultra", "Ultra", "Ultra"),
    // HD textures and texture packs.
    ("HD textures", "Textures HD", "Texturas HD"),
    (
        "The HD texture pack is not built yet: `sb4 build --hd` makes it.",
        "Le pack de textures HD n'est pas encore construit : `sb4 build --hd` le crée.",
        "El paquete de texturas HD aún no está creado: `sb4 build --hd` lo crea.",
    ),
    (
        "The game's textures, upscaled 4x per side from your own game files.",
        "Les textures du jeu, agrandies 4x par côté à partir de vos propres fichiers de jeu.",
        "Las texturas del juego, ampliadas 4x por lado a partir de tus propios archivos del juego.",
    ),
    ("The game's own textures, as the console shows them.", "Les textures du jeu, comme la console les affiche.", "Las texturas del juego, como las muestra la consola."),
    ("HD textures come on the next time the game starts.", "Les textures HD s'activent au prochain démarrage du jeu.", "Las texturas HD se activan la próxima vez que se inicie el juego."),
    // Looking after the HD texture pack: its rows, buttons and questions.
    ("HD pack", "Pack HD", "Paquete HD"),
    ("Remove", "Retirer", "Quitar"),
    ("Install", "Installer", "Instalar"),
    ("Rebuild", "Reconstruire", "Rehacer"),
    ("Continue", "Continuer", "Continuar"),
    // Adding the textures of one more version of the game to the pack.
    ("Add Textures", "Ajouter les textures", "Añadir texturas"),
    ("Add textures", "À compléter", "Por completar"),
    ("Add the textures of this version?", "Ajouter les textures de cette version ?", "¿Añadir las texturas de esta versión?"),
    (
        "The pack lacks {} textures of the version for {}: Add Textures makes them.",
        "Il manque {} textures au pack pour la version pour {} : Ajouter les textures les construit.",
        "Al paquete le faltan {} texturas de la versión para {}: Añadir texturas las crea.",
    ),
    (
        "The pack was not made for the version for {}: Add Textures makes the textures it has of its own.",
        "Le pack n'a pas été construit pour la version pour {} : Ajouter les textures construit celles qui lui sont propres.",
        "El paquete no se creó para la versión para {}: Añadir texturas crea las que son propias de ella.",
    ),
    (
        "Adding them takes about {}, and about {} of room on the drive. The models are on the drive already.",
        "Les ajouter prend environ {}, et environ {} d'espace sur le disque. Les modèles sont déjà sur le disque.",
        "Añadirlas lleva unos {}, y unos {} de espacio en el disco. Los modelos ya están en el disco.",
    ),
    (
        "Adding them takes about {}, about {} of room on the drive, and it downloads {} models ({}).",
        "Les ajouter prend environ {}, environ {} d'espace sur le disque, et télécharge {} modèles ({}).",
        "Añadirlas lleva unos {}, unos {} de espacio en el disco, y descarga {} modelos ({}).",
    ),
    (
        "It makes copies, from your own game files, of the textures of the version for {} that the pack has none of, and adds them to the pack.",
        "Il construit, à partir de vos fichiers de jeu, des copies des textures de la version pour {} dont le pack n'a aucune, et les ajoute au pack.",
        "Crea, a partir de tus archivos del juego, copias de las texturas de la versión para {} que el paquete aún no tiene, y las añade al paquete.",
    ),
    (
        "The textures that are in the pack stay as they are. A game that is running shows the new ones when it is started again.",
        "Les textures du pack restent telles quelles. Un jeu en cours montre les nouvelles quand il est relancé.",
        "Las texturas del paquete se quedan como están. Un juego en marcha muestra las nuevas cuando se vuelve a iniciar.",
    ),
    (
        "{} textures of the version for {} were added to the HD texture pack, in {}.",
        "{} textures de la version pour {} ont été ajoutées au pack de textures HD, en {}.",
        "Se añadieron {} texturas de la versión para {} al paquete de texturas HD, en {}.",
    ),
    (
        "The textures of the version for {} were added to the HD texture pack, in {}.",
        "Les textures de la version pour {} ont été ajoutées au pack de textures HD, en {}.",
        "Se añadieron las texturas de la versión para {} al paquete de texturas HD, en {}.",
    ),
    (
        "The game is running: it shows these textures only when it is started again.",
        "Le jeu tourne : il ne montrera ces textures qu'à son prochain démarrage.",
        "El juego está en marcha: solo mostrará estas texturas cuando se vuelva a iniciar.",
    ),
    (
        "The build goes on while you use the launcher. Stop ends it, and Add Textures goes on where it stopped; closing the launcher stops it too.",
        "La construction continue pendant que vous utilisez le lanceur. Arrêter l'interrompt, et Ajouter les textures reprend où elle s'est arrêtée ; fermer le lanceur l'arrête aussi.",
        "La creación sigue mientras usas el lanzador. Detener la interrumpe y Añadir texturas sigue donde se detuvo; cerrar el lanzador también la detiene.",
    ),
    (
        "Waiting for the game to end, then the textures are added: it uses the same graphics card.",
        "En attente de la fin du jeu, puis les textures sont ajoutées : il utilise la même carte graphique.",
        "Esperando a que termine el juego; luego se añaden las texturas: usa la misma tarjeta gráfica.",
    ),
    ("Stop", "Arrêter", "Detener"),
    ("Build Now", "Lancer", "Empezar ya"),
    ("Uninstall", "Désinstaller", "Desinstalar"),
    ("HD Pack", "Pack HD", "Paquete HD"),
    ("HD Texture Pack", "Textures HD", "Texturas HD"),
    ("What an update builds", "Ce que construit une mise à jour", "Lo que crea una actualización"),
    ("Not installed", "Non installé", "Sin instalar"),
    ("Older", "Ancien", "Antiguo"),
    ("Not finished", "Non terminé", "Sin terminar"),
    ("Building", "En cours", "Creando"),
    ("Waiting", "En attente", "En espera"),
    ("HD texture pack not installed. Install makes it from your own game files.", "Pack de textures HD non installé. Installer le construit à partir de vos fichiers de jeu.", "Paquete de texturas HD sin instalar. Instalar lo crea a partir de tus archivos del juego."),
    ("HD texture pack installed: {} textures, {}.", "Pack de textures HD installé : {} textures, {}.", "Paquete de texturas HD instalado: {} texturas, {}."),
    (
        "HD texture pack installed: {} textures, {}. It was made with an older recipe: Rebuild brings it up to date, and this one stays in use until the new one is whole.",
        "Pack de textures HD installé : {} textures, {}. Il a été construit avec une ancienne recette : Reconstruire le met à jour, et celui-ci reste utilisé jusqu'à ce que le nouveau soit complet.",
        "Paquete de texturas HD instalado: {} texturas, {}. Se creó con una receta anterior: Rehacer lo actualiza, y este sigue en uso hasta que el nuevo esté completo.",
    ),
    (
        "A new one is not finished: {} of {} textures made. Continue goes on where it stopped; the pack in use stays until it is whole.",
        "Un nouveau n'est pas terminé : {} textures sur {}. Continuer reprend où il s'est arrêté ; le pack utilisé reste en place jusqu'à ce qu'il soit complet.",
        "Uno nuevo no está terminado: {} texturas de {}. Continuar sigue donde se detuvo; el paquete en uso se mantiene hasta que esté completo.",
    ),
    (
        "A new one is not finished: {} made so far. Continue goes on where it stopped; the pack in use stays until it is whole.",
        "Un nouveau n'est pas terminé : {} déjà construits. Continuer reprend où il s'est arrêté ; le pack utilisé reste en place jusqu'à ce qu'il soit complet.",
        "Uno nuevo no está terminado: {} creados hasta ahora. Continuar sigue donde se detuvo; el paquete en uso se mantiene hasta que esté completo.",
    ),
    (
        "Not finished: {} of {} textures made. Continue goes on where it stopped.",
        "Non terminé : {} textures sur {}. Continuer reprend où il s'est arrêté.",
        "Sin terminar: {} texturas de {}. Continuar sigue donde se detuvo.",
    ),
    (
        "Not finished: {} made so far. Continue goes on where it stopped.",
        "Non terminé : {} déjà construits. Continuer reprend où il s'est arrêté.",
        "Sin terminar: {} creados hasta ahora. Continuar sigue donde se detuvo.",
    ),
    (
        "A pack left by an older version is in the way: it is made again from the start.",
        "Un pack laissé par une ancienne version gêne : il est reconstruit depuis le début.",
        "Un paquete dejado por una versión anterior estorba: se rehace desde el principio.",
    ),
    (
        "Making it takes {}, and about {} of room on the drive. The models are on the drive already.",
        "La construction prend {}, et environ {} d'espace sur le disque. Les modèles sont déjà sur le disque.",
        "Crearlo lleva {}, y unos {} de espacio en el disco. Los modelos ya están en el disco.",
    ),
    (
        "Making it takes {}, about {} of room on the drive, and it downloads {} models ({}).",
        "La construction prend {}, environ {} d'espace sur le disque, et télécharge {} modèles ({}).",
        "Crearlo lleva {}, unos {} de espacio en el disco, y descarga {} modelos ({}).",
    ),
    (
        "about 50 minutes on a fast graphics card, much longer on a slow one",
        "environ 50 minutes sur une carte graphique rapide, bien plus sur une lente",
        "unos 50 minutos con una tarjeta gráfica rápida, mucho más con una lenta",
    ),
    ("Stopping...", "Arrêt en cours...", "Deteniendo..."),
    (
        "The build goes on while you use the launcher. Stop ends it, and Continue goes on where it stopped; closing the launcher stops it too. The pack in use stays until the new one is whole.",
        "La construction continue pendant que vous utilisez le lanceur. Arrêter l'interrompt, et Continuer reprend où elle s'est arrêtée ; fermer le lanceur l'arrête aussi. Le pack utilisé reste en place jusqu'à ce que le nouveau soit complet.",
        "La creación sigue mientras usas el lanzador. Detener la interrumpe y Continuar sigue donde se detuvo; cerrar el lanzador también la detiene. El paquete en uso se mantiene hasta que el nuevo esté completo.",
    ),
    (
        "The game is running: it uses the same graphics card as the build, so both slow down. Stop the build, or close the game.",
        "Le jeu tourne : il utilise la même carte graphique que la construction, donc les deux ralentissent. Arrêtez la construction, ou fermez le jeu.",
        "El juego está en marcha: usa la misma tarjeta gráfica que la creación, así que ambos van más lentos. Detén la creación o cierra el juego.",
    ),
    (
        "The build is paused while the game runs: both use the same graphics card, and the game's frames come first. It goes on by itself when the game ends, and keeps what it made.",
        "La construction est en pause pendant que le jeu tourne : les deux utilisent la même carte graphique, et les images du jeu passent avant. Elle reprend toute seule à la fin du jeu, et garde ce qu'elle a fait.",
        "La creación está en pausa mientras el juego está en marcha: ambos usan la misma tarjeta gráfica, y los fotogramas del juego van primero. Sigue sola cuando el juego termine y conserva lo que ya hizo.",
    ),
    (
        "Waiting for the game to end, then the installation starts: it uses the same graphics card.",
        "En attente de la fin du jeu, puis l'installation démarre : elle utilise la même carte graphique.",
        "Esperando a que termine el juego; luego empieza la instalación: usa la misma tarjeta gráfica.",
    ),
    (
        "Waiting for the game to end, then the rebuild starts: it uses the same graphics card.",
        "En attente de la fin du jeu, puis la reconstruction démarre : elle utilise la même carte graphique.",
        "Esperando a que termine el juego; luego empieza la reconstrucción: usa la misma tarjeta gráfica.",
    ),
    (
        "Waiting for the game to end, then the build goes on: it uses the same graphics card.",
        "En attente de la fin du jeu, puis la construction reprend : elle utilise la même carte graphique.",
        "Esperando a que termine el juego; luego sigue la creación: usa la misma tarjeta gráfica.",
    ),
    ("Removing the pack...", "Suppression du pack...", "Quitando el paquete..."),
    ("The HD texture pack is made: {} textures, in {}.", "Le pack de textures HD est construit : {} textures, en {}.", "El paquete de texturas HD está creado: {} texturas, en {}."),
    ("The HD texture pack is made: in {}.", "Le pack de textures HD est construit : en {}.", "El paquete de texturas HD está creado: en {}."),
    (
        "The build was stopped. Continue goes on where it stopped.",
        "La construction a été arrêtée. Continuer la reprend où elle s'est arrêtée.",
        "La creación se detuvo. Continuar sigue donde se detuvo.",
    ),
    (
        "HD texture pack removed: {} freed. The game and the launcher use the game's own textures.",
        "Pack de textures HD supprimé : {} libérés. Le jeu et le lanceur utilisent les textures du jeu.",
        "Paquete de texturas HD quitado: {} liberados. El juego y el lanzador usan las texturas del propio juego.",
    ),
    (
        "HD texture pack removed: {} freed. The game and the launcher use the game's own textures. {} files are in use by a program and go with the next removal or build.",
        "Pack de textures HD supprimé : {} libérés. Le jeu et le lanceur utilisent les textures du jeu. {} fichiers sont utilisés par un programme et partiront à la prochaine suppression ou construction.",
        "Paquete de texturas HD quitado: {} liberados. El juego y el lanzador usan las texturas del propio juego. {} archivos los usa un programa y se irán con la próxima eliminación o creación.",
    ),
    ("Could not keep the choice in {}: {e}", "Impossible de garder le choix dans {} : {e}", "No se ha podido guardar la elección en {}: {e}"),
    (
        "This copy has no source to make the pack with: `sb4 build --hd` in a copy with the source makes it.",
        "Cette copie n'a pas le code source pour construire le pack : `sb4 build --hd`, dans une copie qui l'a, le construit.",
        "Esta copia no tiene el código fuente para crear el paquete: `sb4 build --hd`, en una copia que lo tenga, lo crea.",
    ),
    (
        "An update is being installed: it makes the HD texture pack itself, if it is on.",
        "Une mise à jour est en cours d'installation : elle construit elle-même le pack de textures HD, s'il est activé.",
        "Se está instalando una actualización: ella misma crea el paquete de texturas HD, si está activado.",
    ),
    (
        "There is not enough room on the drive: {} GB free, and making the pack needs about {} GB. Free some space and try again.",
        "Il n'y a pas assez de place sur le disque : {} Go libres, et la construction du pack demande environ {} Go. Libérez de l'espace et réessayez.",
        "No hay espacio suficiente en el disco: {} GB libres, y crear el paquete necesita unos {} GB. Libera espacio e inténtalo de nuevo.",
    ),
    (
        "There is not enough room on the drive. Free some space and try again.",
        "Il n'y a pas assez de place sur le disque. Libérez de l'espace et réessayez.",
        "No hay espacio suficiente en el disco. Libera espacio e inténtalo de nuevo.",
    ),
    (
        "Another build of the HD texture pack is at work. Wait until it is done, or stop it, and try again.",
        "Une autre construction du pack de textures HD est en cours. Attendez qu'elle finisse, ou arrêtez-la, puis réessayez.",
        "Otra creación del paquete de texturas HD está en marcha. Espera a que termine, o deténla, e inténtalo de nuevo.",
    ),
    (
        "The new HD texture pack is finished but cannot take the place of the old one while the game has its files open. Close the game and press Continue: it puts the new one in place without making anything again.",
        "Le nouveau pack de textures HD est terminé mais ne peut pas remplacer l'ancien tant que le jeu a ses fichiers ouverts. Fermez le jeu et appuyez sur Continuer : il met le nouveau en place sans rien reconstruire.",
        "El nuevo paquete de texturas HD está terminado pero no puede ocupar el lugar del anterior mientras el juego tenga sus archivos abiertos. Cierra el juego y pulsa Continuar: pone el nuevo en su sitio sin rehacer nada.",
    ),
    (
        "No game files were found in the extracted game folder. Choose it again on the Game Files screen.",
        "Aucun fichier de jeu n'a été trouvé dans le dossier de jeu extrait. Choisissez-le de nouveau sur l'écran Fichiers du jeu.",
        "No se encontraron archivos del juego en la carpeta del juego extraído. Elígela de nuevo en la pantalla Archivos del juego.",
    ),
    (
        "Something could not be downloaded: check the network connection and try again. What was downloaded is kept.",
        "Un téléchargement a échoué : vérifiez la connexion réseau et réessayez. Ce qui a été téléchargé est conservé.",
        "No se pudo descargar algo: comprueba la conexión de red e inténtalo de nuevo. Lo descargado se conserva.",
    ),
    (
        "A downloaded model did not match its checksum, so it was not used. Try again; if it happens again, the model's page may have changed.",
        "Un modèle téléchargé ne correspondait pas à sa somme de contrôle, il n'a donc pas été utilisé. Réessayez ; si cela se reproduit, la page du modèle a peut-être changé.",
        "Un modelo descargado no coincidía con su suma de comprobación, así que no se usó. Inténtalo de nuevo; si vuelve a pasar, la página del modelo puede haber cambiado.",
    ),
    (
        "The C++ build tools are missing: install the Visual Studio Build Tools with its \"Desktop development with C++\" part, then try again.",
        "Les outils de compilation C++ manquent : installez les Visual Studio Build Tools avec leur partie « Desktop development with C++ », puis réessayez.",
        "Faltan las herramientas de compilación de C++: instala las Visual Studio Build Tools con su parte «Desktop development with C++» y vuelve a intentarlo.",
    ),
    (
        "The system's C compiler is missing, which building needs: install your system's build tools (on Debian or Ubuntu, the build-essential package), then try again.",
        "Le compilateur C du système manque, ce dont la construction a besoin : installez les outils de compilation de votre système (sous Debian ou Ubuntu, le paquet build-essential), puis réessayez.",
        "Falta el compilador de C del sistema, que hace falta para crear: instala las herramientas de compilación de tu sistema (en Debian o Ubuntu, el paquete build-essential) y vuelve a intentarlo.",
    ),
    (
        "A file of the pack builder is in use by another program. Close the programs of this copy that run, then try again.",
        "Un fichier du constructeur de pack est utilisé par un autre programme. Fermez les programmes de cette copie qui tournent, puis réessayez.",
        "Otro programa está usando un archivo del creador del paquete. Cierra los programas de esta copia que estén en marcha e inténtalo de nuevo.",
    ),
    (
        "The graphics card could not be used for the upscaling: it needs Vulkan (Metal on a Mac) and up-to-date drivers. See the log.",
        "La carte graphique n'a pas pu servir à l'agrandissement : il faut Vulkan (Metal sur un Mac) et des pilotes à jour. Voir le journal.",
        "No se pudo usar la tarjeta gráfica para la ampliación: hace falta Vulkan (Metal en un Mac) y controladores al día. Consulta el registro.",
    ),
    ("The pack builder stopped: {}. See the log.", "Le constructeur de pack s'est arrêté : {}. Voir le journal.", "El creador del paquete se detuvo: {}. Consulta el registro."),
    ("The build stopped unexpectedly. See the log.", "La construction s'est arrêtée de façon inattendue. Voir le journal.", "La creación se detuvo de forma inesperada. Consulta el registro."),
    ("Removing the pack stopped unexpectedly.", "La suppression du pack s'est arrêtée de façon inattendue.", "La eliminación del paquete se detuvo de forma inesperada."),
    (
        "Rust (Cargo) was not found, and the pack builder is built with it. Install it from rustup.rs, or run the setup program again, then try again.",
        "Rust (Cargo) est introuvable, et le constructeur de pack est construit avec. Installez-le depuis rustup.rs, ou relancez le programme d'installation, puis réessayez.",
        "No se encuentra Rust (Cargo), con el que se crea el creador del paquete. Instálalo desde rustup.rs, o vuelve a ejecutar el programa de instalación, e inténtalo de nuevo.",
    ),
    (
        "The pack is made from your own game files, so choose your extracted game folder on the Game Files screen first.",
        "Le pack est construit à partir de vos propres fichiers de jeu : choisissez d'abord votre dossier de jeu extrait sur l'écran Fichiers du jeu.",
        "El paquete se crea con tus propios archivos del juego: elige primero tu carpeta del juego extraído en la pantalla Archivos del juego.",
    ),
    ("The pack is made from your own game files. {why}", "Le pack est construit à partir de vos fichiers de jeu. {why}", "El paquete se crea con tus propios archivos del juego. {why}"),
    (
        "The pack is made from your own game files, and the chosen folder has no 'sys' folder. Extract the game again.",
        "Le pack est construit à partir de vos fichiers de jeu, et le dossier choisi n'a pas de dossier 'sys'. Extrayez de nouveau le jeu.",
        "El paquete se crea con tus archivos del juego, y la carpeta elegida no tiene carpeta 'sys'. Vuelve a extraer el juego.",
    ),
    (
        "The HD texture pack is being made on the same graphics card: the game may run slowly.",
        "Le pack de textures HD est en construction sur la même carte graphique : le jeu peut être lent.",
        "El paquete de texturas HD se está creando en la misma tarjeta gráfica: el juego puede ir lento.",
    ),
    ("{} of {} textures, about {} left, {} so far", "{} textures sur {}, encore {} environ, {} écoulées", "{} texturas de {}, quedan unos {}, van {}"),
    ("{} of {} textures, working out the time left, {} so far", "{} textures sur {}, calcul du temps restant, {} écoulées", "{} texturas de {}, calculando el tiempo restante, van {}"),
    ("Downloading the models: {}, {} so far", "Téléchargement des modèles : {}, {} écoulées", "Descargando los modelos: {}, van {}"),
    (
        "Building the pack builder with Cargo (the first time takes a while): {} so far",
        "Construction du constructeur de pack avec Cargo (la première fois, cela prend du temps) : {} écoulées",
        "Creando el creador del paquete con Cargo (la primera vez tarda un rato): van {}",
    ),
    (
        "Starting: reading your game's textures and the models, {} so far",
        "Démarrage : lecture des textures de votre jeu et des modèles, {} écoulées",
        "Empezando: leyendo las texturas de tu juego y los modelos, van {}",
    ),
    ("Install the HD texture pack?", "Installer le pack de textures HD ?", "¿Instalar el paquete de texturas HD?"),
    ("Make the HD texture pack again?", "Reconstruire le pack de textures HD ?", "¿Rehacer el paquete de texturas HD?"),
    ("Finish the HD texture pack?", "Terminer le pack de textures HD ?", "¿Terminar el paquete de texturas HD?"),
    (
        "It upscales every texture of your game on the graphics card, from your own game files.",
        "Il agrandit chaque texture de votre jeu sur la carte graphique, à partir de vos propres fichiers de jeu.",
        "Amplía cada textura de tu juego en la tarjeta gráfica, a partir de tus propios archivos del juego.",
    ),
    (
        "It makes the whole pack again from your own game files. The pack in use stays in use until the new one is whole.",
        "Il reconstruit tout le pack à partir de vos fichiers de jeu. Le pack utilisé reste en place jusqu'à ce que le nouveau soit complet.",
        "Rehace todo el paquete a partir de tus archivos del juego. El paquete en uso sigue en uso hasta que el nuevo esté completo.",
    ),
    ("It goes on where it stopped. {} of {} textures are made.", "Il reprend où il s'est arrêté. {} textures sur {} sont faites.", "Sigue donde se detuvo. Hay {} texturas hechas de {}."),
    ("It goes on where it stopped.", "Il reprend où il s'est arrêté.", "Sigue donde se detuvo."),
    ("You can use the launcher meanwhile.", "Vous pouvez utiliser le lanceur pendant ce temps.", "Puedes usar el lanzador mientras tanto."),
    ("Wait for the Game", "Attendre le jeu", "Esperar al juego"),
    (
        "Making the pack uses the same graphics card as the game, so both would be slow.",
        "Construire le pack utilise la même carte graphique que le jeu, donc les deux seraient lents.",
        "Crear el paquete usa la misma tarjeta gráfica que el juego, así que ambos irían lentos.",
    ),
    (
        "The build can wait until the game has ended, and start by itself then.",
        "La construction peut attendre la fin du jeu, et démarrer d'elle-même alors.",
        "La creación puede esperar a que termine el juego, y empezar sola entonces.",
    ),
    ("Uninstall the HD texture pack?", "Désinstaller le pack de textures HD ?", "¿Desinstalar el paquete de texturas HD?"),
    ("Keep It", "Le garder", "Conservarlo"),
    (
        "It removes the pack ({}) and what is left of an unfinished one.",
        "Il supprime le pack ({}) et ce qui reste d'un pack inachevé.",
        "Quita el paquete ({}) y lo que quede de uno sin terminar.",
    ),
    (
        "The game and the launcher use the game's own textures from then on, also while the game runs, and updates do not make the pack again.",
        "Le jeu et le lanceur utilisent alors les textures du jeu, même pendant que le jeu tourne, et les mises à jour ne reconstruisent pas le pack.",
        "El juego y el lanzador usan entonces las texturas del propio juego, también mientras el juego está en marcha, y las actualizaciones no vuelven a crear el paquete.",
    ),
    (
        "Your own texture pack folder and texture dumps are not touched.",
        "Votre dossier de pack de textures et vos exports de textures ne sont pas touchés.",
        "Tu carpeta de paquete de texturas y tus volcados de texturas no se tocan.",
    ),
    ("Remove the models too?", "Supprimer aussi les modèles ?", "¿Quitar también los modelos?"),
    ("Remove Them", "Les supprimer", "Quitarlos"),
    ("Keep Them", "Les garder", "Conservarlos"),
    (
        "They are {} that were downloaded to make the pack, and nothing else uses them.",
        "Ils font {} et ont été téléchargés pour construire le pack ; rien d'autre ne les utilise.",
        "Ocupan {}, se descargaron para crear el paquete y nada más los usa.",
    ),
    ("Making the pack again downloads them again.", "Reconstruire le pack les télécharge de nouveau.", "Volver a crear el paquete los descarga otra vez."),
    ("Graphics card", "Carte graphique", "Tarjeta gráfica"),
    (
        "The graphics card changes the next time the game starts.",
        "La carte graphique change au prochain démarrage du jeu.",
        "La tarjeta gráfica cambia la próxima vez que se inicie el juego.",
    ),
    ("The game draws with Vulkan on PC.", "Le jeu dessine avec Vulkan sur PC.", "El juego dibuja con Vulkan en PC."),
    ("Lighting", "Éclairage", "Iluminación"),
    ("Textures", "Textures", "Texturas"),
    ("Texture pack", "Pack de textures", "Paquete de texturas"),
    (
        "No folder chosen: a pack made for the Dolphin emulator, as PNG or DDS pictures.",
        "Aucun dossier choisi : un pack fait pour l'émulateur Dolphin, en images PNG ou DDS.",
        "Ninguna carpeta elegida: un paquete hecho para el emulador Dolphin, en imágenes PNG o DDS.",
    ),
    (
        "No folder chosen: the launcher's Graphics settings choose the pack's folder.",
        "Aucun dossier choisi : les réglages Graphismes du lanceur choisissent le dossier du pack.",
        "Ninguna carpeta elegida: los ajustes de Gráficos del lanzador eligen la carpeta del paquete.",
    ),
    ("No tex1_ pictures found in {folder}", "Aucune image tex1_ trouvée dans {folder}", "No se han encontrado imágenes tex1_ en {folder}"),
    ("{count} textures in {folder}", "{count} textures dans {folder}", "{count} texturas en {folder}"),
    ("Pack folder", "Dossier du pack", "Carpeta del paquete"),
    ("Choose Folder", "Choisir un dossier", "Elegir carpeta"),
    ("Read Again", "Relire", "Volver a leer"),
    ("Dump textures", "Extraire les textures", "Volcar texturas"),
    (
        "Each texture the game shows is written once, as a PNG, to {}",
        "Chaque texture affichée par le jeu est écrite une fois, en PNG, dans {}",
        "Cada textura que muestra el juego se escribe una vez, como PNG, en {}",
    ),
    (
        "Writes the game's textures to files, for making a texture pack.",
        "Écrit les textures du jeu dans des fichiers, pour créer un pack de textures.",
        "Escribe las texturas del juego en archivos, para crear un paquete de texturas.",
    ),
    // Audio.
    ("Volume", "Volume", "Volumen"),
    ("Master volume", "Volume général", "Volumen general"),
    ("Music volume", "Volume de la musique", "Volumen de la música"),
    ("Effects volume", "Volume des effets", "Volumen de los efectos"),
    ("Test effects", "Tester les effets", "Probar los efectos"),
    ("Play a Sound", "Jouer un son", "Reproducir un sonido"),
    ("Output", "Sortie", "Salida"),
    ("Output device", "Périphérique de sortie", "Dispositivo de salida"),
    ("System default", "Par défaut du système", "Predeterminado del sistema"),
    ("Speakers", "Haut-parleurs", "Altavoces"),
    ("The speakers change the next time the game starts.", "Les haut-parleurs changent au prochain démarrage du jeu.", "Los altavoces cambian la próxima vez que se inicie el juego."),
    ("Stereo", "Stéréo", "Estéreo"),
    ("Surround", "Surround", "Envolvente"),
    ("Pro Logic II", "Pro Logic II", "Pro Logic II"),
    (
        "Two channels, as the console's stereo setting gives them.",
        "Deux canaux, comme le réglage stéréo de la console.",
        "Dos canales, como el ajuste estéreo de la consola.",
    ),
    (
        "The console's surround: sounds behind you come from the rear speakers of a 5.1 or 7.1 device (folded into the front on a stereo one).",
        "Le surround de la console : les sons derrière vous sortent des haut-parleurs arrière d'un appareil 5.1 ou 7.1 (mêlés à l'avant sur un appareil stéréo).",
        "El envolvente de la consola: los sonidos de detrás salen por los altavoces traseros de un dispositivo 5.1 o 7.1 (mezclados delante en uno estéreo).",
    ),
    (
        "The console's surround in two channels, as Dolby Pro Logic II, for a receiver that decodes it.",
        "Le surround de la console sur deux canaux, en Dolby Pro Logic II, pour un ampli qui le décode.",
        "El envolvente de la consola en dos canales, como Dolby Pro Logic II, para un receptor que lo decodifique.",
    ),
    ("Launcher", "Lanceur", "Lanzador"),
    ("Launcher music", "Musique du lanceur", "Música del lanzador"),
    ("Pick the track on the Music screen.", "Choisissez le morceau dans l'écran Musique.", "Elige la pista en la pantalla Música."),
    // Controls.
    ("Invert stick pointer up and down", "Pointeur au stick inversé", "Puntero del stick invertido"),
    ("Point by turning the gamepad", "Pointer en tournant la manette", "Apuntar girando el mando"),
    ("Shake the gamepad to spin", "Secouer la manette pour tourbillonner", "Agitar el mando para girar"),
    ("Point with the touchpad", "Pointer avec le pavé tactile", "Apuntar con el panel táctil"),
    ("Button prompts", "Boutons affichés", "Botones mostrados"),
    ("Show buttons of", "Afficher les boutons de", "Mostrar los botones de"),
    ("Follows what you play on. Now: {}.", "Suit ce sur quoi vous jouez. Actuellement : {}.", "Sigue con lo que juegas. Ahora: {}."),
    ("The game's own Wii Remote and Nunchuk pictures.", "Les images de Wiimote et de Nunchuk du jeu.", "Las imágenes del mando de Wii y el Nunchuk del juego."),
    (
        "A VR headset's hand controllers: the kind in use, else Touch controllers.",
        "Les manettes d'un casque RV : le modèle utilisé, sinon des manettes Touch.",
        "Los mandos de un visor de RV: el modelo en uso, o si no, mandos Touch.",
    ),
    ("Always these, whatever you play on.", "Toujours ceux-ci, quoi que vous utilisiez.", "Siempre estos, juegues con lo que juegues."),
    ("Vibration", "Vibration", "Vibración"),
    ("Strength", "Intensité", "Intensidad"),
    ("Second player", "Deuxième joueur", "Segundo jugador"),
    ("Co-Star Luma", "Luma Co-Star", "Luma Co-Star"),
    (
        "A second player points at the screen and helps Mario: holds enemies still, grabs coins, shoots Star Bits.",
        "Un deuxième joueur pointe l'écran et aide Mario : il immobilise les ennemis, attrape les pièces et tire des fragments d'étoile.",
        "Un segundo jugador apunta a la pantalla y ayuda a Mario: inmoviliza enemigos, recoge monedas y dispara trozos de estrella.",
    ),
    (
        "The mouse points. Left click holds and grabs, right click shoots, middle click spins. Player 1 points with the right stick, or with I, J, K and L.",
        "La souris pointe. Clic gauche : immobiliser et attraper ; clic droit : tirer ; clic du milieu : tourbillonner. Le joueur 1 pointe avec le stick droit, ou avec I, J, K et L.",
        "El ratón apunta. Clic izquierdo: inmovilizar y recoger; clic derecho: disparar; clic central: girar. El jugador 1 apunta con el stick derecho, o con I, J, K y L.",
    ),
    (
        "The second gamepad: a stick points, A or the right trigger holds and grabs, B or the left trigger shoots, X or Y spins.",
        "La deuxième manette : un stick pointe, A ou la gâchette droite immobilise et attrape, B ou la gâchette gauche tire, X ou Y tourbillonne.",
        "El segundo mando: un stick apunta, A o el gatillo derecho inmoviliza y recoge, B o el gatillo izquierdo dispara, X o Y gira.",
    ),
    (
        "The second player wears the headset: the right controller points, its lower button holds and grabs, its trigger shoots, its upper button or a swing spins. Player 1 plays on the computer's screen.",
        "Le deuxième joueur porte le casque : la manette droite pointe, son bouton du bas immobilise et attrape, sa gâchette tire, son bouton du haut ou un coup tourbillonne. Le joueur 1 joue sur l'écran de l'ordinateur.",
        "El segundo jugador lleva el visor: el mando derecho apunta, su botón inferior inmoviliza y recoge, su gatillo dispara, su botón superior o un movimiento gira. El jugador 1 juega en la pantalla del ordenador.",
    ),
    ("Mouse", "Souris", "Ratón"),
    ("Second gamepad", "Manette 2", "Mando 2"),
    ("Second Wii Remote", "Wiimote 2", "Mando de Wii 2"),
    (
        "The second Wii Remote, as on the console: it points, A holds and grabs, B shoots, a shake spins. Switch on Wii Remote above.",
        "La deuxième Wiimote, comme sur la console : elle pointe, A immobilise et attrape, B tire, une secousse tourbillonne. Activez Wiimote ci-dessus.",
        "El segundo mando de Wii, como en la consola: apunta, A inmoviliza y recoge, B dispara, una sacudida gira. Activa Mando de Wii arriba.",
    ),
    ("Wii Remote", "Wiimote", "Mando de Wii"),
    ("Play with a real Wii Remote", "Jouer avec une vraie Wiimote", "Usar mando de Wii real"),
    (
        "A Wii Remote paired with this computer plays as on the console: its buttons, its own shakes and tilts, its Nunchuk and its vibration, and its pointer by how it turns, with a MotionPlus (inside the remote, or plugged into it; no sensor bar is needed). Pair it first: on Windows with the button on this page of the game's own menu, elsewhere in the system's Bluetooth settings. Then press a button on it.",
        "Une Wiimote associée à cet ordinateur se joue comme sur la console : ses boutons, ses propres secousses et inclinaisons, son Nunchuk et sa vibration, et son pointeur selon la façon dont elle tourne, avec un MotionPlus (dans la Wiimote, ou branché dessus ; aucune barre de capteurs n'est nécessaire). Associez-la d'abord : sous Windows avec le bouton de cette page dans le menu du jeu, ailleurs dans les réglages Bluetooth du système. Appuyez ensuite sur un de ses boutons.",
        "Un mando de Wii emparejado con este ordenador se juega como en la consola: sus botones, sus propias sacudidas e inclinaciones, su Nunchuk y su vibración, y su puntero según cómo gira, con un MotionPlus (dentro del mando o conectado a él; no hace falta barra de sensores). Emparéjalo primero: en Windows con el botón de esta página en el menú del juego, en otros sistemas en los ajustes de Bluetooth. Luego pulsa uno de sus botones.",
    ),
    ("Pair a Wii Remote", "Associer une Wiimote", "Emparejar un mando de Wii"),
    ("Pair It Again", "L'associer à nouveau", "Emparejarlo de nuevo"),
    ("Stop Pairing", "Arrêter l'association", "Detener el emparejamiento"),
    ("Press the red SYNC button inside the remote's battery cover.", "Appuyez sur le bouton rouge SYNC sous le couvercle des piles de la Wiimote.", "Pulsa el botón rojo SYNC bajo la tapa de las pilas del mando."),
    ("Wii Remote found. Pairing it.", "Wiimote trouvée. Association en cours.", "Mando de Wii encontrado. Emparejando."),
    ("Paired. Press any button on the remote.", "Associée. Appuyez sur un bouton de la Wiimote.", "Emparejado. Pulsa cualquier botón del mando."),
    ("The Wii Remote is paired and connected.", "La Wiimote est associée et connectée.", "El mando de Wii está emparejado y conectado."),
    ("That did not work. Press the SYNC button again.", "Cela n'a pas marché. Appuyez encore sur le bouton SYNC.", "No ha funcionado. Pulsa otra vez el botón SYNC."),
    ("No Wii Remote was found.", "Aucune Wiimote n'a été trouvée.", "No se ha encontrado ningún mando de Wii."),
    ("A Wii Remote is paired already: press any button on it. If it does not connect, pair it again.", "Une Wiimote est déjà associée : appuyez sur un de ses boutons. Si elle ne se connecte pas, associez-la à nouveau.", "Ya hay un mando de Wii emparejado: pulsa cualquiera de sus botones. Si no se conecta, emparéjalo de nuevo."),
    ("This computer has no Bluetooth, or it is switched off.", "Cet ordinateur n'a pas de Bluetooth, ou il est désactivé.", "Este ordenador no tiene Bluetooth o está desactivado."),
    ("Wii Remotes cannot be read: {}.", "Les Wiimotes ne peuvent pas être lues : {}.", "No se pueden leer los mandos de Wii: {}."),
    ("Looking for a Wii Remote. Press a button on it.", "Recherche d'une Wiimote. Appuyez sur un de ses boutons.", "Buscando un mando de Wii. Pulsa uno de sus botones."),
    ("Wii Remote connected, battery {} of 4.", "Wiimote connectée, pile à {} sur 4.", "Mando de Wii conectado, pila a {} de 4."),
    ("Wii Remote and Nunchuk connected, battery {} of 4.", "Wiimote et Nunchuk connectés, pile à {} sur 4.", "Mando de Wii y Nunchuk conectados, pila a {} de 4."),
    ("Its MotionPlus points by how the remote turns.", "Son MotionPlus pointe selon la façon dont la Wiimote tourne.", "Su MotionPlus apunta según cómo gira el mando."),
    (
        "Lay the remote down still for a moment: its MotionPlus learns where it rests, then points.",
        "Posez la Wiimote immobile un instant : son MotionPlus apprend sa position de repos, puis pointe.",
        "Deja el mando quieto un momento: su MotionPlus aprende dónde reposa y luego apunta.",
    ),
    (
        "It has no MotionPlus, so it does not point. A Wii Remote Plus has one inside; an older remote takes the MotionPlus add-on.",
        "Elle n'a pas de MotionPlus, elle ne pointe donc pas. Une Wiimote Plus en a un à l'intérieur ; une Wiimote plus ancienne prend l'accessoire MotionPlus.",
        "No tiene MotionPlus, así que no apunta. Un mando de Wii Plus lo lleva dentro; uno más antiguo admite el accesorio MotionPlus.",
    ),
    ("Second Wii Remote connected, battery {} of 4.", "Wiimote 2 connectée, pile à {} sur 4.", "Mando de Wii 2 conectado, pila a {} de 4."),
    ("No second Wii Remote yet. Press a button on it.", "Pas encore de Wiimote 2. Appuyez sur un de ses boutons.", "Aún no hay mando de Wii 2. Pulsa uno de sus botones."),
    ("Sensor bar", "Barre de capteurs", "Barra de sensores"),
    ("Below the screen", "Sous l'écran", "Debajo de la pantalla"),
    ("Above the screen", "Au-dessus de l'écran", "Encima de la pantalla"),
    ("Remote pointer speed", "Vitesse du pointeur de la Wiimote", "Puntero del mando Wii"),
    ("VR controllers", "Manettes RV", "Mandos de RV"),
    ("Players", "Joueurs", "Jugadores"),
    ("Gamepads are Classic Controllers", "Les manettes sont des manettes classiques", "Los mandos son mandos clásicos"),
    (
        "The game sees a Classic Controller, button for button: the gamepad's own buttons below do not count.",
        "Le jeu voit une manette classique, bouton pour bouton : les boutons de la manette choisis plus bas ne comptent pas.",
        "El juego ve un mando clásico, botón por botón: los botones del mando elegidos más abajo no cuentan.",
    ),
    ("Players on this computer", "Joueurs sur cet ordinateur", "Jugadores en este ordenador"),
    ("Player 1 on the keyboard alone", "Joueur 1 au clavier seulement", "Jugador 1 solo con el teclado"),
    (
        "With one player, every gamepad plays the same Wii Remote.",
        "Avec un seul joueur, toutes les manettes jouent la même Wiimote.",
        "Con un solo jugador, todos los mandos juegan el mismo mando Wii.",
    ),
    (
        "Each gamepad or Wii Remote is a player of its own, in the order they connect. Player 1 can use the keyboard and mouse as well.",
        "Chaque manette ou Wiimote est un joueur, dans l'ordre où elles se connectent. Le joueur 1 peut aussi utiliser le clavier et la souris.",
        "Cada mando o mando Wii es un jugador, en el orden en que se conectan. El jugador 1 también puede usar el teclado y el ratón.",
    ),
    (
        "The keyboard and mouse are player 1. Each gamepad or Wii Remote is one of the others, in the order they connect.",
        "Le clavier et la souris sont le joueur 1. Chaque manette ou Wiimote est l'un des autres, dans l'ordre où elles se connectent.",
        "El teclado y el ratón son el jugador 1. Cada mando o mando Wii es uno de los demás, en el orden en que se conectan.",
    ),
    ("Wii Remotes connected: {}.", "Wiimotes connectées : {}.", "Mandos Wii conectados: {}."),
    ("Pointer and sticks", "Pointeur et sticks", "Puntero y sticks"),
    ("Pointer", "Pointeur", "Puntero"),
    ("Stick pointer speed", "Vitesse du pointeur au stick", "Velocidad del puntero"),
    ("Stick deadzone", "Zone morte des sticks", "Zona muerta de los sticks"),
    ("Pointer stick deadzone", "Zone morte du stick pointeur", "Zona muerta del puntero"),
    ("Trigger threshold", "Seuil des gâchettes", "Umbral de los gatillos"),
    ("Motion and touchpad", "Mouvement et pavé tactile", "Movimiento y panel táctil"),
    ("Turning speed", "Vitesse de rotation", "Velocidad de giro"),
    ("Tilt the gamepad to steer", "Incliner la manette pour diriger", "Inclinar el mando para dirigir"),
    (
        "PlayStation and Switch pads. The pointer follows the gamepad while it points; clicking the right stick brings it back to the middle. Tilting steers the Star Ball and Fluzzard, level as the gamepad is held when each starts. In a headset, turning the right controller steers them the same way.",
        "Manettes PlayStation et Switch. Le pointeur suit la manette quand elle pointe ; un clic du stick droit le ramène au centre. L'inclinaison dirige la Boule étoile et Fluzzard, à plat comme la manette est tenue au départ. Dans un casque, tourner la manette droite les dirige de même.",
        "Mandos de PlayStation y Switch. El puntero sigue al mando mientras apunta; al pulsar el stick derecho vuelve al centro. Al inclinarlo se dirigen la Bola estelar y Fluzzard, nivelados según se sujeta el mando al empezar. Con un visor, girar el mando derecho los dirige igual.",
    ),
    ("Xbox", "Xbox", "Xbox"),
    ("PlayStation", "PlayStation", "PlayStation"),
    ("Nintendo Switch", "Nintendo Switch", "Nintendo Switch"),
    // HDR calibration.
    ("Peak brightness", "Luminosité max.", "Brillo máximo"),
    ("{v:.0} nits", "{v:.0} nits", "{v:.0} nits"),
    ("Automatic ({automatic:.0} nits)", "Automatique ({automatic:.0} nits)", "Automático ({automatic:.0} nits)"),
    ("Paper white", "Blanc papier", "Blanco papel"),
    ("Black level", "Niveau de noir", "Nivel de negro"),
    ("Max brightness", "Luminosité max.", "Brillo máximo"),
    ("Midpoint", "Point médian", "Punto medio"),
    ("Highlights", "Hautes lumières", "Luces altas"),
    ("Saturation", "Saturation", "Saturación"),
    ("Shadows", "Ombres", "Sombras"),
    ("As the game", "Comme le jeu", "Como el juego"),
    ("Automatic ({v})", "Automatique ({v})", "Automático ({v})"),
    ("Compare", "Comparer", "Comparar"),
    ("Without HDR", "Sans HDR", "Sin HDR"),
    ("Close", "Fermer", "Cerrar"),
    ("Reset", "Rétablir", "Restaurar"),
    ("Next", "Suivant", "Siguiente"),
    ("Step 1 of 4: Max Brightness", "Étape 1 sur 4 : Luminosité max.", "Paso 1 de 4: Brillo máximo"),
    ("Step 2 of 4: Paper White", "Étape 2 sur 4 : Blanc papier", "Paso 2 de 4: Blanco papel"),
    ("Step 3 of 4: Shadows", "Étape 3 sur 4 : Ombres", "Paso 3 de 4: Sombras"),
    ("Step 4 of 4: The World", "Étape 4 sur 4 : Le monde", "Paso 4 de 4: El mundo"),
    (
        "Windows says: brightest {}, over the whole screen {}, its own windows' white {}.",
        "Selon Windows : au plus {}, sur tout l'écran {}, blanc de ses fenêtres {}.",
        "Según Windows: máximo {}, en toda la pantalla {}, blanco de sus ventanas {}.",
    ),
    (
        "macOS says: the screen shows up to {} times the white of its own windows now.",
        "Selon macOS : l'écran affiche jusqu'à {} fois le blanc de ses fenêtres en ce moment.",
        "Según macOS: la pantalla muestra hasta {} veces el blanco de sus ventanas ahora.",
    ),
    (
        "macOS did not say what this screen can show.",
        "macOS n'a pas dit ce que cet écran peut afficher.",
        "macOS no ha dicho lo que esta pantalla puede mostrar.",
    ),
    (
        "Windows did not say what this screen can show.",
        "Windows n'a pas dit ce que cet écran peut afficher.",
        "Windows no ha dicho lo que esta pantalla puede mostrar.",
    ),
    (
        "How bright the HUD, menus and text are: the left box. Automatic is as bright as Windows shows its own windows (the right box). With the midpoint automatic, the world's white follows it.",
        "La luminosité de l'interface, des menus et du texte : la case de gauche. Automatique est aussi lumineux que les fenêtres de Windows (la case de droite). Avec le point médian automatique, le blanc du monde la suit.",
        "Lo brillantes que son la interfaz, los menús y el texto: el recuadro izquierdo. Automático es tan brillante como las ventanas de Windows (el recuadro derecho). Con el punto medio automático, el blanco del mundo lo sigue.",
    ),
    (
        "How bright the HUD, menus and text are: the left box. Automatic is as bright as macOS shows its own windows (the right box). With the midpoint automatic, the world's white follows it.",
        "La luminosité de l'interface, des menus et du texte : la case de gauche. Automatique est aussi lumineux que les fenêtres de macOS (la case de droite). Avec le point médian automatique, le blanc du monde la suit.",
        "Lo brillantes que son la interfaz, los menús y el texto: el recuadro izquierdo. Automático es tan brillante como las ventanas de macOS (el recuadro derecho). Con el punto medio automático, el blanco del mundo lo sigue.",
    ),
    (
        "All five stars should be seen against the black, the first only just. Raise the shadows if some cannot be seen; lower them if the first is plain to see.",
        "Les cinq étoiles doivent se voir sur le noir, la première tout juste. Montez les ombres si certaines ne se voient pas ; baissez-les si la première se voit nettement.",
        "Las cinco estrellas deben verse sobre el negro, la primera apenas. Sube las sombras si alguna no se ve; bájalas si la primera se ve claramente.",
    ),
    (
        "Seen on the game's own picture. The midpoint is how bright the world is (automatic: its white at paper white); highlights raise its brightest colours past white; saturation gives it more colour; glow is the light it adds. Compare shows the picture as without HDR on the left.",
        "Sur l'image du jeu. Le point médian est la luminosité du monde (automatique : son blanc au blanc papier) ; les hautes lumières montent ses couleurs les plus vives au-delà du blanc ; la saturation lui donne plus de couleur ; la lueur est la lumière qu'il ajoute. Comparer montre à gauche l'image sans HDR.",
        "Sobre la imagen del juego. El punto medio es lo brillante que es el mundo (automático: su blanco al blanco papel); las luces altas suben sus colores más vivos por encima del blanco; la saturación le da más color; el brillo es la luz que añade. Comparar muestra a la izquierda la imagen sin HDR.",
    ),
    (
        "How much is seen in the world's darkest places: raise it on a screen that hides them. The calibration has a test for it.",
        "Ce qui se voit dans les endroits les plus sombres du monde : montez-le sur un écran qui les cache. Le calibrage a une mire pour cela.",
        "Lo que se ve en los lugares más oscuros del mundo: súbelo en una pantalla que los oculte. La calibración tiene una prueba para ello.",
    ),
    (
        "The picture is not being shown in HDR: the test pictures are not at their true brightness.",
        "L'image n'est pas affichée en HDR : les mires ne sont pas à leur vraie luminosité.",
        "La imagen no se muestra en HDR: las imágenes de prueba no tienen su brillo real.",
    ),
    ("HDR Calibration", "Calibrage HDR", "Calibración HDR"),
    (
        "Raise it until the star in the bright box cannot be seen, then lower it until it just can.",
        "Montez jusqu'à ne plus voir l'étoile dans la case claire, puis baissez jusqu'à tout juste la voir.",
        "Súbelo hasta que no se vea la estrella del recuadro claro y bájalo hasta que apenas se vea.",
    ),
    (
        "How bright white is: this box. Automatic is as bright as Windows shows its own windows.",
        "La luminosité du blanc : cette case. Automatique est aussi lumineux que les fenêtres de Windows.",
        "Lo brillante que es el blanco: este recuadro. Automático es tan brillante como las ventanas de Windows.",
    ),
    (
        "Set it so that the star in the dark box can only just be seen.",
        "Réglez-le pour que l'étoile de la case sombre soit tout juste visible.",
        "Ajústalo para que la estrella del recuadro oscuro apenas se vea.",
    ),
    // The launcher's screens.
    ("Play", "Jouer", "Jugar"),
    ("Quit", "Quitter", "Salir"),
    ("Game Files", "Fichiers du jeu", "Archivos del juego"),
    ("Settings", "Réglages", "Ajustes"),
    ("Music", "Musique", "Música"),
    ("Check for Updates", "Mises à jour", "Actualizaciones"),
    ("Installed - {}", "Installé - {}", "Instalado - {}"),
    ("Game files needed", "Fichiers du jeu requis", "Se necesitan los archivos del juego"),
    ("{exe} not found", "{exe} introuvable", "No se encuentra {exe}"),
    ("HD textures not built", "Textures HD non construites", "Texturas HD sin crear"),
    ("Reading your game files...", "Lecture de vos fichiers de jeu...", "Leyendo tus archivos del juego..."),
    ("Playing now", "En cours de jeu", "Jugando ahora"),
    ("{title} is running", "{title} est lancé", "{title} está en marcha"),
    ("Show the game", "Afficher le jeu", "Mostrar el juego"),
    ("North America", "Amérique du Nord", "Norteamérica"),
    ("Europe", "Europe", "Europa"),
    ("Japan", "Japon", "Japón"),
    ("Asia", "Asie", "Asia"),
    ("Korea", "Corée", "Corea"),
    ("Unknown region", "Région inconnue", "Región desconocida"),
    ("Game Folder", "Dossier du jeu", "Carpeta del juego"),
    ("Disc Image", "Image disque", "Imagen de disco"),
    ("Common Key", "Clé commune", "Clave común"),
    ("Extract Disc", "Extraire le disque", "Extraer el disco"),
    ("Reload Look", "Recharger l'apparence", "Recargar la apariencia"),
    ("Import Save", "Importer une sauvegarde", "Importar partida"),
    ("Save Options", "Options de sauvegarde", "Opciones de partida"),
    ("Your game", "Votre jeu", "Tu juego"),
    (
        "An extracted game folder, or a disc image to extract one from (with its key file, for a .wbfs or .iso).",
        "Un dossier de jeu extrait, ou une image disque d'où l'extraire (avec son fichier de clé, pour un .wbfs ou un .iso).",
        "Una carpeta del juego extraída, o una imagen de disco de la que extraerla (con su archivo de clave, para un .wbfs o .iso).",
    ),
    ("Extracted game folder", "Dossier de jeu extrait", "Carpeta del juego extraída"),
    ("The folder holding 'files' and 'sys'", "Le dossier contenant 'files' et 'sys'", "La carpeta con 'files' y 'sys'"),
    ("Disc image", "Image disque", "Imagen de disco"),
    ("A .wbfs, .iso, .rvz or .wia of your disc", "Un .wbfs, .iso, .rvz ou .wia de votre disque", "Un .wbfs, .iso, .rvz o .wia de tu disco"),
    ("Common key file", "Fichier de clé commune", "Archivo de clave común"),
    ("The 16-byte key, for a .wbfs or .iso", "La clé de 16 octets, pour un .wbfs ou un .iso", "La clave de 16 bytes, para un .wbfs o .iso"),
    ("Extracting the game from your disc image...", "Extraction du jeu depuis votre image disque...", "Extrayendo el juego de tu imagen de disco..."),
    (
        "Extracting the game from your disc image: {done} of {total} files",
        "Extraction du jeu depuis votre image disque : {done} fichiers sur {total}",
        "Extrayendo el juego de tu imagen de disco: {done} de {total} archivos",
    ),
    ("Into {}", "Vers {}", "En {}"),
    (
        "The game plays from a folder: choose Extract Disc to copy it out of the disc image into one beside the launcher (about 1.3 GB).",
        "Le jeu se lance depuis un dossier : choisissez Extraire le disque pour le copier de l'image disque vers un dossier à côté du lanceur (environ 1,3 Go).",
        "El juego se ejecuta desde una carpeta: elige Extraer el disco para copiarlo de la imagen de disco a una carpeta junto al lanzador (unos 1,3 GB).",
    ),
    ("Read from your game", "Lu depuis votre jeu", "Leído de tu juego"),
    ("Reading fonts, pictures, sounds and music...", "Lecture des polices, images, sons et musiques...", "Leyendo fuentes, imágenes, sonidos y música..."),
    (
        "Everything you see and hear here comes from your game files:",
        "Tout ce que vous voyez et entendez ici vient de vos fichiers de jeu :",
        "Todo lo que ves y oyes aquí sale de tus archivos del juego:",
    ),
    ("Game program", "Programme du jeu", "Programa del juego"),
    ("Ready: {}", "Prêt : {}", "Listo: {}"),
    ("Not built yet. Expected here: {}", "Pas encore construit. Attendu ici : {}", "Aún no está creado. Se espera aquí: {}"),
    ("Settings file: {}", "Fichier des réglages : {}", "Archivo de ajustes: {}"),
    ("No game files there; keeping the look already loaded", "Pas de fichiers de jeu ici ; l'apparence déjà chargée est conservée", "No hay archivos del juego ahí; se mantiene la apariencia ya cargada"),
    ("Loaded the look from your game files", "Apparence chargée depuis vos fichiers de jeu", "Apariencia cargada de tus archivos del juego"),
    (
        "That folder lacks the game's font or button art; keeping the look already loaded",
        "Il manque à ce dossier la police ou les boutons du jeu ; l'apparence déjà chargée est conservée",
        "A esa carpeta le falta la fuente o los botones del juego; se mantiene la apariencia ya cargada",
    ),
    ("That music could not be read from your game files", "Cette musique n'a pas pu être lue dans vos fichiers de jeu", "No se ha podido leer esa música de tus archivos del juego"),
    ("The game stopped", "Le jeu s'est arrêté", "El juego se ha detenido"),
    ("The game is already running.", "Le jeu est déjà lancé.", "El juego ya está en marcha."),
    ("The game is already running, but its window isn't open yet.", "Le jeu est déjà lancé, mais sa fenêtre n'est pas encore ouverte.", "El juego ya está en marcha, pero su ventana aún no se ha abierto."),
    ("Couldn't start the game", "Impossible de lancer le jeu", "No se ha podido iniciar el juego"),
    ("Program: {}", "Programme : {}", "Programa: {}"),
    ("Close the game first, then restart the launcher.", "Fermez d'abord le jeu, puis redémarrez le lanceur.", "Cierra primero el juego y luego reinicia el lanzador."),
    (
        "The game is being extracted: restart the launcher when it is done.",
        "Le jeu est en cours d'extraction : redémarrez le lanceur une fois terminé.",
        "Se está extrayendo el juego: reinicia el lanzador cuando termine.",
    ),
    ("Couldn't restart the launcher", "Impossible de redémarrer le lanceur", "No se ha podido reiniciar el lanzador"),
    ("The game's window isn't open yet.", "La fenêtre du jeu n'est pas encore ouverte.", "La ventana del juego aún no se ha abierto."),
    ("Exit code {code}", "Code de sortie {code}", "Código de salida {code}"),
    ("The game was stopped", "Le jeu a été arrêté", "El juego se ha detenido"),
    ("Crash report: {}", "Rapport de plantage : {}", "Informe de error: {}"),
    ("Full log: {}", "Journal complet : {}", "Registro completo: {}"),
    ("Choose a file", "Choisissez un fichier", "Elige un archivo"),
    ("Pick it in the file window that just opened.", "Choisissez-le dans la fenêtre qui vient de s'ouvrir.", "Elígelo en la ventana de archivos que se acaba de abrir."),
    // Music.
    ("Shuffle", "Aléatoire", "Aleatorio"),
    ("Music is off", "La musique est coupée", "La música está desactivada"),
    ("Now playing: {name}", "En cours : {name}", "Sonando: {name}"),
    ("Nothing playing", "Aucune lecture", "No suena nada"),
    ("No music was found in your game files.", "Aucune musique trouvée dans vos fichiers de jeu.", "No se ha encontrado música en tus archivos del juego."),
    // Saves.
    ("1 star", "1 étoile", "1 estrella"),
    ("{n} stars", "{n} étoiles", "{n} estrellas"),
    ("The file is empty.", "Le fichier est vide.", "El archivo está vacío."),
    (
        "This is a save exported from a Wii (a data.bin file). It is locked with",
        "C'est une sauvegarde exportée d'une Wii (un fichier data.bin). Elle est verrouillée avec",
        "Es una partida exportada de una Wii (un archivo data.bin). Está bloqueada con",
    ),
    (
        "the console's own keys, which the launcher does not carry: it opens the file",
        "les clés de la console, que le lanceur n'a pas : il ouvre le fichier",
        "las claves de la consola, que el lanzador no tiene: abre el archivo",
    ),
    (
        "with a key file of yours (Save Options, Save Key File), then choose it again.",
        "avec un fichier de clé à vous (Options de sauvegarde, Fichier de clé), puis choisissez-la à nouveau.",
        "con un archivo de clave tuyo (Opciones de partida, Archivo de clave), y vuelve a elegirla.",
    ),
    (
        "Or import it into Dolphin first (Tools, Import Wii Save), then choose the",
        "Ou importez-la d'abord dans Dolphin (Outils, Importer une sauvegarde Wii), puis choisissez le",
        "O impórtala primero en Dolphin (Herramientas, Importar partida de Wii) y elige el",
    ),
    (
        "GameData.bin that Dolphin keeps, or Dolphin's save folder.",
        "GameData.bin que garde Dolphin, ou le dossier de sauvegarde de Dolphin.",
        "GameData.bin que guarda Dolphin, o la carpeta de partidas de Dolphin.",
    ),
    (
        "The save key file you chose does not open this save (a data.bin file).",
        "Le fichier de clé choisi n'ouvre pas cette sauvegarde (un fichier data.bin).",
        "El archivo de clave elegido no abre esta partida (un archivo data.bin).",
    ),
    (
        "Choose another one in Save Options, Save Key File.",
        "Choisissez-en un autre dans Options de sauvegarde, Fichier de clé.",
        "Elige otro en Opciones de partida, Archivo de clave.",
    ),
    ("Save Key File", "Fichier de clé", "Archivo de clave"),
    ("The save key file is chosen.", "Le fichier de clé est choisi.", "El archivo de clave está elegido."),
    ("The save key file does not open this data.bin", "Le fichier de clé n'ouvre pas ce data.bin", "El archivo de clave no abre este data.bin"),
    ("The save key file cannot be used", "Le fichier de clé est inutilisable", "El archivo de clave no se puede usar"),
    (
        "Choose the key file for a console's data.bin",
        "Choisissez le fichier de clé d'un data.bin de console",
        "Elige el archivo de clave de un data.bin de consola",
    ),
    ("This is the save's picture file (banner.bin), not the save.", "C'est le fichier d'image de la sauvegarde (banner.bin), pas la sauvegarde.", "Es el archivo de imagen de la partida (banner.bin), no la partida."),
    ("The save itself is called {SAVE_FILE}.", "La sauvegarde elle-même s'appelle {SAVE_FILE}.", "La partida en sí se llama {SAVE_FILE}."),
    (
        "This is a zip file, which the launcher does not open.",
        "C'est un fichier zip, que le lanceur n'ouvre pas.",
        "Es un archivo zip, que el lanzador no abre.",
    ),
    (
        "Take {SAVE_FILE} out of it first, then choose that file.",
        "Sortez-en d'abord {SAVE_FILE}, puis choisissez ce fichier.",
        "Saca primero {SAVE_FILE} de él y elige después ese archivo.",
    ),
    (
        "This is the console's settings file (SYSCONF), not the save.",
        "C'est le fichier de réglages de la console (SYSCONF), pas la sauvegarde.",
        "Es el archivo de ajustes de la consola (SYSCONF), no la partida.",
    ),
    ("This is a zip file", "C'est un fichier zip", "Es un archivo zip"),
    ("This is the console's settings file, not the save", "C'est le fichier de réglages de la console, pas la sauvegarde", "Es el archivo de ajustes de la consola, no la partida"),
    (
        "Another program has the file open (Dolphin does while it plays a game). Close it there, then try again.",
        "Un autre programme a ouvert le fichier (Dolphin le fait pendant une partie). Fermez-le là, puis réessayez.",
        "Otro programa tiene abierto el archivo (Dolphin lo hace mientras juega). Ciérralo allí e inténtalo de nuevo.",
    ),
    ("The file is only {n} bytes long; a save is {size} bytes.", "Le fichier ne fait que {n} octets ; une sauvegarde en fait {size}.", "El archivo solo tiene {n} bytes; una partida tiene {size}."),
    ("It was cut short or damaged.", "Il a été tronqué ou endommagé.", "Está incompleto o dañado."),
    ("The file is {n} bytes long; a save is {size} bytes.", "Le fichier fait {n} octets ; une sauvegarde en fait {size}.", "El archivo tiene {n} bytes; una partida tiene {size}."),
    ("It is not a save of this game.", "Ce n'est pas une sauvegarde de ce jeu.", "No es una partida de este juego."),
    ("This does not look like a save of this game.", "Ceci ne ressemble pas à une sauvegarde de ce jeu.", "No parece una partida de este juego."),
    (
        "The save is damaged: its check number does not match what is in it.",
        "La sauvegarde est endommagée : son nombre de contrôle ne correspond pas à son contenu.",
        "La partida está dañada: su número de control no coincide con su contenido.",
    ),
    ("The game would not accept it.", "Le jeu ne l'accepterait pas.", "El juego no la aceptaría."),
    ("The save is damaged: {what}.", "La sauvegarde est endommagée : {what}.", "La partida está dañada: {what}."),
    ("The save file is empty", "Le fichier de sauvegarde est vide", "El archivo de partida está vacío"),
    ("This is a console's locked data.bin", "C'est le data.bin verrouillé d'une console", "Es el data.bin bloqueado de una consola"),
    ("This is the picture file, not the save", "C'est le fichier d'image, pas la sauvegarde", "Es el archivo de imagen, no la partida"),
    ("The save file is cut short", "Le fichier de sauvegarde est tronqué", "El archivo de partida está incompleto"),
    ("The save file is the wrong size", "Le fichier de sauvegarde n'a pas la bonne taille", "El archivo de partida no tiene el tamaño correcto"),
    ("This is not a save of this game", "Ce n'est pas une sauvegarde de ce jeu", "No es una partida de este juego"),
    ("The save is damaged: its check number is wrong", "La sauvegarde est endommagée : son nombre de contrôle est faux", "La partida está dañada: su número de control es incorrecto"),
    ("The save is damaged: {what}", "La sauvegarde est endommagée : {what}", "La partida está dañada: {what}"),
    ("a file's settings block is broken", "le bloc de réglages d'un fichier est abîmé", "el bloque de ajustes de un archivo está roto"),
    ("a file's progress block is broken", "le bloc de progression d'un fichier est abîmé", "el bloque de progreso de un archivo está roto"),
    ("a file's settings block is missing a part", "il manque une partie au bloc de réglages d'un fichier", "al bloque de ajustes de un archivo le falta una parte"),
    ("by hand", "à la main", "a mano"),
    ("before playing", "avant de jouer", "antes de jugar"),
    (
        "The launcher and the game each keep their own last {AUTOMATIC_BACKUPS_KEPT}.",
        "Le lanceur et le jeu gardent chacun leurs {AUTOMATIC_BACKUPS_KEPT} dernières.",
        "El lanzador y el juego guardan cada uno sus últimas {AUTOMATIC_BACKUPS_KEPT}.",
    ),
    ("No backups yet.", "Aucune copie de sécurité pour l'instant.", "Aún no hay copias de seguridad."),
    ("1 backup, made by hand.", "1 copie de sécurité, faite à la main.", "1 copia de seguridad, hecha a mano."),
    ("1 backup. {kept}", "1 copie de sécurité. {kept}", "1 copia de seguridad. {kept}"),
    ("{n} backups. {kept}", "{n} copies de sécurité. {kept}", "{n} copias de seguridad. {kept}"),
    ("{n} backups, {by_hand} made by hand. {kept}", "{n} copies de sécurité, dont {by_hand} faites à la main. {kept}", "{n} copias de seguridad, {by_hand} hechas a mano. {kept}"),
    (
        "A backup of your save could not be made first ({e}). Your save was not changed.",
        "Une copie de sécurité de votre sauvegarde n'a pas pu être faite d'abord ({e}). Votre sauvegarde n'a pas changé.",
        "No se ha podido hacer antes una copia de seguridad de tu partida ({e}). Tu partida no ha cambiado.",
    ),
    ("{e}. Your save was not changed.", "{e}. Votre sauvegarde n'a pas changé.", "{e}. Tu partida no ha cambiado."),
    (
        "The picture file the game keeps beside its save could not be made. Your save was not changed.",
        "Le fichier d'image que le jeu garde à côté de sa sauvegarde n'a pas pu être créé. Votre sauvegarde n'a pas changé.",
        "No se ha podido crear el archivo de imagen que el juego guarda junto a su partida. Tu partida no ha cambiado.",
    ),
    ("The backup could not be read ({e}).", "La copie de sécurité n'a pas pu être lue ({e}).", "No se ha podido leer la copia de seguridad ({e})."),
    ("The backup could not be made ({e}).", "La copie de sécurité n'a pas pu être faite ({e}).", "No se ha podido hacer la copia de seguridad ({e})."),
    ("The save could not be written there ({e}).", "La sauvegarde n'a pas pu être écrite là ({e}).", "No se ha podido escribir la partida ahí ({e})."),
    ("No save was found there.", "Aucune sauvegarde trouvée là.", "No se ha encontrado ninguna partida ahí."),
    ("Choose the {SAVE_FILE} file itself, or a folder that holds it.", "Choisissez le fichier {SAVE_FILE} lui-même, ou un dossier qui le contient.", "Elige el archivo {SAVE_FILE} en sí, o una carpeta que lo contenga."),
    ("The file could not be read ({e}).", "Le fichier n'a pas pu être lu ({e}).", "No se ha podido leer el archivo ({e})."),
    ("just now", "à l'instant", "ahora mismo"),
    ("{} min ago", "il y a {} min", "hace {} min"),
    ("{} h ago", "il y a {} h", "hace {} h"),
    ("{} days ago", "il y a {} jours", "hace {} días"),
    // Updates.
    (
        "NVIDIA DLSS: the DLSS upscaler is NVIDIA's own, used through NVIDIA Streamline.",
        "NVIDIA DLSS : la mise à l'échelle DLSS appartient à NVIDIA et passe par NVIDIA Streamline.",
        "NVIDIA DLSS: el escalador DLSS es de NVIDIA y se usa a través de NVIDIA Streamline.",
    ),
    ("Check Now", "Vérifier", "Comprobar"),
    ("Restart the Launcher", "Redémarrer le lanceur", "Reiniciar el lanzador"),
    ("Continue Update", "Continuer la mise à jour", "Continuar la actualización"),
    ("Update Now", "Mettre à jour", "Actualizar ahora"),
    ("Go Back", "Revenir en arrière", "Volver atrás"),
    ("Check at Start", "Au démarrage", "Al iniciar"),
    ("Install by Itself", "Installer seul", "Instalar solo"),
    ("Follow", "Suivre", "Seguir"),
    ("Updates", "Mises à jour", "Actualizaciones"),
    ("Can't update this copy", "Cette copie ne peut pas être mise à jour", "Esta copia no se puede actualizar"),
    ("Not available", "Non disponible", "No disponible"),
    ("Not checked yet", "Pas encore vérifié", "Aún no se ha comprobado"),
    ("Checking...", "Vérification...", "Comprobando..."),
    ("Up to date", "À jour", "Actualizado"),
    ("No release yet", "Aucune version publiée", "Aún no hay versiones"),
    ("{} is available", "{} est disponible", "{} está disponible"),
    ("Could not check", "Vérification impossible", "No se ha podido comprobar"),
    ("Step {} of {}", "Étape {} sur {}", "Paso {} de {}"),
    ("{} installed", "{} installé", "{} instalado"),
    ("The update did not work", "La mise à jour a échoué", "La actualización ha fallado"),
    ("An update was broken off", "Une mise à jour a été interrompue", "Se ha interrumpido una actualización"),
    ("Going back...", "Retour en arrière...", "Volviendo atrás..."),
    ("Installed", "Installé", "Instalado"),
    ("{}, before the first release", "{}, avant la première version", "{}, antes de la primera versión"),
    ("{}, made {}", "{}, faite {}", "{}, creada {}"),
    ("Reading...", "Lecture...", "Leyendo..."),
    ("Not known", "Inconnu", "Desconocido"),
    ("Not known: not in a checkout", "Inconnu : pas dans une copie de travail", "Desconocido: no está en una copia de trabajo"),
    ("Version", "Version", "Versión"),
    ("Commit", "Commit", "Commit"),
    ("State", "État", "Estado"),
    (
        "Build the project from its checkout, or get a new copy of the launcher, to use updates.",
        "Construisez le projet depuis sa copie de travail, ou procurez-vous une nouvelle copie du lanceur, pour les mises à jour.",
        "Crea el proyecto desde su copia de trabajo, o consigue una copia nueva del lanzador, para usar las actualizaciones.",
    ),
    ("Check at start", "Vérifier au démarrage", "Comprobar al iniciar"),
    ("Install by itself", "Installer tout seul", "Instalar solo"),
    ("Only numbered releases are offered.", "Seules les versions numérotées sont proposées.", "Solo se ofrecen las versiones numeradas."),
    (
        "The newest work is offered as soon as it lands, before it is in a release.",
        "Le travail le plus récent est proposé dès qu'il arrive, avant d'être dans une version.",
        "Lo más reciente se ofrece en cuanto llega, antes de estar en una versión.",
    ),
    (
        "Nothing about you is sent: the launcher only asks GitHub, through git, which versions exist.",
        "Rien sur vous n'est envoyé : le lanceur demande seulement à GitHub, via git, quelles versions existent.",
        "No se envía nada sobre ti: el lanzador solo pregunta a GitHub, mediante git, qué versiones hay.",
    ),
    ("Credits", "Crédits", "Créditos"),
    ("Log: {}", "Journal : {}", "Registro: {}"),
    ("Not checked yet. Choose Check Now.", "Pas encore vérifié. Choisissez Vérifier.", "Aún no se ha comprobado. Elige Comprobar."),
    ("Putting the version from before back...", "Remise en place de la version précédente...", "Restaurando la versión anterior..."),
    ("Asking GitHub which versions there are...", "Demande à GitHub des versions disponibles...", "Preguntando a GitHub qué versiones hay..."),
    ("checked {}", "vérifié {}", "comprobado {}"),
    ("No release has been published yet.", "Aucune version n'a encore été publiée.", "Aún no se ha publicado ninguna versión."),
    (
        "Checked {}. Nothing to install: the launcher will offer the first one when it comes.",
        "Vérifié {}. Rien à installer : le lanceur proposera la première version dès sa sortie.",
        "Comprobado {}. Nada que instalar: el lanzador ofrecerá la primera versión cuando salga.",
    ),
    ("New release", "Nouvelle version", "Nueva versión"),
    ("Checked", "Vérifié", "Comprobado"),
    ("New", "Nouveau", "Nuevo"),
    ("and {more} more", "et {more} de plus", "y {more} más"),
    ("Nothing was changed.", "Rien n'a été modifié.", "No se ha cambiado nada."),
    ("Step", "Étape", "Paso"),
    ("{} of {}: {}", "{} sur {} : {}", "{} de {}: {}"),
    ("Time taken", "Durée", "Tiempo empleado"),
    (
        "You can keep playing meanwhile: Play uses the old game until the new one is ready. Closing the launcher stops the update, and the next start can go on or go back.",
        "Vous pouvez continuer à jouer : Jouer utilise l'ancien jeu jusqu'à ce que le nouveau soit prêt. Fermer le lanceur arrête la mise à jour, et le prochain démarrage pourra la continuer ou revenir en arrière.",
        "Puedes seguir jugando mientras tanto: Jugar usa el juego antiguo hasta que el nuevo esté listo. Cerrar el lanzador detiene la actualización, y el próximo inicio podrá continuarla o volver atrás.",
    ),
    ("Updated to", "Mis à jour vers", "Actualizado a"),
    ("Restarting in {left} s.", "Redémarrage dans {left} s.", "Reiniciando en {left} s."),
    ("Restart the launcher to use the new version.", "Redémarrez le lanceur pour utiliser la nouvelle version.", "Reinicia el lanzador para usar la versión nueva."),
    ("The old version is still here and works.", "L'ancienne version est toujours là et fonctionne.", "La versión antigua sigue aquí y funciona."),
    (
        "Going back to the old version did not work by itself: {why} The next start of the launcher offers to go on or go back.",
        "Le retour à l'ancienne version n'a pas fonctionné tout seul : {why} Le prochain démarrage du lanceur proposera de continuer ou de revenir en arrière.",
        "La vuelta a la versión antigua no ha funcionado sola: {why} El próximo inicio del lanzador ofrecerá continuar o volver atrás.",
    ),
    ("Broken off", "Interrompue", "Interrumpida"),
    ("an update to {}", "une mise à jour vers {}", "una actualización a {}"),
    (
        "The launcher was closed while it was being installed. Continue Update carries on from there; Go Back puts the version from before back.",
        "Le lanceur a été fermé pendant l'installation. Continuer la mise à jour reprend à cet endroit ; Revenir en arrière remet la version précédente.",
        "El lanzador se cerró durante la instalación. Continuar la actualización sigue desde ahí; Volver atrás restaura la versión anterior.",
    ),
    (
        "To install it, first choose your extracted game folder on the Game Files screen: the update is built from your own game files.",
        "Pour l'installer, choisissez d'abord votre dossier de jeu extrait dans l'écran Fichiers du jeu : la mise à jour est construite à partir de vos fichiers.",
        "Para instalarla, elige primero tu carpeta del juego extraída en la pantalla Archivos del juego: la actualización se crea con tus propios archivos.",
    ),
    (
        "It is installed by itself. It is built on this PC from your own game files, which takes a while, and you can keep playing meanwhile.",
        "Elle s'installe toute seule. Elle est construite sur ce PC à partir de vos fichiers de jeu, ce qui prend un moment, et vous pouvez continuer à jouer.",
        "Se instala sola. Se crea en este PC con tus propios archivos del juego, lo que tarda un rato, y puedes seguir jugando mientras tanto.",
    ),
    (
        "Choose Update Now to install it. It is built on this PC from your own game files, which takes a while, and you can keep playing meanwhile.",
        "Choisissez Mettre à jour pour l'installer. Elle est construite sur ce PC à partir de vos fichiers de jeu, ce qui prend un moment, et vous pouvez continuer à jouer.",
        "Elige Actualizar ahora para instalarla. Se crea en este PC con tus propios archivos del juego, lo que tarda un rato, y puedes seguir jugando mientras tanto.",
    ),
    ("Close during an update?", "Fermer pendant une mise à jour ?", "¿Cerrar durante una actualización?"),
    ("Keep Updating", "Continuer", "Seguir actualizando"),
    ("Close during an extraction?", "Fermer pendant une extraction ?", "¿Cerrar durante una extracción?"),
    ("Keep Extracting", "Continuer", "Seguir extrayendo"),
    ("An update is being installed.", "Une mise à jour est en cours d'installation.", "Se está instalando una actualización."),
    ("If you close the launcher now it stops, and the next time", "Si vous fermez le lanceur maintenant, elle s'arrête, et la prochaine fois", "Si cierras ahora el lanzador, se detiene, y la próxima vez"),
    ("you open it you can go on with the update or go back.", "vous pourrez continuer la mise à jour ou revenir en arrière.", "que lo abras podrás continuarla o volver atrás."),
    ("The game is being extracted from your disc image.", "Le jeu est en cours d'extraction depuis votre image disque.", "Se está extrayendo el juego de tu imagen de disco."),
    ("If you close the launcher now it stops, and what it", "Si vous fermez le lanceur maintenant, elle s'arrête, et ce qui", "Si cierras ahora el lanzador, se detiene, y lo que"),
    ("extracted so far is cleared away.", "a déjà été extrait est effacé.", "ya se haya extraído se borra."),
    ("Close Anyway", "Fermer quand même", "Cerrar de todos modos"),
    ("{} is installed.", "{} est installé.", "{} está instalado."),
    ("Restarting in {left} s", "Redémarrage dans {left} s", "Reiniciando en {left} s"),
    ("Update installed", "Mise à jour installée", "Actualización instalada"),
    ("Stay Here", "Rester ici", "Quedarse aquí"),
    ("Releases", "Versions", "Versiones"),
    ("Nightly", "Quotidienne", "Diaria"),
    // Text speeds and what the game does in the background.
    ("Faster", "Plus rapide", "Más rápida"),
    ("Instant", "Instantanée", "Instantánea"),
    ("Keep running", "Continuer", "Seguir"),
    ("Mute", "Couper le son", "Silenciar"),
    ("Pause", "Pause", "Pausa"),
    // Actions.
    ("Move Up", "Avancer", "Avanzar"),
    ("Move Down", "Reculer", "Retroceder"),
    ("Move Left", "Aller à gauche", "Ir a la izquierda"),
    ("Move Right", "Aller à droite", "Ir a la derecha"),
    ("Jump", "Sauter", "Saltar"),
    ("Shoot, Tongue", "Tirer, langue", "Disparar, lengua"),
    ("Crouch", "S'accroupir", "Agacharse"),
    ("Center Camera", "Recentrer", "Centrar cámara"),
    ("1 Button", "Bouton 1", "Botón 1"),
    ("2 Button", "Bouton 2", "Botón 2"),
    ("Pause (Minus)", "Pause (Moins)", "Pausa (Menos)"),
    ("Look Around", "Regarder", "Mirar"),
    ("Camera Back", "Vue de dos", "Vista detrás"),
    ("Camera Left", "Caméra gauche", "Cámara izq."),
    ("Camera Right", "Caméra droite", "Cámara der."),
    ("Spin", "Tourbillonner", "Girar"),
    ("Stick Up", "Stick haut", "Stick arriba"),
    ("Stick Down", "Stick bas", "Stick abajo"),
    ("Stick Left", "Stick gauche", "Stick izquierda"),
    ("Stick Right", "Stick droite", "Stick derecha"),
    ("A Button", "Bouton A", "Botón A"),
    ("B Button", "Bouton B", "Botón B"),
    ("Z Button", "Bouton Z", "Botón Z"),
    ("C Button", "Bouton C", "Botón C"),
    ("+ Button", "Bouton +", "Botón +"),
    ("- Button", "Bouton -", "Botón -"),
    ("Shake", "Secouer", "Agitar"),
    ("Nunchuk Shake", "Secouer le Nunchuk", "Agitar el Nunchuk"),
    ("Sprint", "Sprinter", "Esprintar"),
    ("Shoot, Back", "Tirer, Retour", "Disparar, Atrás"),
    ("Grab, Interact", "Saisir, Interagir", "Agarrar, Usar"),
    ("Lock On", "Verrouiller", "Fijar objetivo"),
    ("Objectives", "Objectifs", "Objetivos"),
    ("Next Item", "Objet suivant", "Objeto siguiente"),
    ("Previous Item", "Objet précédent", "Objeto anterior"),
    ("Zoom In, Brake", "Zoom, Freiner", "Acercar, Frenar"),
    ("Jump, Zoom Out", "Sauter, Dézoomer", "Saltar, Alejar"),
    ("Right Punch", "Poing droit", "Puño derecho"),
    ("Left Punch", "Poing gauche", "Puño izquierdo"),
    ("Shake with the gamepad", "Secouer avec la manette", "Agitar con el mando"),
    (
        "PlayStation and Switch pads. The pointer follows the gamepad while it points.",
        "Manettes PlayStation et Switch. Le pointeur suit la manette quand elle pointe.",
        "Mandos de PlayStation y Switch. El puntero sigue al mando mientras apunta.",
    ),
    // Keys, mouse buttons and pad inputs.
    ("Up", "Haut", "Arriba"),
    ("Down", "Bas", "Abajo"),
    ("Left", "Gauche", "Izquierda"),
    ("Right", "Droite", "Derecha"),
    ("Space", "Espace", "Espacio"),
    ("Enter", "Entrée", "Intro"),
    ("Backspace", "Retour arr.", "Retroceso"),
    ("Caps Lock", "Verr. Maj", "Bloq Mayús"),
    ("L Shift", "Maj G", "Mayús izq."),
    ("R Shift", "Maj D", "Mayús der."),
    ("L Ctrl", "Ctrl G", "Ctrl izq."),
    ("R Ctrl", "Ctrl D", "Ctrl der."),
    ("L Alt", "Alt G", "Alt izq."),
    ("R Alt", "Alt Gr", "Alt der."),
    ("Insert", "Inser", "Insert"),
    ("Delete", "Suppr", "Supr"),
    ("Home", "Origine", "Inicio"),
    ("End", "Fin", "Fin"),
    ("Page Up", "Page préc.", "Re Pág"),
    ("Page Down", "Page suiv.", "Av Pág"),
    ("Num Enter", "Entrée num.", "Intro num."),
    ("Left Click", "Clic gauche", "Clic izquierdo"),
    ("Right Click", "Clic droit", "Clic derecho"),
    ("Middle Click", "Clic du milieu", "Clic central"),
    ("Mouse 4", "Souris 4", "Ratón 4"),
    ("Mouse 5", "Souris 5", "Ratón 5"),
    ("A / Cross", "A / Croix", "A / Equis"),
    ("B / Circle", "B / Rond", "B / Círculo"),
    ("Y / Triangle", "Y / Triangle", "Y / Triángulo"),
    ("X / Square", "X / Carré", "X / Cuadrado"),
    ("Back / Share", "Retour / Share", "Atrás / Share"),
    ("Start / Options", "Start / Options", "Start / Opciones"),
    ("Guide", "Guide", "Guía"),
    ("L Stick Click", "Clic stick G", "Clic stick I"),
    ("R Stick Click", "Clic stick D", "Clic stick D"),
    ("D-Pad Up", "Croix ↑", "Cruceta ↑"),
    ("D-Pad Down", "Croix ↓", "Cruceta ↓"),
    ("D-Pad Left", "Croix ←", "Cruceta ←"),
    ("D-Pad Right", "Croix →", "Cruceta →"),
    ("L Stick X", "Stick G X", "Stick I X"),
    ("L Stick Y", "Stick G Y", "Stick I Y"),
    ("R Stick X", "Stick D X", "Stick D X"),
    ("R Stick Y", "Stick D Y", "Stick D Y"),
    ("L Stick", "Stick G", "Stick I"),
    ("R Stick", "Stick D", "Stick D"),
    ("L Stick Up", "Stick G ↑", "Stick I ↑"),
    ("L Stick Down", "Stick G ↓", "Stick I ↓"),
    ("L Stick Left", "Stick G ←", "Stick I ←"),
    ("L Stick Right", "Stick G →", "Stick I →"),
    ("R Stick Up", "Stick D ↑", "Stick D ↑"),
    ("R Stick Down", "Stick D ↓", "Stick D ↓"),
    ("R Stick Left", "Stick D ←", "Stick D ←"),
    ("R Stick Right", "Stick D →", "Stick D →"),
    ("View", "Affichage", "Vista"),
    ("Cross", "Croix", "Equis"),
    ("Circle", "Rond", "Círculo"),
    ("Triangle", "Triangle", "Triángulo"),
    ("Square", "Carré", "Cuadrado"),
    ("Create", "Créer", "Crear"),
    ("Options", "Options", "Opciones"),
    ("Minus", "Moins", "Menos"),
    ("Plus", "Plus", "Más"),
    ("Touch controllers", "Manettes Touch", "Mandos Touch"),
    ("Index controllers", "Manettes Index", "Mandos Index"),
    ("Vive wands", "Manettes Vive", "Mandos Vive"),
    ("Mixed Reality controllers", "Manettes Mixed Reality", "Mandos Mixed Reality"),
    // Screens, monitors and HDR.
    ("Primary monitor", "Moniteur principal", "Monitor principal"),
    ("{}, primary", "{}, principal", "{}, principal"),
    // The monitor list's names: as short as the English, to fit as it does.
    ("{} ({}, primary)", "{} ({}, princ.)", "{} ({}, ppal.)"),
    ("Windows does not say whether this screen can show HDR.", "Windows n'indique pas si cet écran peut afficher le HDR.", "Windows no indica si esta pantalla puede mostrar HDR."),
    (
        "Linux does not say whether this screen can show HDR: the picture is HDR where the desktop offers it (KDE Plasma 6 on Wayland, gamescope), else SDR.",
        "Linux n'indique pas si cet écran peut afficher le HDR : l'image est en HDR là où le bureau le permet (KDE Plasma 6 sous Wayland, gamescope), sinon en SDR.",
        "Linux no indica si esta pantalla puede mostrar HDR: la imagen es HDR donde el escritorio lo ofrece (KDE Plasma 6 en Wayland, gamescope) y SDR en los demás casos.",
    ),
    ("This screen cannot show HDR.", "Cet écran ne peut pas afficher le HDR.", "Esta pantalla no puede mostrar HDR."),
    ("macOS does not say whether this screen can show HDR.", "macOS n'indique pas si cet écran peut afficher le HDR.", "macOS no indica si esta pantalla puede mostrar HDR."),
    (
        "This screen cannot show HDR. If it is an external screen that can, turn on High Dynamic Range for it in System Settings, under Displays.",
        "Cet écran ne peut pas afficher le HDR. S'il s'agit d'un écran externe qui le peut, activez Haute plage dynamique pour lui dans Réglages Système, sous Moniteurs.",
        "Esta pantalla no puede mostrar HDR. Si es una pantalla externa que puede, activa Alto rango dinámico para ella en Ajustes del Sistema, en Pantallas.",
    ),
    (
        "On a Mac the picture goes to the screen as extended dynamic range (EDR). 203 nits stands for the white of the Mac's own windows, and max brightness for how far above it the screen reaches now, which follows the brightness setting.",
        "Sur un Mac, l'image est envoyée à l'écran en plage dynamique étendue (EDR). 203 nits correspondent au blanc des fenêtres du Mac, et la luminosité max. à la hauteur que l'écran atteint au-dessus, qui suit le réglage de luminosité.",
        "En un Mac, la imagen va a la pantalla con rango dinámico extendido (EDR). 203 nits equivalen al blanco de las ventanas del Mac, y el brillo máximo a lo que la pantalla alcanza por encima, que sigue el ajuste de brillo.",
    ),
    (
        "HDR is off for this screen: turn it on in System Settings, under Displays.",
        "Le HDR est désactivé pour cet écran : activez-le dans Réglages Système, sous Moniteurs.",
        "El HDR está desactivado en esta pantalla: actívalo en Ajustes del Sistema, en Pantallas.",
    ),
    ("VR is not available on macOS.", "La RV n'est pas disponible sur macOS.", "La RV no está disponible en macOS."),
    (
        "HDR is off for this screen: turn it on in Windows' display settings.",
        "Le HDR est désactivé pour cet écran : activez-le dans les paramètres d'affichage de Windows.",
        "El HDR está desactivado en esta pantalla: actívalo en la configuración de pantalla de Windows.",
    ),
    // The game's settings menu.
    ("Gamepad connected", "Manette connectée", "Mando conectado"),
    ("Couldn't save your settings. Trying again...", "Impossible d'enregistrer vos réglages. Nouvel essai...", "No se han podido guardar tus ajustes. Reintentando..."),
    ("VR mode comes on the next time the game starts.", "Le mode RV s'active au prochain démarrage du jeu.", "El modo RV se activa la próxima vez que se inicie el juego."),
    ("VR mode goes off the next time the game starts.", "Le mode RV se désactive au prochain démarrage du jeu.", "El modo RV se desactiva la próxima vez que se inicie el juego."),
    ("What you did since the game last saved is lost.", "Ce que vous avez fait depuis la dernière sauvegarde du jeu sera perdu.", "Se perderá lo que hayas hecho desde la última vez que el juego guardó."),
    ("Restart the game?", "Redémarrer le jeu ?", "¿Reiniciar el juego?"),
    ("Quit the game?", "Quitter le jeu ?", "¿Salir del juego?"),
    ("Keep Playing", "Continuer à jouer", "Seguir jugando"),
    // The launcher's messages.
    ("Settings file damaged", "Fichier des réglages endommagé", "Archivo de ajustes dañado"),
    (
        "Your settings file could not be read, so the launcher started with the standard settings.",
        "Votre fichier des réglages n'a pas pu être lu : le lanceur a démarré avec les réglages standard.",
        "No se ha podido leer tu archivo de ajustes, así que el lanzador se ha iniciado con los ajustes estándar.",
    ),
    ("The damaged file was kept: {}", "Le fichier endommagé a été conservé : {}", "Se ha conservado el archivo dañado: {}"),
    ("Couldn't save settings: {e}", "Impossible d'enregistrer les réglages : {e}", "No se han podido guardar los ajustes: {e}"),
    ("Choose them on the Game Files screen, then press Play again.", "Choisissez-les dans l'écran Fichiers du jeu, puis appuyez de nouveau sur Jouer.", "Elígelos en la pantalla Archivos del juego y vuelve a pulsar Jugar."),
    ("Couldn't save settings", "Impossible d'enregistrer les réglages", "No se han podido guardar los ajustes"),
    ("Game not built yet", "Jeu pas encore construit", "El juego aún no está creado"),
    ("The game program hasn't been built yet, so there is nothing to start.", "Le programme du jeu n'est pas encore construit : il n'y a rien à lancer.", "El programa del juego aún no está creado, así que no hay nada que iniciar."),
    ("Your settings are saved and will be used once it exists.", "Vos réglages sont enregistrés et serviront dès qu'il existera.", "Tus ajustes están guardados y se usarán cuando exista."),
    ("Expected: {}", "Attendu : {}", "Se espera: {}"),
    ("Couldn't extract the game", "Impossible d'extraire le jeu", "No se ha podido extraer el juego"),
    ("Extracting the game from your disc image", "Extraction du jeu depuis votre image disque", "Extrayendo el juego de tu imagen de disco"),
    ("Game extracted: {} files, in {}", "Jeu extrait : {} fichiers, dans {}", "Juego extraído: {} archivos, en {}"),
    (
        "Game extracted into {}; the folder you chose meanwhile stays the game folder",
        "Jeu extrait dans {} ; le dossier choisi entre-temps reste le dossier du jeu",
        "Juego extraído en {}; la carpeta que elegiste mientras tanto sigue siendo la del juego",
    ),
    ("Choose your extracted game folder", "Choisissez votre dossier de jeu extrait", "Elige tu carpeta del juego extraída"),
    ("Choose your disc image", "Choisissez votre image disque", "Elige tu imagen de disco"),
    ("Disc images", "Images disque", "Imágenes de disco"),
    ("All files", "Tous les fichiers", "Todos los archivos"),
    ("Choose your common key file", "Choisissez votre fichier de clé commune", "Elige tu archivo de clave común"),
    ("Choose the common key file for this disc image", "Choisissez le fichier de clé commune de cette image disque", "Elige el archivo de clave común de esta imagen de disco"),
    ("Key files", "Fichiers de clé", "Archivos de clave"),
    ("Choose the texture pack's folder", "Choisissez le dossier du pack de textures", "Elige la carpeta del paquete de texturas"),
    ("The launcher's own folder can't be told.", "Le dossier du lanceur est introuvable.", "No se puede saber la carpeta del lanzador."),
    (
        "The launcher will copy the game out of\n{}\ninto\n{}\n(about 1.3 GB).\n\nThis takes up to a minute, with nothing on screen; the launcher opens when it is done.",
        "Le lanceur va copier le jeu de\n{}\nvers\n{}\n(environ 1,3 Go).\n\nCela prend jusqu'à une minute, sans rien à l'écran ; le lanceur s'ouvre une fois terminé.",
        "El lanzador copiará el juego de\n{}\na\n{}\n(unos 1,3 GB).\n\nTarda hasta un minuto, sin nada en pantalla; el lanzador se abre al terminar.",
    ),
    (
        "{problem}\n\nYes: choose the extracted game folder.\nNo: choose your disc image (.wbfs, .iso, .rvz or .wia) for the launcher to extract.\nCancel: close.",
        "{problem}\n\nOui : choisir le dossier de jeu extrait.\nNon : choisir votre image disque (.wbfs, .iso, .rvz ou .wia) pour que le lanceur l'extraie.\nAnnuler : fermer.",
        "{problem}\n\nSí: elegir la carpeta del juego extraída.\nNo: elegir tu imagen de disco (.wbfs, .iso, .rvz o .wia) para que el lanzador la extraiga.\nCancelar: cerrar.",
    ),
    ("Couldn't extract the game.\n\n{why}", "Impossible d'extraire le jeu.\n\n{why}", "No se ha podido extraer el juego.\n\n{why}"),
    ("Folder not found", "Dossier introuvable", "No se encuentra la carpeta"),
    // Disc images.
    ("The disc image can't be read: {e}", "L'image disque est illisible : {e}", "No se puede leer la imagen de disco: {e}"),
    (
        "This disc image keeps the game encrypted: choose its common key file first.",
        "Cette image disque garde le jeu chiffré : choisissez d'abord son fichier de clé commune.",
        "Esta imagen de disco tiene el juego cifrado: elige primero su archivo de clave común.",
    ),
    ("The common key file can't be used: {e}", "Le fichier de clé commune est inutilisable : {e}", "No se puede usar el archivo de clave común: {e}"),
    ("The extraction was stopped.", "L'extraction a été arrêtée.", "Se ha detenido la extracción."),
    // Updates.
    (
        "Git is not installed on this PC, so the launcher cannot ask GitHub for updates. Install Git for Windows, then check again.",
        "Git n'est pas installé sur ce PC : le lanceur ne peut pas demander les mises à jour à GitHub. Installez Git for Windows, puis vérifiez de nouveau.",
        "Git no está instalado en este PC, así que el lanzador no puede pedir actualizaciones a GitHub. Instala Git for Windows y vuelve a comprobar.",
    ),
    (
        "Could not reach GitHub. Check the internet connection, then check again.",
        "GitHub est injoignable. Vérifiez la connexion Internet, puis vérifiez de nouveau.",
        "No se ha podido conectar con GitHub. Comprueba la conexión a Internet y vuelve a comprobar.",
    ),
    (
        "GitHub did not let git in. Sign in to GitHub in git, then check again.",
        "GitHub a refusé l'accès à git. Connectez-vous à GitHub dans git, puis vérifiez de nouveau.",
        "GitHub no ha dejado entrar a git. Inicia sesión en GitHub en git y vuelve a comprobar.",
    ),
    ("GitHub took too long to answer. Try again in a moment.", "GitHub a mis trop de temps à répondre. Réessayez dans un instant.", "GitHub ha tardado demasiado en responder. Inténtalo de nuevo en un momento."),
    (
        "This copy of the launcher is not inside a git checkout of the project, so it cannot update itself. To update it, run a newer FaceShip setup program.",
        "Cette copie du lanceur n'est pas dans une copie de travail git du projet : elle ne peut pas se mettre à jour. Pour la mettre à jour, lancez un programme d'installation de FaceShip plus récent.",
        "Esta copia del lanzador no está dentro de una copia de trabajo de git del proyecto, así que no puede actualizarse. Para actualizarla, ejecuta un programa de instalación de FaceShip más reciente.",
    ),
    (
        "This copy of the project has no GitHub address, so it cannot update itself.",
        "Cette copie du projet n'a pas d'adresse GitHub : elle ne peut pas se mettre à jour.",
        "Esta copia del proyecto no tiene dirección de GitHub, así que no puede actualizarse.",
    ),
    ("Git took too long on this PC. Try again in a moment.", "Git a mis trop de temps sur ce PC. Réessayez dans un instant.", "Git ha tardado demasiado en este PC. Inténtalo de nuevo en un momento."),
    ("Git said: {}", "Git a dit : {}", "Git ha dicho: {}"),
    ("Could not start git: {e}", "Impossible de lancer git : {e}", "No se ha podido iniciar git: {e}"),
    (
        "This copy is not on main or on a release, so the launcher leaves it alone. Nothing was changed.",
        "Cette copie n'est ni sur main ni sur une version publiée : le lanceur n'y touche pas. Rien n'a été modifié.",
        "Esta copia no está en main ni en una versión publicada, así que el lanzador no la toca. No se ha cambiado nada.",
    ),
    ("Installing an update: step {} of {}", "Installation d'une mise à jour : étape {} sur {}", "Instalando una actualización: paso {} de {}"),
    ("Update {} installed: restarting in {} s", "Mise à jour {} installée : redémarrage dans {} s", "Actualización {} instalada: reiniciando en {} s"),
    ("Update {} installed: restart the launcher", "Mise à jour {} installée : redémarrez le lanceur", "Actualización {} instalada: reinicia el lanzador"),
    ("Update {} is available", "La mise à jour {} est disponible", "La actualización {} está disponible"),
    ("The last update did not work", "La dernière mise à jour a échoué", "La última actualización ha fallado"),
    (
        "The update is built from your own game files, so choose your extracted game folder on the Game Files screen first.",
        "La mise à jour est construite à partir de vos fichiers de jeu : choisissez d'abord votre dossier de jeu extrait dans l'écran Fichiers du jeu.",
        "La actualización se crea con tus propios archivos del juego, así que elige primero tu carpeta del juego extraída en la pantalla Archivos del juego.",
    ),
    ("The update is built from your own game files. {why}", "La mise à jour est construite à partir de vos fichiers de jeu. {why}", "La actualización se crea con tus propios archivos del juego. {why}"),
    (
        "The update is built from your own game files, and the chosen folder has no 'sys' folder. Extract the game again.",
        "La mise à jour est construite à partir de vos fichiers de jeu, et le dossier choisi n'a pas de dossier 'sys'. Extrayez de nouveau le jeu.",
        "La actualización se crea con tus propios archivos del juego, y la carpeta elegida no tiene carpeta 'sys'. Vuelve a extraer el juego.",
    ),
    ("The update stopped unexpectedly. See the log.", "La mise à jour s'est arrêtée de façon inattendue. Voir le journal.", "La actualización se ha detenido de forma inesperada. Consulta el registro."),
    ("The check stopped unexpectedly.", "La vérification s'est arrêtée de façon inattendue.", "La comprobación se ha detenido de forma inesperada."),
    ("Going back stopped unexpectedly. See the log.", "Le retour en arrière s'est arrêté de façon inattendue. Voir le journal.", "La vuelta atrás se ha detenido de forma inesperada. Consulta el registro."),
    ("Making the HD texture pack", "Création du pack de textures HD", "Creando el paquete de texturas HD"),
    ("Building the game", "Construction du jeu", "Creando el juego"),
    ("Building the build tool", "Construction de l'outil de construction", "Creando la herramienta de creación"),
    ("Getting the new version", "Récupération de la nouvelle version", "Obteniendo la versión nueva"),
    ("Checking this copy", "Vérification de cette copie", "Comprobando esta copia"),
    ("The HD texture pack is not finished", "Le pack de textures HD n'est pas terminé", "El paquete de texturas HD no está terminado"),
    ("The program {} was not found.", "Le programme {} est introuvable.", "No se encuentra el programa {}."),
    ("Could not start {}: {e}", "Impossible de lancer {} : {e}", "No se ha podido iniciar {}: {e}"),
    ("Choose the save to import", "Choisissez la sauvegarde à importer", "Elige la partida que importar"),
    ("Save files", "Fichiers de sauvegarde", "Archivos de partida"),
    ("Choose the folder that holds the save", "Choisissez le dossier qui contient la sauvegarde", "Elige la carpeta que contiene la partida"),
    ("Export your save", "Exporter votre sauvegarde", "Exportar tu partida"),
    // The save page and its questions.
    ("Back Up Save", "Faire une copie", "Hacer una copia"),
    ("Restore a Backup", "Restaurer une copie", "Restaurar una copia"),
    ("Export Save", "Exporter la sauvegarde", "Exportar la partida"),
    ("Open Save Folder", "Ouvrir le dossier", "Abrir la carpeta"),
    ("Delete Save", "Supprimer la sauvegarde", "Borrar la partida"),
    ("The game is running", "Le jeu est lancé", "El juego está abierto"),
    (
        "The game writes the save while you play, so changing it now",
        "Le jeu écrit la sauvegarde pendant que vous jouez : la changer maintenant",
        "El juego escribe la partida mientras juegas, así que cambiarla ahora",
    ),
    (
        "could lose or damage it. Close the game first, then try again.",
        "pourrait la perdre ou l'abîmer. Fermez d'abord le jeu, puis réessayez.",
        "podría perderla o dañarla. Cierra antes el juego y vuelve a intentarlo.",
    ),
    ("From Dolphin: {}", "De Dolphin : {}", "De Dolphin: {}"),
    ("From Dolphin: not usable as it is", "De Dolphin : inutilisable telle quelle", "De Dolphin: no se puede usar tal cual"),
    ("Choose a save file...", "Choisir un fichier de sauvegarde...", "Elegir un archivo de partida..."),
    ("Choose a save folder...", "Choisir un dossier de sauvegarde...", "Elegir una carpeta de partida..."),
    ("There are no backups yet.", "Il n'y a encore aucune copie de sécurité.", "Aún no hay copias de seguridad."),
    ("Backed up your save: {name}", "Copie de votre sauvegarde faite : {name}", "Copia de tu partida hecha: {name}"),
    (
        "There is no save folder yet: the game makes it when you start a file.",
        "Il n'y a pas encore de dossier de sauvegarde : le jeu le crée quand vous commencez un fichier.",
        "Aún no hay carpeta de partidas: el juego la crea cuando empiezas un archivo.",
    ),
    ("The backup:", "La copie de sécurité :", "La copia de seguridad:"),
    ("Your save now:", "Votre sauvegarde actuelle :", "Tu partida actual:"),
    ("Your save:", "Votre sauvegarde :", "Tu partida:"),
    ("The save to import:", "La sauvegarde à importer :", "La partida que importar:"),
    ("1: {}   2: {}   3: {}", "1 : {}   2 : {}   3 : {}", "1: {}   2: {}   3: {}"),
    ("File {}: {}", "Fichier {} : {}", "Archivo {}: {}"),
    ("{} stars, {}", "{} étoiles, {}", "{} estrellas, {}"),
    ("1 star, {}", "1 étoile, {}", "1 estrella, {}"),
    ("empty", "vide", "vacío"),
    ("begun", "commencé", "empezado"),
    ("begun, {}", "commencé, {}", "empezado, {}"),
    ("{}, {} stars", "{}, {} étoiles", "{}, {} estrellas"),
    ("{}, 1 star", "{}, 1 étoile", "{}, 1 estrella"),
    ("Your present save is kept first as a backup of its own.", "Votre sauvegarde actuelle est d'abord gardée en copie de sécurité.", "Tu partida actual se guarda antes como copia de seguridad."),
    ("Restore this backup?", "Restaurer cette copie ?", "¿Restaurar esta copia?"),
    ("Restore", "Restaurer", "Restaurar"),
    ("Cancel", "Annuler", "Cancelar"),
    ("Exported your save to {name}", "Sauvegarde exportée vers {name}", "Partida exportada a {name}"),
    ("That is the same save as the one you have.", "C'est la même sauvegarde que la vôtre.", "Es la misma partida que ya tienes."),
    (
        "Where it comes from is not known. If it is from one of the game's versions, it works here.",
        "Son origine est inconnue. Si elle vient d'une des versions du jeu, elle marche ici.",
        "No se sabe de dónde viene. Si es de una de las versiones del juego, sirve aquí.",
    ),
    (
        "It comes from the {} game, and works in this version too.",
        "Elle vient du jeu {} et marche aussi dans cette version.",
        "Viene del juego {} y también sirve en esta versión.",
    ),
    (
        "It comes from the Korean game, which is not supported yet,",
        "Elle vient du jeu coréen, qui n'est pas encore pris en charge,",
        "Viene del juego coreano, que aún no es compatible,",
    ),
    ("so the game may not accept it.", "donc le jeu pourrait la refuser.", "así que puede que el juego no la acepte."),
    ("Your present save is kept first as a backup.", "Votre sauvegarde actuelle est d'abord gardée en copie.", "Tu partida actual se guarda antes como copia."),
    ("Replace your save?", "Remplacer votre sauvegarde ?", "¿Sustituir tu partida?"),
    ("Replace", "Remplacer", "Sustituir"),
    ("Keep mine", "Garder la mienne", "Quedarme la mía"),
    ("Nothing to delete", "Rien à supprimer", "Nada que borrar"),
    ("There is no save yet.", "Il n'y a pas encore de sauvegarde.", "Aún no hay partida."),
    ("This removes all three files from the game.", "Cela retire les trois fichiers du jeu.", "Esto quita los tres archivos del juego."),
    (
        "A backup is kept first, and Restore a Backup brings it back.",
        "Une copie de sécurité est d'abord gardée, et Restaurer une copie la ramène.",
        "Antes se guarda una copia de seguridad, y Restaurar una copia la recupera.",
    ),
    ("Delete your save?", "Supprimer votre sauvegarde ?", "¿Borrar tu partida?"),
    ("You have no save yet.", "Vous n'avez pas encore de sauvegarde.", "Aún no tienes partida."),
    ("Your save now can't be read.", "Votre sauvegarde actuelle est illisible.", "Tu partida actual no se puede leer."),
    ("Your save was replaced.", "Votre sauvegarde a été remplacée.", "Tu partida se ha sustituido."),
    ("The backup was restored.", "La copie de sécurité a été restaurée.", "La copia de seguridad se ha restaurado."),
    ("Your save was deleted.", "Votre sauvegarde a été supprimée.", "Tu partida se ha borrado."),
    ("{done} The old one is kept in the backups.", "{done} L'ancienne est gardée dans les copies de sécurité.", "{done} La anterior se guarda en las copias de seguridad."),
    ("Save data", "Données de sauvegarde", "Datos de guardado"),
    ("Looking for your save...", "Recherche de votre sauvegarde...", "Buscando tu partida..."),
    ("Kept in: {}", "Gardée dans : {}", "Guardada en: {}"),
    ("No save yet. The game makes one when you start a file.", "Pas encore de sauvegarde. Le jeu en crée une quand vous commencez un fichier.", "Aún no hay partida. El juego crea una cuando empiezas un archivo."),
    ("Found: {SAVE_FILE}", "Trouvée : {SAVE_FILE}", "Encontrada: {SAVE_FILE}"),
    ("The save could not be read: {why}", "La sauvegarde n'a pas pu être lue : {why}", "No se ha podido leer la partida: {why}"),
    ("Last written: {}", "Dernière écriture : {}", "Última escritura: {}"),
    ("File {}", "Fichier {}", "Archivo {}"),
    ("Backups are kept in: {}", "Copies de sécurité gardées dans : {}", "Copias de seguridad guardadas en: {}"),
    // The game files' checks.
    ("Not set", "Non choisi", "Sin elegir"),
    ("Can't open the file: {e}", "Impossible d'ouvrir le fichier : {e}", "No se puede abrir el archivo: {e}"),
    ("The file is too small to be a disc image", "Le fichier est trop petit pour être une image disque", "El archivo es demasiado pequeño para ser una imagen de disco"),
    ("File not found", "Fichier introuvable", "Archivo no encontrado"),
    (
        "Wrong game: this disc is {}, expected Super Mario Galaxy 2 ({})",
        "Mauvais jeu : ce disque est {}, Super Mario Galaxy 2 ({}) attendu",
        "Juego equivocado: este disco es {}, se esperaba Super Mario Galaxy 2 ({})",
    ),
    ("{}, {} found, but the disc header is unusual: {}", "{}, {} trouvé, mais l'en-tête du disque est inhabituel : {}", "{}, {} encontrado, pero la cabecera del disco es inusual: {}"),
    ("Game found: {}, {} ({} image)", "Jeu trouvé : {}, {} (image {})", "Juego encontrado: {}, {} (imagen {})"),
    ("The Korean version is not supported yet ({})", "La version coréenne n'est pas encore prise en charge ({})", "La versión coreana aún no es compatible ({})"),
    ("This version of the game is not supported yet ({})", "Cette version du jeu n'est pas encore prise en charge ({})", "Esta versión del juego aún no es compatible ({})"),
    ("That is a folder, not a key file", "C'est un dossier, pas un fichier de clé", "Es una carpeta, no un archivo de clave"),
    ("Key file found", "Fichier de clé trouvé", "Archivo de clave encontrado"),
    (
        "A key file is 16 bytes, or 32 hex digits; this one is {} bytes",
        "Un fichier de clé fait 16 octets, ou 32 chiffres hexadécimaux ; celui-ci fait {} octets",
        "Un archivo de clave tiene 16 bytes, o 32 cifras hexadecimales; este tiene {} bytes",
    ),
    (
        "A key file is 16 bytes, or 32 hex digits; this one is {} bytes, with {digits} hex digits",
        "Un fichier de clé fait 16 octets, ou 32 chiffres hexadécimaux ; celui-ci fait {} octets, avec {digits} chiffres hexadécimaux",
        "Un archivo de clave tiene 16 bytes, o 32 cifras hexadecimales; este tiene {} bytes, con {digits} cifras hexadecimales",
    ),
    (
        "No game files here: pick the folder that holds 'files' and 'sys'",
        "Pas de fichiers du jeu ici : choisissez le dossier qui contient « files » et « sys »",
        "No hay archivos del juego aquí: elige la carpeta que contiene «files» y «sys»",
    ),
    (
        "Wrong game: this folder is {}, expected Super Mario Galaxy 2 ({})",
        "Mauvais jeu : ce dossier est {}, Super Mario Galaxy 2 ({}) attendu",
        "Juego equivocado: esta carpeta es {}, se esperaba Super Mario Galaxy 2 ({})",
    ),
    ("Game data found, but sys/main.dol is missing", "Données du jeu trouvées, mais sys/main.dol manque", "Datos del juego encontrados, pero falta sys/main.dol"),
    (
        "Not a whole extraction: {} missing. Extract the game again.",
        "Extraction incomplète : {} manquant. Extrayez de nouveau le jeu.",
        "Extracción incompleta: falta {}. Vuelve a extraer el juego.",
    ),
    ("Extracted game found: {}, {}", "Jeu extrait trouvé : {}, {}", "Juego extraído encontrado: {}, {}"),
    ("Extracted game found", "Jeu extrait trouvé", "Juego extraído encontrado"),
    (
        "1 of the disc's {all} files is missing or cut short, such as {first}. Extract the game again.",
        "1 des {all} fichiers du disque manque ou est tronqué : {first}. Extrayez de nouveau le jeu.",
        "Falta 1 de los {all} archivos del disco o está incompleto: {first}. Vuelve a extraer el juego.",
    ),
    (
        "{n} of the disc's {all} files are missing or cut short, such as {first}. Extract the game again.",
        "{n} des {all} fichiers du disque manquent ou sont tronqués, dont {first}. Extrayez de nouveau le jeu.",
        "Faltan {n} de los {all} archivos del disco o están incompletos, como {first}. Vuelve a extraer el juego.",
    ),
    ("No key needed for a {} image", "Pas de clé pour une image {}", "Una imagen {} no necesita clave"),
    ("Game files ready", "Fichiers du jeu prêts", "Archivos del juego listos"),
    ("Extracted folder: {why}", "Dossier extrait : {why}", "Carpeta extraída: {why}"),
    ("Disc image: {why}", "Image disque : {why}", "Imagen de disco: {why}"),
    ("Disc image set: add its key file, or an extracted folder", "Image disque choisie : ajoutez son fichier de clé, ou un dossier extrait", "Imagen de disco elegida: añade su archivo de clave o una carpeta extraída"),
    (
        "Disc image set: choose Extract Disc on the Game Files screen",
        "Image disque choisie : choisissez Extraire le disque sur l'écran Fichiers du jeu",
        "Imagen de disco elegida: elige Extraer el disco en la pantalla Archivos del juego",
    ),
    ("Choose your game files to play", "Choisissez vos fichiers du jeu pour jouer", "Elige tus archivos del juego para jugar"),
    // Extracting.
    ("{} can't be cleared away: {e}", "{} ne peut pas être vidé : {e}", "{} no se puede vaciar: {e}"),
    ("The game couldn't be copied out of {} into {}: {e}", "Le jeu n'a pas pu être copié de {} vers {} : {e}", "No se ha podido copiar el juego de {} a {}: {e}"),
    ("The game couldn't be read from the image: {why}.", "Le jeu n'a pas pu être lu dans l'image : {why}.", "No se ha podido leer el juego de la imagen: {why}."),
    ("The disc image can't be read: {why}.", "L'image disque est illisible : {why}.", "No se puede leer la imagen de disco: {why}."),
    ("{e} (the folder of the saves, {})", "{e} (le dossier des sauvegardes, {})", "{e} (la carpeta de las partidas, {})"),
    // The launcher's sound.
    ("Audio is off", "Son coupé", "Sonido apagado"),
    ("The sound device was taken out", "Le périphérique audio a été retiré", "Se ha quitado el dispositivo de sonido"),
    ("Playing on {name}", "Lecture sur {name}", "Sonando en {name}"),
    ("No audio output device found", "Aucune sortie audio trouvée", "No se ha encontrado ninguna salida de audio"),
    ("\"{}\" does not work; playing on {name}", "« {} » ne marche pas ; lecture sur {name}", "«{}» no funciona; sonando en {name}"),
    ("\"{}\" not found; playing on {name}", "« {} » introuvable ; lecture sur {name}", "«{}» no encontrado; sonando en {name}"),
    ("Unknown device", "Périphérique inconnu", "Dispositivo desconocido"),
    // What the launcher found in the game files.
    ("  {}", "  {}", "  {}"),
    ("Text font: {}", "Police du texte : {}", "Fuente del texto: {}"),
    ("Title font: {}", "Police des titres : {}", "Fuente de los títulos: {}"),
    ("Button pictures: {}", "Images des boutons : {}", "Imágenes de los botones: {}"),
    (
        "No usable font found ({} font files seen), so there is nothing to draw text with",
        "Aucune police utilisable ({} fichiers de police vus) : rien pour écrire le texte",
        "No hay ninguna fuente utilizable ({} archivos de fuente vistos): nada con que escribir el texto",
    ),
    (
        "No interface sounds chosen ({} wave files listed; pick them in {THEME_FILE_NAME})",
        "Aucun son d'interface choisi ({} fichiers de son listés ; choisissez-les dans {THEME_FILE_NAME})",
        "No hay sonidos de interfaz elegidos ({} archivos de sonido listados; elígelos en {THEME_FILE_NAME})",
    ),
    ("Sound ({role}): {}", "Son ({role}) : {}", "Sonido ({role}): {}"),
    ("Logo: 1 piece: {names}", "Logo : 1 pièce : {names}", "Logo: 1 pieza: {names}"),
    ("Logo: {count} pieces: {names}", "Logo : {count} pièces : {names}", "Logo: {count} piezas: {names}"),
    ("No logo picture found", "Aucune image de logo trouvée", "No se ha encontrado ninguna imagen de logo"),
    ("No backdrop textures found", "Aucune texture de fond trouvée", "No se han encontrado texturas de fondo"),
    ("Tiled backdrop: {}, {}x{}", "Fond en mosaïque : {}, {}x{}", "Fondo en mosaico: {}, {}x{}"),
    ("Band backdrop: {}, {}x{}", "Fond en bande : {}, {}x{}", "Fondo en franja: {}, {}x{}"),
    ("No world map skies found", "Aucun ciel de carte du monde trouvé", "No se han encontrado cielos de mapa del mundo"),
    ("World skies: {n} from {WORLD_SKIES}", "Ciels des mondes : {n} de {WORLD_SKIES}", "Cielos de los mundos: {n} de {WORLD_SKIES}"),
    ("Interface pieces found: {} of {}", "Pièces d'interface trouvées : {} sur {}", "Piezas de interfaz encontradas: {} de {}"),
    ("Music tracks named: {}", "Morceaux nommés : {}", "Pistas con nombre: {}"),
    ("Music: {} ({:.0} s, loops from {:.1} s)", "Musique : {} ({:.0} s, boucle depuis {:.1} s)", "Música: {} ({:.0} s, bucle desde {:.1} s)"),
    ("No title music stream found", "Aucune musique de titre trouvée", "No se ha encontrado música de título"),
    // The update's steps, as the build names them.
    ("Recompiling the game's code", "Recompilation du code du jeu", "Recompilando el código del juego"),
    ("HD texture pack", "Pack de textures HD", "Paquete de texturas HD"),
    ("Upscaler kits", "Kits de mise à l'échelle", "Kits de escalado"),
    ("Building the launcher", "Construction du lanceur", "Creando el lanzador"),
    ("The programs' icons", "Les icônes des programmes", "Los iconos de los programas"),
    ("Gamepad motion, touchpad and vibration", "Mouvement, pavé tactile, vibration", "Movimiento, panel táctil, vibración"),
    ("{tag}, with 1 later change", "{tag}, avec 1 changement de plus", "{tag}, con 1 cambio más"),
    ("{tag}, with {n} later changes", "{tag}, avec {n} changements de plus", "{tag}, con {n} cambios más"),
    ("1 change on the main branch", "1 changement sur la branche principale", "1 cambio en la rama principal"),
    ("{count} changes on the main branch", "{count} changements sur la branche principale", "{count} cambios en la rama principal"),
    ("The update could not be built: {step} failed.", "La mise à jour n'a pas pu être construite : échec de « {step} ».", "No se ha podido construir la actualización: ha fallado «{step}»."),
    ("The update could not be built: {step} failed. {last}", "La mise à jour n'a pas pu être construite : échec de « {step} ». {last}", "No se ha podido construir la actualización: ha fallado «{step}». {last}"),
    ("Git said: {line}", "Git a dit : {line}", "Git ha dicho: {line}"),
    (
        "A running program could not be moved out of the way: {e}. Nothing was changed.",
        "Un programme lancé n'a pas pu être mis de côté : {e}. Rien n'a changé.",
        "No se ha podido apartar un programa abierto: {e}. No se ha cambiado nada.",
    ),
    (
        "Files of this copy were changed by hand ({shown}), and updating could lose those changes, so nothing was changed. Put the files back or save them elsewhere, then update again.",
        "Des fichiers de cette copie ont été changés à la main ({shown}) et la mise à jour pourrait perdre ces changements : rien n'a changé. Remettez les fichiers ou gardez-les ailleurs, puis mettez à jour de nouveau.",
        "Se han cambiado a mano archivos de esta copia ({shown}) y actualizar podría perder esos cambios, así que no se ha cambiado nada. Devuelve los archivos o guárdalos en otro sitio y vuelve a actualizar.",
    ),
    (
        "Files of this copy were changed by hand ({shown} and {more} more), and updating could lose those changes, so nothing was changed. Put the files back or save them elsewhere, then update again.",
        "Des fichiers de cette copie ont été changés à la main ({shown} et {more} de plus) et la mise à jour pourrait perdre ces changements : rien n'a changé. Remettez les fichiers ou gardez-les ailleurs, puis mettez à jour de nouveau.",
        "Se han cambiado a mano archivos de esta copia ({shown} y {more} más) y actualizar podría perder esos cambios, así que no se ha cambiado nada. Devuelve los archivos o guárdalos en otro sitio y vuelve a actualizar.",
    ),
    (
        "This copy is on the branch '{branch}', not on main, so the launcher leaves it alone. Nothing was changed.",
        "Cette copie est sur la branche « {branch} », pas sur main : le lanceur n'y touche pas. Rien n'a changé.",
        "Esta copia está en la rama «{branch}», no en main, así que el lanzador no la toca. No se ha cambiado nada.",
    ),
    (
        "This copy has 1 change of its own that GitHub does not have, and updating could lose it, so nothing was changed.",
        "Cette copie a 1 changement à elle que GitHub n'a pas et la mise à jour pourrait le perdre : rien n'a changé.",
        "Esta copia tiene 1 cambio propio que GitHub no tiene y actualizar podría perderlo, así que no se ha cambiado nada.",
    ),
    (
        "This copy has {n} changes of its own that GitHub does not have, and updating could lose them, so nothing was changed.",
        "Cette copie a {n} changements à elle que GitHub n'a pas et la mise à jour pourrait les perdre : rien n'a changé.",
        "Esta copia tiene {n} cambios propios que GitHub no tiene y actualizar podría perderlos, así que no se ha cambiado nada.",
    ),
    ("{}  ({} x {lines})", "{}  ({} x {lines})", "{}  ({} x {lines})"),
    // Versions of the game: a game's version is the region it was sold in.
    ("North American", "nord-américain", "norteamericano"),
    ("European", "européen", "europeo"),
    ("Japanese", "japonais", "japonés"),
    ("Asian", "asiatique", "asiático"),
    ("Traditional Chinese", "chinois traditionnel", "chino tradicional"),
    ("This version of the game has one language.", "Cette version du jeu n'a qu'une langue.", "Esta versión del juego tiene un solo idioma."),
    ("The save of the {} game", "La sauvegarde du jeu {}", "La partida del juego {}"),
    ("Bring my save from the {} game: {}", "Reprendre ma sauvegarde du jeu {} : {}", "Traer mi partida del juego {}: {}"),
    ("Game built for another version: Play changes it", "Jeu construit pour une autre version : Jouer le change", "Juego creado para otra versión: Jugar lo cambia"),
    ("Building the game for {}: step {} of {}", "Construction du jeu pour {} : étape {} sur {}", "Creando el juego para {}: paso {} de {}"),
    ("Building the game: step {} of {}", "Construction du jeu : étape {} sur {}", "Creando el juego: paso {} de {}"),
    ("Changing the game to {}", "Changement du jeu pour {}", "Cambiando el juego a {}"),
    ("Changing to {}", "Changement pour {}", "Cambiando a {}"),
    ("The change to {} did not work", "Le changement pour {} n'a pas marché", "El cambio a {} no ha funcionado"),
    ("Change Version", "Changer de version", "Cambiar de versión"),
    ("Game version", "Version du jeu", "Versión del juego"),
    ("Game files", "Fichiers du jeu", "Archivos del juego"),
    ("Built for", "Construit pour", "Creado para"),
    ("Not built", "Non construit", "Sin crear"),
    ("Changed to", "Changé pour", "Cambiado a"),
    ("Putting the game's program for {} in place...", "Mise en place du programme du jeu pour {}...", "Poniendo en su sitio el programa del juego para {}..."),
    (
        "The game cannot be played until this is done, which takes some minutes the first time for each version. Closing the launcher stops it; the game's program stays as it was.",
        "On ne peut pas jouer tant que ce n'est pas fini, ce qui prend quelques minutes la première fois pour chaque version. Fermer le lanceur l'arrête ; le programme du jeu reste comme il était.",
        "No se puede jugar hasta que termine, y tarda unos minutos la primera vez de cada versión. Cerrar el lanzador lo detiene; el programa del juego queda como estaba.",
    ),
    (
        "The game cannot be played until it is done. The Updates screen shows how far it is.",
        "On ne peut pas jouer tant que ce n'est pas fini. L'écran Mises à jour montre l'avancement.",
        "No se puede jugar hasta que termine. La pantalla Actualizaciones muestra cómo va.",
    ),
    ("Building the game for {}: step {} of {}: {}", "Construction du jeu pour {} : étape {} sur {} : {}", "Creando el juego para {}: paso {} de {}: {}"),
    ("The game's program is still there, and built for {}.", "Le programme du jeu est toujours là, construit pour {}.", "El programa del juego sigue ahí, creado para {}."),
    ("The game's program could not be read: build the game again.", "Le programme du jeu n'a pas pu être lu : construisez de nouveau le jeu.", "No se ha podido leer el programa del juego: vuelve a crearlo."),
    (
        "Your game files are of {}, and the game was built for {}. Play asks to change it, or choose Change Version.",
        "Vos fichiers du jeu sont de {}, et le jeu a été construit pour {}. Jouer propose de le changer, ou choisissez Changer de version.",
        "Tus archivos del juego son de {}, y el juego se creó para {}. Jugar propone cambiarlo, o elige Cambiar de versión.",
    ),
    (
        "It is built for {}, and your game files are of {}. Play changes it, or choose Change Version.",
        "Il est construit pour {}, et vos fichiers du jeu sont de {}. Jouer le change, ou choisissez Changer de version.",
        "Está creado para {}, y tus archivos del juego son de {}. Jugar lo cambia, o elige Cambiar de versión.",
    ),
    ("Close while the game is built?", "Fermer pendant la construction du jeu ?", "¿Cerrar mientras se crea el juego?"),
    ("Keep Building", "Continuer", "Seguir creando"),
    ("The game is being built for another version.", "Le jeu est en cours de construction pour une autre version.", "Se está creando el juego para otra versión."),
    (
        "If you close the launcher now it stops, and the game's program",
        "Si vous fermez le lanceur maintenant, la construction s'arrête, et le programme du jeu",
        "Si cierras el lanzador ahora se detiene, y el programa del juego",
    ),
    (
        "stays as it was. Changing again goes on from what was built.",
        "reste comme il était. Un nouveau changement reprend là où on en était.",
        "queda como estaba. Un nuevo cambio sigue desde lo ya creado.",
    ),
    ("the North American version", "la version nord-américaine", "la versión norteamericana"),
    ("the European version", "la version européenne", "la versión europea"),
    ("the Japanese version", "la version japonaise", "la versión japonesa"),
    ("the Asian version", "la version asiatique", "la versión asiática"),
    ("Build the game for {}?", "Construire le jeu pour {} ?", "¿Crear el juego para {}?"),
    ("Recompiling the game's code for {}", "Recompilation du code du jeu pour {}", "Recompilando el código del juego para {}"),
    ("Building the game for {}", "Construction du jeu pour {}", "Creando el juego para {}"),
    ("The game for {}, built before from the same sources", "Le jeu pour {}, déjà construit à partir des mêmes sources", "El juego para {}, creado antes con las mismas fuentes"),
    ("Putting the game's program for this version in place", "Mise en place du programme du jeu pour cette version", "Poniendo en su sitio el programa del juego para esta versión"),
    ("Your game files are of {},", "Vos fichiers du jeu sont de {},", "Tus archivos del juego son de {},"),
    ("and the game was built for {}.", "et le jeu a été construit pour {}.", "y el juego se creó para {}."),
    ("Your game files are of {}.", "Vos fichiers du jeu sont de {}.", "Tus archivos del juego son de {}."),
    (
        "The game has to be built once for each version, which takes some minutes.",
        "Le jeu doit être construit une fois pour chaque version, ce qui prend quelques minutes.",
        "El juego se crea una vez para cada versión, y tarda unos minutos.",
    ),
    (
        "You can use the launcher meanwhile, but not play. Changing back later takes a second.",
        "Vous pouvez utiliser le lanceur entre-temps, mais pas jouer. Revenir plus tard prend une seconde.",
        "Puedes usar el lanzador mientras tanto, pero no jugar. Volver después tarda un segundo.",
    ),
    ("Build", "Construire", "Crear"),
    ("Not Now", "Pas maintenant", "Ahora no"),
    ("The game is built for {} now, but your game files are of another version", "Le jeu est construit pour {}, mais vos fichiers du jeu sont d'une autre version", "El juego está creado para {}, pero tus archivos del juego son de otra versión"),
    ("The game is built for {} now: press Play", "Le jeu est construit pour {} : appuyez sur Jouer", "El juego está creado para {}: pulsa Jugar"),
    ("The game can't be changed", "Le jeu ne peut pas être changé", "No se puede cambiar el juego"),
    ("Not now", "Pas maintenant", "Ahora no"),
    (
        "The game's program cannot be changed while it runs: Windows does not allow",
        "Le programme du jeu ne peut pas être changé pendant qu'il tourne : Windows ne le",
        "El programa del juego no se puede cambiar mientras funciona: Windows no lo",
    ),
    (
        "it, and the launcher does not move a running game out of the way.",
        "permet pas, et le lanceur ne déplace pas un jeu en cours.",
        "permite, y el lanzador no aparta un juego en marcha.",
    ),
    ("Close the game first, then try again.", "Fermez d'abord le jeu, puis réessayez.", "Cierra primero el juego y vuelve a intentarlo."),
    (
        "Go on with the update or go back first, on the Updates screen: it builds the game as well.",
        "Terminez la mise à jour ou revenez en arrière d'abord, dans l'écran Mises à jour : elle construit aussi le jeu.",
        "Continúa la actualización o vuelve atrás primero, en la pantalla Actualizaciones: también crea el juego.",
    ),
    ("An update is installed", "Une mise à jour est installée", "Hay una actualización instalada"),
    (
        "Restart the launcher first, to use it: then change the game's version.",
        "Redémarrez d'abord le lanceur pour l'utiliser : changez ensuite la version du jeu.",
        "Reinicia primero el lanzador para usarla: después cambia la versión del juego.",
    ),
    ("Change the game's version when it is done.", "Changez la version du jeu quand c'est fini.", "Cambia la versión del juego cuando termine."),
    ("The HD texture pack is being made or removed.", "Le pack de textures HD est en cours de construction ou de suppression.", "Se está creando o quitando el paquete de texturas HD."),
    ("Change the game's version when it is done, or stop it first.", "Changez la version du jeu quand c'est fini, ou arrêtez-le d'abord.", "Cambia la versión del juego cuando termine, o detenlo primero."),
    (
        "The game is being built for another version: make the HD texture pack when that is done.",
        "Le jeu est en cours de construction pour une autre version : faites le pack de textures HD ensuite.",
        "Se está creando el juego para otra versión: crea el paquete de texturas HD cuando termine.",
    ),
    (
        "This copy of FaceShip was made without the project's files, so it can only",
        "Cette copie de FaceShip a été faite sans les fichiers du projet, elle ne peut donc",
        "Esta copia de FaceShip se hizo sin los archivos del proyecto, así que solo puede",
    ),
    ("play the version it was built for.", "jouer que la version pour laquelle elle a été construite.", "jugar la versión para la que se creó."),
    (
        "To play another, make a new copy with the FaceShip setup program.",
        "Pour en jouer une autre, faites une nouvelle copie avec le programme d'installation de FaceShip.",
        "Para jugar otra, haz una copia nueva con el programa de instalación de FaceShip.",
    ),
    (
        "The game's program is not where the build puts it, so changing it would",
        "Le programme du jeu n'est pas où la construction le met : le changer",
        "El programa del juego no está donde lo deja la compilación, así que cambiarlo",
    ),
    ("not change the one that starts: {}", "ne changerait pas celui qui démarre : {}", "no cambiaría el que arranca: {}"),
    (
        "The game is built from your own game files, so choose your extracted game folder on the Game Files screen first.",
        "Le jeu est construit à partir de vos propres fichiers du jeu : choisissez d'abord votre dossier de jeu extrait dans l'écran Fichiers du jeu.",
        "El juego se crea a partir de tus propios archivos del juego: elige primero tu carpeta del juego extraída en la pantalla Archivos del juego.",
    ),
    (
        "The game is built from your own game files, and the chosen folder has no 'sys' folder. Extract the game again.",
        "Le jeu est construit à partir de vos propres fichiers du jeu, et le dossier choisi n'a pas de dossier « sys ». Extrayez de nouveau le jeu.",
        "El juego se crea a partir de tus propios archivos del juego, y la carpeta elegida no tiene carpeta «sys». Vuelve a extraer el juego.",
    ),
    ("The game has to be built for the {} version, once, with Rust's tools,", "Le jeu doit être construit une fois pour la version {}, avec les outils de Rust,", "El juego se tiene que crear una vez para la versión {}, con las herramientas de Rust,"),
    ("and Rust was not found on this {}.", "et Rust est introuvable sur ce {}.", "y no se encuentra Rust en este {}."),
    ("Install it from rustup.rs, then try again.", "Installez-le depuis rustup.rs, puis réessayez.", "Instálalo desde rustup.rs y vuelve a intentarlo."),
    ("The game could not be built for {}: {} failed.", "Le jeu n'a pas pu être construit pour {} : {} a échoué.", "No se ha podido crear el juego para {}: {} ha fallado."),
    ("The game could not be built for {}: {} failed: {}", "Le jeu n'a pas pu être construit pour {} : {} a échoué : {}", "No se ha podido crear el juego para {}: {} ha fallado: {}"),
    ("The build ended, but the game's program is {}, not built for {}.", "La construction est finie, mais le programme du jeu est {}, pas construit pour {}.", "La compilación terminó, pero el programa del juego está {}, no creado para {}."),
    ("The change stopped unexpectedly. See the log.", "Le changement s'est arrêté de façon inattendue. Voir le journal.", "El cambio se detuvo inesperadamente. Mira el registro."),
    (
        "The game's program for this version could not be put in place ({}). The one that was there is still there.",
        "Le programme du jeu pour cette version n'a pas pu être mis en place ({}). Celui qui était là y est toujours.",
        "No se ha podido poner en su sitio el programa del juego para esta versión ({}). El que estaba sigue ahí.",
    ),
    ("Esc", "Échap", "Esc"),
];

/// A table entry with values in it, split at them: the pieces around them, in order.
struct Template {
    pieces: Vec<&'static str>,
    said: Vec<&'static str>,
}

/// `text` split at its `{...}` values: the pieces around them (one more than there are values).
fn pieces(text: &'static str) -> Vec<&'static str> {
    let mut pieces = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else { break };
        pieces.push(&rest[..open]);
        rest = &rest[open + close + 1..];
    }
    pieces.push(rest);
    pieces
}

/// The table, by language (French, then Spanish).
struct Tables {
    /// Texts without values.
    whole: [HashMap<&'static str, &'static str>; 2],
    /// Texts with values in them, longest first (the most particular one wins).
    templates: [Vec<Template>; 2],
    /// What texts without values come out as: said already, they stay as they are.
    said: [HashSet<&'static str>; 2],
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut t = Tables { whole: Default::default(), templates: Default::default(), said: Default::default() };
        for entry in WORDS {
            for (column, said) in [entry.1, entry.2].into_iter().enumerate() {
                if entry.0.contains('{') {
                    let english = pieces(entry.0);
                    // Values next to each other could not be told apart in what is drawn.
                    if english.len() > 2 && english[1..english.len() - 1].iter().any(|p| p.is_empty()) {
                        continue;
                    }
                    t.templates[column].push(Template { pieces: english, said: pieces(said) });
                } else {
                    t.whole[column].insert(entry.0, said);
                    t.said[column].insert(said);
                }
            }
        }
        for templates in &mut t.templates {
            templates.sort_by_key(|t| std::cmp::Reverse(t.pieces.iter().map(|p| p.len()).sum::<usize>()));
        }
        t
    })
}

/// The table's column for `language`; none for English, which the table is written in.
/// A size such as `3.9 GB` or `276 MB` (the launcher's `size_words`) said the way the language
/// writes it: French has Go and Mo, and both French and Spanish a decimal comma.
fn size_said(column: usize, value: &str) -> Option<String> {
    let (number, unit) = value.split_once(' ')?;
    if !matches!(unit, "GB" | "MB") || number.is_empty() || !number.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    let unit = match (column, unit) {
        (0, "GB") => "Go",
        (0, _) => "Mo",
        _ => unit,
    };
    Some(format!("{} {unit}", number.replace('.', ",")))
}

fn column(language: Language) -> Option<usize> {
    match language.resolved() {
        // (The game is in German and Italian on Europe's disc; the port's own words are not.)
        Language::English | Language::German | Language::Italian | Language::Automatic => None,
        Language::French => Some(0),
        Language::Spanish => Some(1),
    }
}

impl Tables {
    /// `text` said by the first template it fits, its values said too where they are words: a
    /// whole text of the table, or a text that fits a template itself (one deep: the save's line
    /// "1: 12 stars, ...   2: empty" is a template of templates).
    fn with_values(&self, column: usize, text: &str) -> Option<String> {
        self.with_values_at(column, text, 0)
    }

    fn with_values_at(&self, column: usize, text: &str, depth: u8) -> Option<String> {
        'templates: for t in &self.templates[column] {
            let (first, last) = (t.pieces[0], t.pieces[t.pieces.len() - 1]);
            if t.said.len() != t.pieces.len()
                || text.len() < first.len() + last.len()
                || !text.starts_with(first)
                || !text.ends_with(last)
            {
                continue;
            }
            let mut values = Vec::new();
            let mut rest = &text[first.len()..text.len() - last.len()];
            for piece in &t.pieces[1..t.pieces.len() - 1] {
                let Some(at) = rest.find(piece) else { continue 'templates };
                values.push(&rest[..at]);
                rest = &rest[at + piece.len()..];
            }
            values.push(rest);
            let mut out = String::from(t.said[0]);
            for (value, piece) in values.iter().zip(&t.said[1..]) {
                match self.whole[column].get(value) {
                    Some(said) => out += said,
                    None => match (depth, value.is_empty()) {
                        _ if size_said(column, value).is_some() => out += &size_said(column, value).unwrap_or_default(),
                        (0, false) => out += self.with_values_at(column, value, 1).as_deref().unwrap_or(value),
                        _ => out += value,
                    },
                }
                out += piece;
            }
            return Some(out);
        }
        None
    }

    fn say(&self, column: usize, text: &str) -> Option<Cow<'static, str>> {
        if let Some(said) = self.whole[column].get(text) {
            return Some(Cow::Borrowed(said));
        }
        if self.said[column].contains(text) {
            return None;
        }
        self.with_values(column, text).map(Cow::Owned)
    }
}

/// `text` in `language`, where nothing keeps what was said (the operating system's dialogs).
pub fn say_in(language: Language, text: &str) -> String {
    match column(language).and_then(|c| tables().say(c, text)) {
        Some(said) => said.into_owned(),
        None => text.to_string(),
    }
}

/// The look's words in one language: [`Words::say`] puts a text in it, and keeps what it said,
/// as most texts are drawn every frame.
#[derive(Default)]
pub struct Words {
    language: Cell<Language>,
    said: RefCell<HashMap<String, String>>,
}

impl Words {
    /// The language texts are said in from now on.
    pub fn set(&self, language: Language) {
        if self.language.replace(language) != language {
            self.said.borrow_mut().clear();
        }
    }

    pub fn language(&self) -> Language {
        self.language.get()
    }

    /// `text` in the language: as it is in English, or where the table has nothing for it.
    pub fn say<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let Some(column) = column(self.language.get()) else { return Cow::Borrowed(text) };
        let t = tables();
        if let Some(said) = t.whole[column].get(text) {
            return Cow::Borrowed(said);
        }
        if t.said[column].contains(text) {
            return Cow::Borrowed(text);
        }
        if let Some(said) = self.said.borrow().get(text) {
            return Cow::Owned(said.clone());
        }
        let said = t.with_values(column, text).unwrap_or_else(|| text.to_string());
        self.keep_as(text, &said);
        Cow::Owned(said)
    }

    /// Notes that `text` is in the language already (a line of a text broken onto lines, or a
    /// text cut to fit), so that saying it again leaves it as it is.
    pub fn keep(&self, text: &str) {
        if column(self.language.get()).is_some() && !self.said.borrow().contains_key(text) {
            self.keep_as(text, text);
        }
    }

    fn keep_as(&self, text: &str, said: &str) {
        let mut kept = self.said.borrow_mut();
        // Texts with changing numbers in them (a countdown) are not kept for ever.
        if kept.len() > 4096 {
            kept.clear();
        }
        kept.insert(text.to_string(), said.to_string());
        if said != text {
            kept.insert(said.to_string(), said.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(language: Language) -> Words {
        let words = Words::default();
        words.set(language);
        words
    }

    #[test]
    fn a_size_in_a_sentence_is_written_the_way_the_language_does() {
        let text = "HD texture pack installed: 4380 textures, 3.9 GB.";
        assert_eq!(words(Language::French).say(text), "Pack de textures HD installé : 4380 textures, 3,9 Go.");
        assert_eq!(words(Language::Spanish).say(text).matches("3,9 GB").count(), 1);
        assert_eq!(words(Language::English).say(text), text);
    }

    #[test]
    fn english_is_as_it_is_and_the_others_are_looked_up() {
        assert_eq!(words(Language::English).say("Speakers"), "Speakers");
        assert_eq!(words(Language::French).say("Speakers"), "Haut-parleurs");
        assert_eq!(words(Language::Spanish).say("Speakers"), "Altavoces");
        assert_eq!(words(Language::Spanish).say("A name the table does not have"), "A name the table does not have");
        assert_eq!(say_in(Language::French, "Choose your disc image"), "Choisissez votre image disque");
    }

    #[test]
    fn values_in_a_text_are_kept_and_said_too() {
        let french = words(Language::French);
        assert_eq!(french.say("144 fps"), "144 ips");
        assert_eq!(french.say("Follows what you play on. Now: Keyboard."), "Suit ce sur quoi vous jouez. Actuellement : Clavier.");
        assert_eq!(french.say("Cancels by itself in 5 s, or click anywhere"), "Annulation automatique dans 5 s, ou cliquez n'importe où");
        assert_eq!(french.say("1920 x 1080  (desktop)"), "1920 x 1080  (bureau)");
        let spanish = words(Language::Spanish);
        assert_eq!(spanish.say("Step 2 of 5"), "Paso 2 de 5");
        assert_eq!(spanish.say("Gamepad (Xbox)"), "Mando (Xbox)");
        assert_eq!(spanish.say("3 h ago"), "hace 3 h");
        assert_eq!(spanish.say("Binding: Jump"), "Asignación: Saltar");
    }

    #[test]
    fn a_value_that_fits_a_template_is_said_by_it() {
        let french = words(Language::French);
        assert_eq!(
            french.say("1: 12 stars, 2026-12-01 10:00   2: empty   3: 1 star, 2026-11-30 09:15"),
            "1 : 12 étoiles, 2026-12-01 10:00   2 : vide   3 : 1 étoile, 2026-11-30 09:15"
        );
        assert_eq!(french.say("7 of 10: Building the launcher"), "7 sur 10 : Construction du lanceur");
        assert_eq!(french.say("  Interface pieces found: 25 of 25"), "  Pièces d'interface trouvées : 25 sur 25");
        // Names are left as they are.
        let spanish = words(Language::Spanish);
        assert_eq!(spanish.say("Playing on Speakers (Realtek(R) Audio)"), "Sonando en Speakers (Realtek(R) Audio)");
        // The longer of two texts that start and end alike is tried first.
        let hand = |more: &str| {
            format!("Files of this copy were changed by hand (PLAN.md, a.rs, b.rs{more}), and updating could lose those changes, so nothing was changed. Put the files back or save them elsewhere, then update again.")
        };
        assert!(spanish.say(&hand(" and 2 more")).contains("(PLAN.md, a.rs, b.rs y 2 más) y actualizar"));
        assert!(spanish.say(&hand("")).contains("(PLAN.md, a.rs, b.rs) y actualizar"));
    }

    #[test]
    fn what_was_said_is_not_said_again() {
        let french = words(Language::French);
        let once = french.say("144 fps").into_owned();
        assert_eq!(french.say(&once), once);
        french.keep("Une ligne d'un texte coupé");
        assert_eq!(french.say("Une ligne d'un texte coupé"), "Une ligne d'un texte coupé");
    }

    #[test]
    fn every_translation_has_the_values_of_its_english() {
        for (english, french, spanish) in WORDS {
            let count = |t: &str| t.matches('{').count();
            assert_eq!(count(english), count(french), "{english} / {french}");
            assert_eq!(count(english), count(spanish), "{english} / {spanish}");
            assert!(!french.is_empty() && !spanish.is_empty(), "{english}");
        }
    }

    /// The notes under the Upscaler row are plain constants of the settings page: one changed there
    /// without its line here would be English for a French or Spanish player.
    #[test]
    fn the_notes_under_the_upscaler_row_are_translated() {
        use crate::settings::{DLSS_UPDATER_NOTE, FSR_CARD_NOTE, FSR_OWN_NOTE, FSR_OWN_NOTE_HERE, FSR_OWN_NOTE_MAC, upscaler_missing_note};
        use sb4_settings::Upscaler;
        let notes = [
            FSR_OWN_NOTE,
            FSR_OWN_NOTE_HERE,
            FSR_OWN_NOTE_MAC,
            FSR_CARD_NOTE,
            DLSS_UPDATER_NOTE,
            upscaler_missing_note(Upscaler::Fsr),
            upscaler_missing_note(Upscaler::Xess),
            upscaler_missing_note(Upscaler::Dlss),
            upscaler_missing_note(Upscaler::MetalFx),
        ];
        for note in notes {
            for language in [Language::French, Language::Spanish] {
                assert_ne!(say_in(language, note), note, "{note:?} is English in {language:?}");
            }
        }
    }

    #[test]
    fn each_english_text_is_in_the_table_once() {
        let mut seen = HashSet::new();
        for (english, ..) in WORDS {
            assert!(seen.insert(*english), "{english} twice");
        }
    }

    /// A translation that is another English text would be said a second time as that one.
    #[test]
    fn no_translation_is_another_english_text_said_otherwise() {
        let t = tables();
        for column in 0..2 {
            for said in &t.said[column] {
                if let Some(again) = t.whole[column].get(said) {
                    assert_eq!(again, said, "{said:?} is said, and is also English for {again:?}");
                }
            }
        }
    }

    /// The game's message font, which the look draws its words in, has these letters in each
    /// language's copy; the table uses no others.
    #[test]
    fn the_table_uses_letters_the_message_font_has() {
        let font_has = |c: char| c.is_ascii() || "éèêëàâçîïôûùüœÉÈÀÇÔñáíóúÁÍÓÚÑ¿¡«»°’←→↑↓".contains(c);
        for (english, french, spanish) in WORDS {
            for text in [english, french, spanish] {
                assert!(text.chars().all(font_has), "{text:?}");
            }
        }
    }
}
