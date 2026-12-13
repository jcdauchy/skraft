# Prisme

Le « Prisme » dessine une pièce à partir d'un contour libre, qu'on épaissit ensuite : une
équerre, un gousset, une console, un pied découpé. On trace le contour point par point, on le
ferme, puis on lui donne son épaisseur.

Où : onglet « Construire », groupe « Dessiner ». Raccourci : P.

## Pas à pas

1. Choisir « Prisme ».

   ![« Prisme » dans le groupe « Dessiner » du ruban](../images/fr/prism-01-tool.png)

2. Cliquer le premier point, puis chaque coin du contour. Une longueur se tape aussi : elle
   part dans la direction de la souris. Ici, une équerre en L de 300 sur 300, de 60 de large.

   ![Le contour en cours de tracé](../images/fr/prism-02-profile.png)

3. Fermer le contour : cliquer de nouveau un point déjà posé, double-cliquer, ou Entrée.
4. Monter la souris pour l'épaisseur et cliquer, ou la taper : `18`, puis Entrée.

   ![L'équerre faite : 18 d'épaisseur](../images/fr/prism-03-bracket.png)

Le contour reste modifiable après coup : c'est le profil de la pièce, qu'on retrouve en
l'ouvrant ([Modifier un profil](profile.md)). Dessiné dans une pièce ouverte, le prisme en
devient un solide, qui ajoute ou enlève de la matière ([Le principe de modélisation](modelling.md)).

### Arrondir et cintrer en traçant

Le « Prisme » ne trace que des côtés droits : on pose les coins. Les courbes viennent ensuite,
pendant le tracé, de deux poignées qui apparaissent sur la partie déjà posée, à partir du
troisième point, quand le pointeur s'en approche :

- **le rond**, à l'intérieur d'un coin, règle son congé : le tirer arrondit le coin, le ramener
  sur le coin le rend vif ; tiré vers un congé voisin, il s'accroche là où les deux se
  rejoignent, un point vert à l'endroit où ils se touchent ;
- **le losange**, au milieu d'un côté, règle son bombé : le tirer cintre le côté, le ramener
  sur le côté le redresse.

Une poignée se prend d'un clic et se pose d'un autre, ou se tire. Tant qu'on la tient, sa valeur
se tape. Échap la lâche sans rien changer, et le tracé reprend où il en était. Un losange tenu
montre sa mesure en pointillés : la corde et la flèche, ou le rayon depuis le centre de l'arc ;
la touche de copie, appui bref, passe de l'une à l'autre.

Pour une moulure en doucine, une courbe en S : tracer le zigzag de ses tangentes, puis arrondir
ses deux coins. Les deux arrondis restent tangents l'un à l'autre ; trop grands pour le côté qui
les sépare, ils sont réduits jusqu'à se rejoindre.

1. Tracer les premiers coins du zigzag. Ici, une moulure de 96 sur 38.
2. Prendre le rond d'un coin et taper son rayon : `40`, puis Entrée.
3. Poser le coin suivant, puis arrondir le second coin de la même façon.

   ![Le second coin de la doucine en train d'être arrondi](../images/fr/prism-05-rounding.png)

4. Fermer le contour, monter la souris et taper la longueur de la moulure : `100`.

   ![La moulure faite](../images/fr/prism-06-moulding.png)

## Taper les cotes

Les valeurs s'écrivent dans les « Mesures », sans cliquer nulle part, et Entrée les applique
([Taper des valeurs](values.md)).

- **Un côté droit** (« Longueur ») : `300`, dans la direction de la souris depuis le dernier
  point. Ou un point : `[300;0;0]` dans les axes, `<0;60;0>` depuis le dernier point.
- **Un congé**, son rond tenu (« Congé ») : son rayon, `40`.
- **Un côté cintré**, son losange tenu (« Flèche ») : la hauteur de son bombé, `5`, vers
  l'extérieur (négative : vers l'intérieur) ; ou son rayon suivi de `r`, `40r`. Mesuré par son
  rayon (« Rayon », après un appui bref sur la touche de copie) : le rayon tout court, `40`.
- **L'épaisseur** (« Hauteur ») : `18`.
- **Le décalage** et **le congé**, à tout moment : `3x`, `5r`.
- **Depuis un coin** : les distances du premier point au coin, `20` ou `20;30`.

## Les options

Elles s'affichent dans la carte de l'outil, sous le ruban.

![Les options du « Prisme », numérotées comme ci-dessous](../images/fr/prism-04-options.png)

1. **« Décalage »** : décale le contour fait, pas l'épaisseur : positif vers l'extérieur,
   négatif vers l'intérieur. Le contour tracé reste en pointillés, le contour fait apparaît en
   trait plein.
2. **« Congé »** : arrondit d'un rayon tous les coins, après le décalage. Un coin arrondi par
   son rond garde son propre rayon. Un congé trop grand pour ses côtés est réduit, et son rond
   devient une demi-lune.
3. **« Inversé »** : les nouveaux points s'ajoutent avant le premier au lieu d'après le
   dernier : le contour peut grandir par ses deux bouts.
4. **« Hauteur centrée »** : l'épaisseur s'étend autant de part et d'autre du contour.
5. **« Depuis un coin »** : le premier point se mesure depuis le coin le plus proche du
   pointeur.
6. **« Dessiner dans »** : le prisme va dans le module de la pièce visée au premier clic.
7. **« Pipette »** : le prisme prend la matière de la pièce visée au premier clic.
8. **« Nommage des pièces »** : demande le nom du prisme dès qu'il est fait.

Les options se gardent d'une fois sur l'autre, sauf « Depuis un coin ». « Décalage », « Hauteur centrée »,
« Dessiner dans », « Pipette » et « Nommage des pièces » sont partagés avec les autres formes
([Cuboïde](cuboid.md)) ; dans une pièce ouverte, les trois derniers disparaissent.

## Les touches

Sur Mac, la touche de copie est Option et l'autre touche Cmd ; ailleurs, Ctrl et Alt.

| Étape | Touche | Effet |
|---|---|---|
| Premier point | → ← ↑ | Dessiner perpendiculairement à l'axe rouge, vert ou bleu (↑ : à plat) |
| Premier point | ↓ | Dessiner dans le plan de la face visée |
| Premier point | Option maintenue | Le premier point au centre de la face visée |
| Premier point | Option maintenue, puis Maj | Le contour de la face visée devient celui du prisme |
| Premier point | Cmd | Basculer « Depuis un coin » |
| Points | → ← ↑ | Bloquer le côté sur l'axe rouge, vert ou bleu ; ↓ le libère |
| Points | Maj maintenue | Garder la direction proposée |
| Points | Maj, appui bref | Poser un guide du dernier point vers le pointeur |
| Points | Option | Basculer « Inversé » (sans losange tenu) |
| Points | clic ou glisser sur un rond | Arrondir le coin |
| Points | clic ou glisser sur un losange | Cintrer le côté |
| Losange tenu | Option, appui bref | Mesurer et taper la flèche ou le rayon |
| Points | double-clic, ou Entrée sans valeur | Fermer le contour |
| Points | Échap | Lâcher la poignée tenue, sinon retirer le dernier point |
| Hauteur | Maj maintenue, double-clic | Reprendre la dernière épaisseur |
| Hauteur | Option maintenue | Monter jusqu'à la première face rencontrée |
| Hauteur | Option, appui bref | Basculer « Hauteur centrée » |
| Hauteur | Échap | Revenir aux points, tous gardés |

À partir de trois points, le pointeur s'accroche à un point déjà posé quand il en passe près,
et un clic dessus ferme le contour. Il s'aligne aussi sur les points posés, le long des axes.

## Bon à savoir

- Le plan du contour se décide avec les premiers points : celui de la face visée, du sol, ou
  le plan vertical qui passe par les deux premiers ; à partir de trois points, il est fixé.
  Une flèche au premier point le fixe d'emblée.
- « Il faut au moins trois points pour fermer le contour ».
- « Le contour se croise : impossible de le fermer » : deux côtés se coupent.
- « Le contour revient sur lui-même en un coin sans angle (un arc tangent à son voisin) :
  impossible de le fermer ».
- « Rayon trop petit pour ce côté : au moins 20 » : un rayon tapé avec `r` sur un losange doit
  valoir au moins la moitié du côté.
- Les ronds et les losanges n'apparaissent que sur les côtés assez longs à l'écran : sur un
  petit contour, zoomer.
- « Cette face a des bords ni droits ni en arc (ellipse, courbe libre) : pas prise en charge » :
  la face prise entière (Option puis Maj) a un bord courbe qui n'est pas un arc de cercle.
- « Prisme vide : hauteur nulle » : l'épaisseur vaut zéro.
- « Le décalage ne laisse rien de la forme » : un « Décalage » négatif plus grand que la
  demi-largeur du contour.
- « Le décalage ferait se croiser le contour » : le « Décalage » fermerait une encoche ou
  pincerait un étranglement ; un contour ne peut pas devenir deux morceaux.

## Voir aussi

- [Cuboïde](cuboid.md), [Cylindre](cylinder.md) : les formes simples.
- [Tournage](turn.md) : un contour tourné autour d'un axe plutôt qu'épaissi.
- [Modifier un profil](profile.md) : déplacer les coins et les côtés, arrondir et cintrer après
  coup.
- [Le principe de modélisation](modelling.md) : pièces, solides, profils.
