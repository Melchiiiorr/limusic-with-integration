# Tester Limusic avec Macro Deck

Limusic se fait passer pour YouTube Music Desktop App (YTMDesktop). Dans Macro Deck, tout s'appelle donc
encore « YouTube Music Desktop App ». C'est normal.

## Avant

1. Ferme complètement YTMDesktop, icône près de l'horloge comprise. Les deux applis utilisent le même port (9863).
2. Dans Limusic, connecte-toi à ton compte. Sans compte, impossible d'aimer un titre.

## Relier Macro Deck (intégration officielle)

1. Limusic : Paramètres › Intégrations. Active « Laisser d'autres programmes contrôler Limusic », puis
   « Autoriser de nouvelles applis ».
2. Macro Deck : dans les intégrations, ajoute « YouTube Music Desktop App ». Si elle est déjà là pour
   YTMDesktop, refais l'autorisation : l'ancien accès ne vaut pas pour Limusic.
3. Macro Deck affiche un code. Clique tout de suite sur « Continuer ». Limusic affiche une fenêtre avec le nom
   « Macro Deck » et un code. Si les deux codes sont les mêmes, clique sur « Autoriser » (tu as 30 secondes).

## Faire le bouton « J'aime »

1. Crée un bouton avec l'action « Noter le morceau » (*Rate Track*), réglée sur « Basculer Aimer » (*Toggle Like*).
2. Pour changer son apparence, utilise la variable `ytmdesktop_like_status` (ou `ytmdesktop_is_liked`).

## Vérifier

| Fais ceci | Tu dois voir |
| --- | --- |
| Lance un titre dans Limusic | Titre, artiste et pochette dans Macro Deck |
| Aime le titre **dans Limusic** | La variable change dans Macro Deck |
| Appuie sur le bouton **dans Macro Deck** | Le cœur change dans Limusic, et le titre aussi dans YouTube Music |
| Pause, suivant, volume depuis Macro Deck | Limusic obéit |
| Ferme puis rouvre Limusic | Macro Deck se reconnecte seul, sans nouveau code |
| Limusic : Intégrations › « Révoquer » | Macro Deck perd l'accès |

## Music Player Studio

1. Relie-le comme ci-dessus : c'est une autre appli, avec son propre code. Rallume d'abord « Autoriser de
   nouvelles applis », qui s'éteint après chaque accord.
2. Le volume et les commandes passent par le même serveur. En revanche, le plugin reconnaît YouTube Music au
   nom de l'appli qui joue, et `limusic` ne semble pas être dans sa liste. À corriger dans son code source.

## Si ça ne marche pas

- « Le port 9863 est déjà utilisé » : YTMDesktop tourne encore. Ferme-le, puis « Réessayer ».
- Aucun code : « Autoriser de nouvelles applis » s'est éteint après 5 minutes. Rallume-le.
- Le bouton « J'aime » ne fait rien : tu n'es pas connecté, ou c'est un fichier de ton ordinateur.

## Ce qui diffère de YTMDesktop

- Couper le son met le volume à 0.
- Impossible de retirer ou de déplacer le titre en cours, ou de placer un titre avant lui.
- Une playlist entière s'ajoute juste après le titre en cours ou à la fin, pas au milieu.
- Les titres de la lecture automatique sont dans la file normale.
