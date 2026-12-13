# Modifier un profil

Une pièce faite avec le [Prisme](prism.md), le [Cuboïde](cuboid.md), le [Cylindre](cylinder.md)
ou le [Tournage](turn.md) garde son contour : son profil. On le modifie après coup avec l'outil
« Profil » : déplacer un coin ou un côté, arrondir un coin, cintrer un côté. La pièce suit.

Où : ouvrir la pièce d'un double-clic, puis son solide d'un autre double-clic. Ou cliquer
« Profil » sur la ligne du solide, dans le « Navigateur ».

## Pas à pas

Ici, une tablette de 400 sur 150, de 18 d'épaisseur, vue de dessus.

1. Double-cliquer la tablette pour l'ouvrir, puis double-cliquer de nouveau pour ouvrir son
   profil. Le contour s'affiche avec ses poignées : un carré à chaque coin ; sous le pointeur,
   un losange au milieu du côté survolé.

   ![Le profil de la tablette, le côté du haut sous le pointeur](../images/fr/profile-01-grips.png)

2. Cliquer le losange du côté du haut, puis taper la hauteur de son bombé : `30`, puis Entrée.
   Le côté se cintre vers l'extérieur.
3. Approcher le pointeur du coin en haut à droite : une petite poignée ronde apparaît juste à
   l'intérieur. La cliquer, puis taper le rayon : `40`, puis Entrée. Le congé reste tangent au
   côté droit comme au côté cintré.

   ![Le côté cintré et le coin arrondi](../images/fr/profile-02-edited.png)

4. Échap, ou un clic hors de la pièce, referme le profil.

Chaque poignée a un seul geste. Elle se prend d'un clic et se pose d'un autre, ou se tire ;
Échap annule le geste en cours. Chaque geste s'annule ensuite d'un coup.

- **Un coin** (carré) se déplace seul : ses deux côtés pivotent pour le suivre. Avec Maj
  maintenue, ses deux côtés gardent leur direction et se décalent avec lui : un rectangle reste
  un rectangle. Le pointeur l'indique : « Côtés gardés ».
  Posé sur un coin voisin, il fusionne avec lui : le pointeur s'y accroche et affiche
  « Fusionner les coins ». Au clic, le coin déplacé disparaît avec le côté qui les reliait ;
  le voisin reste à sa place et garde son congé.
- **Un côté**, pris n'importe où le long de lui, se décale parallèlement à lui-même ; ses voisins
  s'allongent ou raccourcissent. Un côté cintré garde son bombé.
- **Le losange** au milieu d'un côté règle son bombé : le côté passe par le pointeur. Ramené sur
  le côté, il le redresse ; il s'accroche aussi au demi-cercle. Sa mesure s'affiche en
  pointillés : la corde et la flèche, ou le rayon depuis le centre de l'arc. La touche de copie,
  appui bref, passe de l'une à l'autre. Un double-clic sur le losange reprend le dernier bombé
  donné, dans la mesure affichée (la flèche, ou le rayon) et du même côté.
- **Le rond** à l'intérieur d'un coin règle son congé. Ramené sur le coin, il le rend vif.
  Tiré vers un congé voisin, il s'accroche au rayon où les deux se rejoignent, tangents : un
  point vert marque l'endroit où ils se touchent, et « Tangent au congé voisin » s'affiche.
- **Un double-clic sur un côté droit** y ajoute un coin.
- **Suppr** sur un coin le retire ; sur un rond, rend le coin vif ; sur un losange, redresse
  le côté.

Les arrondis restent tangents quoi qu'on tire : un congé est un rayon porté par son coin, pas
un arc posé une fois pour toutes. Une courbe en S, une doucine, est un zigzag de coins arrondis :
tirer un de ses coins la garde lisse.

## Voir le profil seul

Le profil s'affiche sur le dessous de la pièce, les autres solides de la pièce estompés autour.
Pour le voir seul, à plat :

- « Masquer le reste de la pièce » (Maj+W), dans le ▾ de la barre de vue, ne laisse que le
  contour et ses poignées : ni le solide, ni les autres solides de la pièce ;
- « Dessus », dans les « Vues standard », se place face au profil, quelle que soit la façon
  dont la pièce est posée ; avec la « Projection parallèle », on le voit comme un dessin.

![Le profil seul, vu de dessus](../images/fr/profile-03-alone.png)

Avec « Masquer le reste du modèle » en plus, le « Zoom étendu » cadre le solide seul. Le
réglage reste actif pour les profils suivants ; Maj+W de nouveau rend le reste.
Voir [La vue](view.md#masquer-le-reste).

## Taper les cotes

Les valeurs s'écrivent dans les « Mesures » pendant qu'une poignée est tenue, et Entrée les
applique ([Taper des valeurs](values.md)).

- **Un coin ou un côté** (« Distance ») : la distance du déplacement, dans la direction de la
  souris ; pour un coin, aussi un point, `[300;0;0]` ou `<0;20;0>`.
- **Un côté cintré** (« Flèche ») : la hauteur de son bombé, `30`, vers l'extérieur pour un côté
  droit (négative : de l'autre côté) ; ou son rayon suivi de `r`, `250r`. Mesuré par son rayon
  (« Rayon », après un appui bref sur la touche de copie) : le rayon tout court, `250`. Ce
  choix reste pour les losanges suivants.
- **Un congé** (« Congé ») : son rayon, `40`.
- **Un disque** (« Rayon ») : le profil d'un cylindre n'a qu'une poignée, son rayon.

## Les touches

Sur Mac, la touche de copie est Option ; ailleurs, Ctrl.

| Poignée | Touche | Effet |
|---|---|---|
| Coin | Maj maintenue | Garder la direction de ses côtés |
| Coin | → ← ↑ | Bloquer le déplacement sur l'axe rouge, vert ou bleu |
| Coin | Suppr | Retirer le coin |
| Coin | posé sur un voisin | Fusionner les deux coins |
| Côté droit | double-clic | Ajouter un coin |
| Losange | Option, appui bref | Mesurer et taper la flèche ou le rayon |
| Losange | double-clic | Reprendre le dernier bombé |
| Losange | Suppr | Redresser le côté |
| Rond | Maj maintenue, double-clic | Reprendre le dernier rayon de congé |
| Rond | Suppr | Rendre le coin vif |
| Toutes | Échap | Annuler le geste en cours ; sans geste, refermer le profil |

## Bon à savoir

- Un congé trop grand pour ses côtés est réduit, et son rond devient une demi-lune. Au survol,
  sa cote dit les deux rayons, « 300 · demandé 400 », et l'arc demandé s'affiche en
  pointillés. Le rayon demandé est gardé et revient quand on redonne de la place.
- Deux congés qui se partagent un côté trop court sont réduits ensemble, jusqu'à se rejoindre
  sans cassure. Pour que l'un touche l'autre sans le réduire, tirer son rond jusqu'à ce qu'il
  s'accroche.
- Le profil d'une pièce tournée se modifie de la même façon. Un coin ou un côté s'arrête sur
  l'axe sans le traverser, et un coin posé sur l'axe glisse le long de lui.
- L'épaisseur ne se règle pas ici : elle s'étire avec [Étirer](stretch.md).
- « Le contour se croiserait, ou n'aurait plus d'aire : non appliqué ». C'est aussi le cas
  d'un coin posé sur un autre coin qui n'est pas son voisin.
- « Il faut au moins trois coins, ou un côté cintré : non appliqué » : en retirant ou en
  fusionnant un coin d'un triangle, par exemple.
- « Un coin n'aurait plus d'angle, son arc tangent au côté voisin : non appliqué » : la
  flèche atteint sa limite, celle d'un demi-cercle sur le côté (la moitié du côté) quand ses
  voisins lui sont d'équerre. Juste en dessous, elle passe.
- « Ce coin ne peut pas être arrondi : ses côtés s'y suivent déjà sans angle ».
- « Rayon trop petit pour ce côté : au moins 200 » : un rayon tapé avec `r` doit valoir au moins
  la moitié du côté.

## Voir aussi

- [Prisme](prism.md) : tracer un contour, l'arrondir et le cintrer en traçant.
- [Tournage](turn.md) : un demi-profil tourné autour d'un axe.
- [Étirer](stretch.md) : changer l'épaisseur.
