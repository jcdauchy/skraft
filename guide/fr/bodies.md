# Grouper et dégrouper

Une pièce ouverte montre ses corps : ses bruts et ses usinages. Le « Navigateur » les liste
sous la pièce. Ici, une traverse percée de deux trous : un brut et deux usinages.

![Les corps de la traverse dans le « Navigateur »](../images/fr/bodies-01-navigator.png)

Des corps peuvent être réunis en une **composition** : ils se déplacent ensemble, se copient
ensemble, et un usinage dans une composition n'enlève de matière qu'aux bruts de sa composition.

1. Dans la pièce ouverte, sélectionner les corps à grouper : ici les deux trous.
2. Dans l'onglet « Composer », groupe « Composants », choisir « Grouper » (raccourci G).

   ![« Grouper » dans le groupe « Composants » du ruban](../images/fr/bodies-02-tool.png)

Les deux trous forment maintenant une composition.

![La composition dans le « Navigateur »](../images/fr/bodies-03-grouped.png)

« Grouper » est la même commande partout : hors d'une pièce, elle réunit les pièces
sélectionnées en un [module](modelling.md#grouper-les-pièces-en-modules) ; sur une feuille, les
éléments en une [composition](annotate.md#les-compositions). « Dégrouper », à côté, défait ce
que « Grouper » a fait : une composition sélectionnée rend ses corps à la pièce, un module
ses pièces. Les deux sont aussi au clic droit, dans la vue, sur ce qui est sélectionné
([Le menu d'une pièce](view.md#le-menu-dune-pièce)).

Pour sortir un seul corps d'une composition, l'ouvrir d'un double-clic, puis faire un clic droit
sur le corps dans le « Navigateur » et choisir « Sortir de la composition ». Le corps revient au
niveau de la pièce.

![Un trou sorti de la composition](../images/fr/bodies-04-moved-out.png)

## Voir un corps depuis le « Navigateur »

Pièce fermée, déplier sa ligne dans le « Navigateur » liste ses corps. Survoler l'un d'eux le
dessine dans la vue, à travers la pièce : rempli de la couleur de ce qu'il est, rouge pour un
usinage, la matière de la pièce pour un brut ; ses arêtes en trait plein là où elles se voient,
en tirets là où la matière les cache. Une composition montre ce qu'elle donne, un « Profil »
seulement son contour.

![Un trou survolé dans le « Navigateur », dessiné à travers la traverse](../images/fr/bodies-05-hover.png)

Pièce ouverte, ses corps sont déjà dessinés : le survol d'une ligne marque le corps dans la vue.
