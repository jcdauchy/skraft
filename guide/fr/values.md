# Taper des valeurs

Pendant qu'un outil travaille, une longueur, un angle ou un nombre de copies se tape au
clavier, sans cliquer nulle part. La saisie s'écrit dans les « Mesures », en bas à droite de la
fenêtre, et dans les bulles de longueur de l'aperçu ; Entrée l'applique. Ce qui suit vaut pour
tous les outils ; la page de chacun dit ce qu'il attend à chaque étape.

![La base d'un cuboïde : `600` tapé pour la première longueur, `@*2` pour la seconde](../images/fr/values-01-typing.png)

Chaque bulle montre la valeur tapée pour elle, et un calcul y montre son résultat en gris. Le
point-virgule passe à la bulle suivante. Tant qu'on n'a pas appuyé sur Entrée, l'aperçu suit
encore la souris.

## Les nombres et les unités

Un nombre seul est dans l'unité du document : `18`. On peut en donner une autre : `18mm`,
`1.8cm`, `2m`, `3in` ou `3"`, `2ft` ou `2'`, `1'6"`, `1yd`. Les angles sont en degrés : `45`
ou `45°`.

La virgule décimale suit le système : en français, `10,5` et `10.5` se lisent tous deux dix et
demi.

## Plusieurs valeurs

Quand l'outil attend plusieurs valeurs (les deux côtés d'une base, une base et sa hauteur), on
les sépare par un point-virgule (sur un système qui écrit `10.5`, la virgule les sépare aussi,
et c'est elle que montrent la boîte de mesures et les aides de la barre d'état) :

- `600;400` : deux valeurs ;
- `;400` : une place vide garde la valeur en cours, ici la première ;
- `600=` : le signe égal répète la valeur, `600;600` ; `50==` en fait trois ;
- les valeurs en trop sont laissées de côté, sans erreur.

## Les calculs

Une valeur peut être un calcul : `+`, `-`, `*`, `/` et les parenthèses.

- `600-2*18` : une tablette entre deux montants de 18 ;
- `@` est la valeur en cours, celle que donne la souris : `@/2` pour sa moitié, `@+19` ;
- `min(@; 300)` et `max(@; 300)` : la plus petite ou la plus grande des valeurs ;
- `floor(@; 12; 15; 18; 22)` : la plus grande des valeurs 12, 15, 18 et 22 qui ne dépasse pas
  la valeur en cours, pour tomber sur une épaisseur du commerce ; `ceil` prend la plus petite
  qui l'atteint.

Les unités se vérifient : `2m*3` se lit, `2m*3m` est refusé.

## Ce que certains outils acceptent en plus

- Une lettre après le nombre, selon l'outil : le « Décalage » `3x` et le « Congé » `5r` des
  formes, un nombre de copies `5x` pour les copies.
- Un point : `[100;0;50]` donne ses coordonnées dans les axes du contexte ouvert ;
  `<100;0;50>` le décalage depuis le point de départ, pour un déplacement.

## Dans les champs

Les champs de la carte de l'outil, des « Infos sur l'entité » et des fenêtres prennent les
mêmes saisies. Dans la carte de l'outil et les « Infos sur l'entité », Entrée ou un clic
ailleurs applique la valeur ; Échap remet celle d'avant. Le `×` au bout d'un champ y revient
d'un clic : un nombre reprend sa valeur de départ (2 mm pour le rayon d'« Arrondir », 0 quand
il n'en a pas), un nom s'efface pour en taper un autre.

## Quand la saisie est refusée

Rien n'est appliqué, et un message dit ce qui ne va pas, par exemple :

- « division par zéro » ;
- « unités incompatibles » : `2m*3m` ;
- « parenthèse fermante manquante » ;
- « min : au moins deux valeurs » : `min(8)` ;
- « floor : aucune valeur ne convient » : aucune des valeurs proposées ne tombe au-dessous de la
  valeur en cours.
