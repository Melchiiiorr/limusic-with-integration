<div align="center">

<img src="../src-tauri/icons/icon.svg" alt="" width="112">

# Limusic, avec intégrations

**Le lecteur YouTube Music sans pub pour Windows, avec Macro Deck et des playlists plus pratiques.**

<a href="README.md">English</a> · <b>Français</b>

<a href="https://github.com/Melchiiiorr/limusic-with-integration/releases/latest"><img alt="Télécharger pour Windows" src="https://img.shields.io/badge/T%C3%A9l%C3%A9charger-Windows-a10935?style=for-the-badge" height="40"></a>

<img alt="Dernière version" src="https://img.shields.io/github/v/release/Melchiiiorr/limusic-with-integration?style=flat-square&label=version&color=a10935">
<img alt="GPL-3.0" src="https://img.shields.io/badge/licence-GPL--3.0-1881cc?style=flat-square">

</div>

> [!NOTE]
> Fork non officiel de [SimoHypers/limusic](https://github.com/SimoHypers/limusic), le projet qui crée Limusic. Un souci ici ? Dites-le sur [ce dépôt](https://github.com/Melchiiiorr/limusic-with-integration/issues), pas chez eux.

## Ce que ce fork ajoute

| | |
| --- | --- |
| **[Macro Deck](#companion)** | Contrôlez Limusic depuis Macro Deck et voyez-y le titre en cours. |
| **[Étiquettes de playlists](#tags)** | Voyez dans quelles playlists un titre est déjà, avant de l'ajouter deux fois. |
| **[Sélection rapide](#select)** | Choisissez plusieurs titres, puis déplacez, copiez ou retirez-les d'un coup. |
| **[« J'aime » à votre goût](#liked)** | Donnez-lui le nom, la description et l'image de votre choix. |
| **[Disposition modifiable](#layout)** | Placez la recherche, le menu et la barre de lecture où vous voulez. |
| **[Une seule appli sous Windows](#windows)** | La même icône et la même identité, quelle que soit la façon de lancer Limusic. |

<img src="../assets/fork/layout-fr.webp" alt="Limusic avec la recherche et la barre de lecture en haut, et le menu à droite">

<a id="companion"></a>

## Macro Deck

Limusic répond comme [YouTube Music Desktop App](https://github.com/ytmdesktop/ytmdesktop) : l'intégration de Macro Deck prévue pour cette appli marche donc avec lui. Titre, artiste et pochette, lecture, pause, suivant, volume, et un bouton « J'aime » synchronisé dans les deux sens.

C'est désactivé par défaut, seuls les programmes de votre ordinateur peuvent se connecter, et vous autorisez chacun d'eux. Activez-le dans **Paramètres › Intégrations**. Pas à pas : [docs/MACRO-DECK.md](../docs/MACRO-DECK.md).

<img src="../assets/fork/integrations-fr.webp" alt="Macro Deck">

<a id="tags"></a>

## Étiquettes de playlists

Les playlists qui contiennent le titre en cours s'affichent au-dessus de son nom. Cliquez sur l'une d'elles pour l'ouvrir.

Quand vous ajoutez un titre, les playlists qui l'ont déjà passent en premier, avec la mention **Déjà présent**.

<table><tr>
<td width="50%"><img src="../assets/fork/tags-fr.webp" alt="Le titre en cours, avec ses playlists au-dessus du nom"></td>
<td width="50%"><img src="../assets/fork/add-fr.webp" alt="La fenêtre d'ajout, avec les playlists qui ont déjà le titre"></td>
</tr></table>

<a id="select"></a>

## Sélection rapide

| Faites ceci | Pour |
| --- | --- |
| `Ctrl` + clic | Choisir un titre |
| `Maj` + clic | Choisir tout ce qui est entre les deux |
| `Ctrl` + `A` | Choisir toute la playlist |
| `Suppr`, deux fois | Retirer la sélection |
| `Échap` | Annuler |

**Déplacer** ne retire les titres de la playlist qu'une fois qu'ils sont tous dans l'autre.

<img src="../assets/fork/select-fr.webp" alt="Sélection rapide">

<a id="liked"></a>

## « J'aime » à votre goût

YouTube ne laisse personne renommer cette playlist. Ici, vous pouvez, depuis son menu **⋮ › Personnaliser** : nom, description, et une image JPEG, PNG, WebP ou GIF qui colore aussi le haut de la page.

Tout reste sur votre ordinateur, rien n'est envoyé à YouTube, et un clic rétablit l'original.

<table><tr>
<td width="55%"><img src="../assets/fork/liked-fr.webp" alt="« J'aime » à votre goût"></td>
<td width="45%"><img src="../assets/fork/likededit-fr.webp" alt="La fenêtre pour personnaliser « J'aime »"></td>
</tr></table>

<a id="layout"></a>

## Disposition modifiable

Dans **Paramètres › Apparence › Disposition**, cliquez sur un élément de la petite fenêtre pour le déplacer : recherche sur l'accueil ou tout en haut, menu à gauche ou à droite, barre de lecture en bas ou en haut. L'image en haut de cette page montre les trois déplacés.

<a id="windows"></a>

## Une seule appli sous Windows

Lancé au démarrage de Windows ou depuis la barre des tâches, Limusic est maintenant la même appli, avec une seule icône : les outils qui le cherchent le trouvent. Le fork a aussi sa propre icône, pour le distinguer de l'appli officielle.

## Installer

1. Téléchargez le `-setup.exe` de la [dernière version](https://github.com/Melchiiiorr/limusic-with-integration/releases/latest) et lancez-le. Windows peut afficher un avertissement, car l'installateur n'a pas de certificat payant.
2. Si Limusic est déjà installé, choisissez **« Do not uninstall »** (ne pas désinstaller).

Il **remplace** l'appli officielle et garde votre compte, vos réglages et vos playlists. Faites d'abord une sauvegarde, dans **Paramètres › Données et stockage**. Les versions suivantes sont proposées dans l'appli. Pour revenir en arrière, voir [FORK.md](../FORK.md#installing-and-going-back) (en anglais).

Seule la version Windows est faite ici. Pour Linux et macOS, prenez [l'appli officielle](https://github.com/SimoHypers/limusic/releases/latest).

## Le reste, c'est Limusic

Paroles, karaoké, écoute à plusieurs, Discord, Last.fm et tout le reste viennent du projet d'origine : lisez [sa présentation](../README.md) (en anglais), et [soutenez son auteur](https://ko-fi.com/simohypers) si ça vous plaît.

Pour les développeurs : [FORK.md](../FORK.md) liste chaque changement, [UPSTREAM.md](../UPSTREAM.md) dit quelle version est suivie. Licence [GPL-3.0](../LICENSE), comme l'original. Sans lien avec YouTube ni Google.
