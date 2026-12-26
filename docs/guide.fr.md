# Harper en français : installation et utilisation

Harper vérifie l'orthographe et la grammaire entièrement sur votre ordinateur et n'envoie votre texte nulle part. La
version officielle ne connaît que l'anglais. Ce module y ajoute le français. Les mots viennent du dictionnaire du projet
[Grammalecte](https://grammalecte.net), les règles de grammaire sont écrites dans ce projet.

C'est une première version, non officielle. Ni Grammalecte ni Harper ne l'ont examinée.

## Que vérifie le module ?

- **L'orthographe**, avec le dictionnaire « Toutes variantes » de Grammalecte, y compris après une apostrophe (*l'homme*,
  *jusqu'à*).
- **Les verbes** : *j'ai manger*, *pour mangé*, *il a du partir*, *tu mange*, *je peut*, *ils mange*, *si j'aurais su*.
- **Les accords** : *les chat*, *un problèmes*, *tout les jours*.
- **L'élision** : *le homme*, *si il*, *ma amie*, *l'haricot*.
- **Les mots que l'on confond** : *il à faim*, *d'ou*, *il c'est trompé*, *il a était*, *sa va*.
- **Les expressions déformées** : *en temps que*, *quelque soit*, *soit disant*, *plus pire* et d'autres.
- **La typographie** : traits d'union oubliés (*est ce que*, *a t'il*, *celui ci*), mots répétés, doubles espaces,
  unités collées au nombre, minuscule au début d'une phrase.

Chaque règle peut être désactivée séparément.

Le module ne trouve pas toutes les fautes, loin de là. Il est prudent : il préfère se taire plutôt que de signaler une
phrase correcte.

Deux choix à connaître :

- L'orthographe d'usage et les graphies rectifiées de 1990 sont toutes deux acceptées (*connaître* et *connaitre*,
  *août* et *aout*). Les majuscules sans accent (*Etat*) sont signalées.
- L'espace devant `;`, `:`, `!` et `?` n'est pas vérifiée, car l'usage varie d'un pays à l'autre.

## De quoi avez-vous besoin ?

1. De `harper-fr.wasm`, que vous trouverez à la page Releases de ce projet.
2. D'un Harper capable de charger des modules de langue. La version ordinaire ne l'est pas encore. Des programmes qui
   le sont (`harper-ls` pour les éditeurs et `harper-cli` pour la ligne de commande, sous Linux et Windows) se trouvent
   parmi les [versions publiées de harper-sk](https://github.com/sk-spell/harper-sk/releases), sous un nom qui commence
   par `tools-v`. Ils ne contiennent pas de slovaque et fonctionnent avec n'importe quel module. Vous pouvez aussi les
   compiler à partir de [Dronakurl/harper](https://github.com/Dronakurl/harper/tree/feature/language-plugins).

Il n'existe pas encore d'extension prête à l'emploi avec le français pour Firefox, Thunderbird ou Chrome.

## Installation

Décompressez `harper-cli` et `harper-ls` dans un dossier de votre PATH, puis installez le module :

    harper-cli plugin install harper-fr.wasm
    harper-cli plugin list

La seconde commande affiche `fr Français`. Pour vérifier un fichier :

    harper-cli lint --language fr texte.txt

## Éditeurs

Tout éditeur qui sait utiliser un serveur de langage peut se servir de `harper-ls`. Celui-ci reconnaît la langue d'un
document de dix mots ou plus. Il vérifie les textes plus courts dans la langue indiquée par `fallbackLanguage`, c'est-à-dire
en anglais, sauf si vous choisissez `fr` :

    { "harper-ls": { "language": "auto", "fallbackLanguage": "fr" } }

## Désinstallation

    harper-cli plugin remove fr

## Erreurs et suggestions

- Un mot manque dans le dictionnaire ou y est mal écrit : signalez-le à
  [Grammalecte](https://grammalecte.net/home.php?prj=fr), où le dictionnaire est tenu à jour.
- Une phrase correcte est signalée, une règle manque ou quelque chose ne marche pas : signalez-le à ce projet, avec la
  phrase entière.
