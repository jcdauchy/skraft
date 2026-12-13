# La liste des pièces

L'espace de travail « Liste des pièces » compte les pièces du modèle : ce qui est posé, en quelle
matière, de quelles dimensions, en combien d'exemplaires. C'est le premier pas vers une liste de
débit.

1. Le premier bouton du ruban, qui porte le nom de l'espace de travail, ouvre leur liste :
   choisir « Liste des pièces ».

   ![« Liste des pièces » dans le menu des espaces de travail](../images/fr/parts-01-switch.png)

2. Le tableau s'affiche à gauche, la vue 3D à droite. On fait glisser leur séparation pour
   donner plus de place à l'un ou à l'autre ; un double-clic la remet au milieu.

   ![Une petite étagère : deux montants, trois tablettes, un dessus](../images/fr/parts-02-list.png)

## Ce que compte le tableau

Une ligne par pièce, quel que soit le nombre de ses copies : les deux montants d'une étagère sont
une seule ligne, avec 2 dans la colonne « Qté ». Les colonnes :

- « Nom » : le nom de la pièce ;
- « Qté » : combien de fois elle est posée dans le modèle, les pièces masquées non comptées ;
- « Longueur », « Largeur », « Épaisseur » : ses dimensions, le long de ses axes rouge, vert et
  bleu ;
- « Long. débit », « Larg. débit » : ses dimensions de débit, en gras, quand sa matière a des
  surcotes : la pièce et sa surcote.

Ce qu'on indique dans la « Provenance » d'une pièce ou d'un module, dans [sa
boîte](#modifier-une-pièce) ou dans les « Infos sur l'entité », change ce qui est compté :

- « Fabriqué » : la pièce est une ligne ; un module fabriqué n'en est pas une, ses pièces le
  sont ;
- « Acheté » : une seule ligne, dans « Articles à acheter », sans détailler ce qu'il contient (une
  coulisse de tiroir est un article) ; une pièce achetée y va aussi, hors du groupe de sa
  matière et de ses calepinages ;
- « Existant » : aucune ligne (un mur, un appareil déjà là).

Une pièce posée en miroir, par la « Symétrie » de [Copier en ligne](copy-line.md) ou par
[Retourner](flip.md), est une autre pièce : le côté gauche d'un caisson n'est pas son côté
droit dès qu'il est rainuré ou plaqué d'un seul chant. Ses exemplaires en miroir forment leur
propre ligne, avec leur propre lettre, sous le même nom ; une icône bleue au bout du nom le
signale. Une pièce dont l'image en miroir est la même, cochée « Symétrique » dans [sa
boîte](#modifier-une-pièce), garde une seule ligne. Il en va de même d'un article acheté.

![Un côté de caisson et sa copie en miroir : deux lignes, la seconde marquée](../images/fr/parts-09-mirrored.png)

## Les groupes

Les pièces se rangent par matière et par dimension standard, comme on les achète : celles de 18
d'un panneau ensemble, celles de 22 à part. Chaque groupe a son propre tableau, bordé à gauche de
la couleur de sa catégorie. Son titre donne la matière et sa dimension (CP Bouleau / 18). Ses
colonnes sont celles de sa catégorie : l'épaisseur d'un panneau et la
section d'un profilé sont dans le titre, un profilé n'a que sa longueur, un article acheté que sa
quantité. Ils se suivent dans l'ordre du [tri](#trier) ; les pièces sans matériau, puis les
articles à acheter, viennent à la fin.

En tête de liste, le « Récapitulatif » reprend chaque groupe sur une ligne : son nombre de pièces
et ce qu'il faut acheter, la surface d'un panneau, le volume d'un bois massif, la longueur d'un
profilé, surcotes comprises. Quand ses matières ont un [prix ou une masse
volumique](materials.md), il donne aussi la masse et le coût de chaque groupe, et leur total.
Chaque ligne est bordée de la couleur de sa catégorie, comme son tableau, et commence par
l'icône du type de sa matière, dans sa colonne, puis par sa couleur ;
le titre de chaque tableau les reprend après son œil. Un clic sur la ligne, ou
sur sa flèche, amène à son tableau, qui s'éclaire un instant pour qu'on le repère ; un groupe
masqué est d'abord montré de nouveau. Le crayon, sur la ligne ou dans la barre du calepinage,
ouvre la [boîte de la matière](materials.md) pour en changer les formats, les surcotes ou les
prix sans quitter la liste. L'œil, à côté du crayon ou au début du titre du tableau, masque le
groupe ; il n'en reste que le titre, grisé, et un second clic le montre de nouveau. L'œil au
début du titre du « Récapitulatif » le masque de même.

La dimension standard vient de la [catégorie de la matière](materials.md) : l'épaisseur d'un
panneau, la section d'un profilé, l'épaisseur brute d'un bois massif (la plus petite qui couvre la
pièce et sa surcote). Une pièce dont la dimension n'est pas dans la liste forme son propre groupe,
sa dimension en orange suivie d'un triangle dans le « Récapitulatif ». Son titre écrit la dimension en couleur
d'alerte, suivie d'« Épaisseur non standard » ou de « Section non standard » : le « + » au bout
de cette alerte ajoute la dimension aux standards de la matière.

![Le dessus, de 25, hors standard : le « + » l'ajoute aux épaisseurs du panneau](../images/fr/parts-05-groups.png)

Un triangle orange au bout du nom d'une pièce signale une épaisseur plus grande que sa largeur :
ses axes sont sans doute à reprendre avec [Réorienter](reorient.md).

## Le calepinage

Le titre du tableau d'un panneau ou d'un profilé porte, à droite, le bouton « Calepinage »,
précédé de l'icône du calepinage. Il ouvre d'abord les réglages du calepinage de ce groupe :

- le type : « Guillotine », des pièces débitées dans un panneau par des coupes qui le traversent,
  « Rectangle », des pièces posées librement sur le panneau, découpées sans le traverser (une
  CNC, un laser), ou « Barre », des longueurs dans des barres (un profilé, ou un panneau débité
  en bandes) ;
- l'onglet « Matériau » : les « Panneaux standards » ou les « Barres standards » à utiliser, une
  ligne par taille, et combien il y en a (vide : autant qu'il faut). Cliquer une ligne pour
  changer de taille ; « + » et « − » ajoutent et retirent une ligne. Puis les « Chutes de
  panneau » ou les « Chutes de barre » : gratuites, elles sont utilisées en premier. Leurs
  tailles se tapent d'un trait, comme `1850x900x2` : la longueur, la largeur, la quantité ; la
  touche `+` passe à une nouvelle ligne, `-` retire celle-ci ;
- l'onglet « Configuration » : l'« Espacement » entre les pièces (le trait de scie), la
  « Marge » aux bords (le rognage), pour la guillotine le nombre de « Niveaux » de coupes, le
  sens des « Premières coupes » et le « Tri des niveaux », puis, pour la guillotine et la barre,
  les « Chutes gardées » : « Toutes », « Au moins » une taille (une « Longueur minimale » pour
  la barre), ou « Aucune ». Sous « Affichage », l'« Origine » : le coin du panneau d'où le calepinage est
  mesuré et dessiné (le bout d'une barre), et pour la guillotine la « Mise en évidence » des
  « Premières coupes », qui les garde éclairées.

Le « Tri des niveaux » range, à chaque niveau de coupe, les bandes et les pièces côte à côte :
« Par taille décroissante », les plus grandes d'abord, ou « Par densité décroissante », les plus
remplies d'abord. Une bande se mesure par ses pièces, pas par la chute qu'elle contient ; les
chutes passent à la fin, et une bande dont la chute longe le bord du panneau y reste, pour que
cette chute reste entière. Le tri ne change ni les coupes ni les chutes, seulement leur ordre.

Le groupe garde ses réglages. Le menu « Préréglages » les enregistre dans « Mes valeurs par
défaut », que reprend un groupe qui n'a pas les siens, ou dans un préréglage nommé (« Scie sur
table », « CNC »), à reprendre d'un clic ; les formats et les chutes, eux, restent ceux du
groupe.

![Les réglages du calepinage des pièces de 18](../images/fr/parts-06-settings.png)

« Calepinage », au pied des réglages, lance le calepinage, qui glisse par-dessus la liste. À
gauche, une colonne de vignettes ; à droite, en grand, celle qui est choisie. Les flèches du
clavier passent de l'une à l'autre quand la souris est sur le calepinage. Quand la liste est
étroite, les vignettes passent en bandeau au-dessus.

La première vignette, choisie à l'ouverture, est le « Récapitulatif » : le rendement et le nombre
de panneaux ou de barres. En grand, il montre le « Stock » (pour chaque format et chaque chute :
combien sont disponibles, utilisés et restants, « — » quand on en prend autant qu'il faut), puis
le « Résultat » : le rendement, les chutes gardées, les coupes et, si la matière a un prix, le
coût. Si le stock ne suffit pas pour toutes les pièces, le calepinage place ce qu'il peut et le
récapitulatif liste les « Pièces non placées », avec leur « Raison » : « Plus grande que tous les
formats » ou « Stock épuisé ». Ajouter des formats ou des quantités dans ses réglages.

Viennent ensuite les panneaux ou les barres : d'abord les chutes de panneau ou de barre, puis
les formats dans l'ordre de l'onglet « Matériau », chacun du plus rempli au moins rempli. Les
panneaux identiques n'ont qu'une vignette, avec leur nombre (« ×2 ») dans le coin ; sous chaque
vignette, son numéro et son rendement. Tous sont à la même échelle, vignettes comme grand dessin :
on voit d'un coup d'œil qu'une chute est plus petite qu'un panneau.

En grand, le panneau a sa taille écrite à l'extérieur, le long des côtés de l'origine ; dessous,
son format et son rendement, puis le tableau de ses « Pièces », avec leur quantité sur ce
panneau. Une petite croix marque l'origine, un cadre en pointillé ce que laisse la marge. Chaque
pièce a la couleur de sa lettre, la même qu'à côté de la lettre dans la colonne « N° » ; ses
cotes de débit longent les bords du côté de l'origine, à leur bout opposé, en rouge quand une
surcote les change. Les chutes gardées sont hachurées, avec leurs cotes. Survolée, une ligne du
tableau éclaire ses pièces sur le panneau et dans la vue 3D.

Les traits de scie sont dessinés à l'épaisseur de la lame : les deux coupes de rive du côté de
l'origine quand il y a une « Marge », puis les coupes du calepinage. Survolé, un trait s'éclaire et dit ce qu'il est (« Coupe de
rive », « Première coupe », « Coupe · niveau 2 »…), sa position depuis l'origine, sa longueur et
le trait de scie. Survolée, une pièce s'éclaire dans la vue 3D : celle-là seulement, pas les
autres exemplaires (une par panneau, quand la vignette en compte plusieurs identiques). Un clic sur une pièce ouvre [sa boîte](#modifier-une-pièce). Dans la barre de titre du calepinage,
le crayon ouvre la boîte de la matière, « Calepinage » rouvre les réglages pour un autre calepinage et
« Fermer » ramène à la liste. En
« Rectangle », le calepinage ne dit que où poser les pièces : ni coupes ni chutes, le chemin de l'outil
est l'affaire de la FAO.

Le calepinage part des formats de la matière et de ses prix ([Les matières](materials.md)). Il est
calculé une fois : rouvert sans que ses pièces ni ses réglages aient changé, il s'affiche
aussitôt.

![Le calepinage des pièces de 18 : les vignettes à gauche, le panneau choisi en grand, ses pièces dessous](../images/fr/parts-07-diagram.png)

## Imprimer le calepinage

Dans la barre de titre du calepinage, l'icône d'imprimante (« Imprimer le calepinage ») et
l'icône d'export (« Exporter le calepinage en PDF ») ouvrent d'abord une boîte de réglages :

- « Papier » : A4, A3 ou Letter ;
- « Orientation » : « Paysage », où les panneaux et les barres sont au plus grand, ou
  « Portrait », qui laisse plus de place à la liste des pièces ;
- « Couleurs » : « Couleurs », chaque pièce dans la couleur de sa lettre comme à l'écran, ou
  « Noir et blanc », les pièces en simple contour, économe en encre.

Par défaut, A4 paysage en couleurs (Letter quand le document est en pouces) ; la boîte reprend
ensuite le dernier choix, et ses « Préréglages » en gardent d'autres. « Imprimer » ouvre la
fenêtre d'impression du système ; « Exporter » demande où enregistrer le fichier PDF.

![La boîte avant d'imprimer le calepinage](../images/fr/parts-09-print.png)

Chaque page porte en tête le titre du calepinage, le nom du document et la date, et son numéro en
bas. La première reprend le « Récapitulatif » : le rendement, puis le « Stock », le « Résultat »
et les « Pièces non placées » s'il y en a. Viennent ensuite les panneaux ou les barres, dessinés
comme à l'écran, les identiques une seule fois avec leur nombre, chacun suivi du tableau de ses
« Pièces ». Un panneau occupe une page ; les barres se suivent tant qu'elles tiennent. Tous sont à
la même échelle.

## Trier

La roue dentée, au bout de la barre de titre de la liste, ouvre ses « Options ». Leur onglet
« Tri » règle l'ordre des groupes et celui des pièces de chaque groupe, comme dans
OpenCutList :

- « Tri des groupes » : « Type de la matière », « Nom de la matière », « Largeur standard »,
  « Épaisseur standard » ;
- « Tri des pièces » : « Épaisseur », « Longueur », « Largeur », « Quantité », « Nom ».

La première propriété de la liste range, les suivantes départagent les égales. Glisser une
propriété la déplace ; le bouton au bout de sa case la trie dans l'autre sens, croissant ou
décroissant. Au départ, les groupes vont par type et par nom, les plus épais d'abord, et les
pièces des plus épaisses, longues et larges aux plus fines. Les dimensions se comparent telles
qu'elles s'affichent : une épaisseur de 18,0004 vaut 18 quand le document montre les millimètres
entiers. Les pièces sans matériau, puis les articles à acheter, restent en dernier.

Les lettres des pièces suivent cet ordre : A est la première pièce de son groupe, dans la liste,
à l'impression et sur les calepinages. Les titres des colonnes ne trient pas.

« Valider » applique le tri au document : il est enregistré avec lui, sans compter comme une
modification qu'on annule. Les « Préréglages » gardent des tris pour les reprendre, et « Mes
valeurs par défaut » est celui des nouveaux documents.

![Les options de la liste : le tri des groupes et celui des pièces](../images/fr/parts-03-sort.png)

## La liste d'une sélection

Ce qui est sélectionné dans la vue limite la liste à ses pièces : leurs lignes, leurs quantités,
leurs groupes et leurs calepinages ne comptent que les exemplaires sélectionnés. Une ligne le
rappelle en tête de liste. Rien de sélectionné, la liste compte tout le modèle.

![Les trois tablettes sélectionnées dans la vue : la liste ne compte qu'elles](../images/fr/parts-04-selection.png)

Dans l'autre sens, passer le pointeur sur une ligne marque dans la vue tous les exemplaires de
cette pièce.

## Chercher une pièce

Le champ de recherche, en haut de la liste, ne garde que les pièces dont le nom ou la matière
contient chaque mot tapé, sans tenir compte des majuscules ni des accents : « chene mont » garde
les montants en chêne. Comme une sélection, la recherche vaut pour toute la liste : le
« Récapitulatif », les totaux, l'impression et les calepinages ne comptent que ces pièces. Une
ligne le rappelle en tête de liste. Échap ou la croix au bout du champ l'effacent.

Avec une sélection ou une recherche, chaque pièce garde sa lettre, celle qu'elle a dans la liste
de tout le modèle : ses calepinages portent les mêmes lettres que la liste complète.

![« Pièce#2 » cherchée : la liste ne garde qu'elle, avec sa lettre B](../images/fr/parts-11-search.png)

## Imprimer la liste

Dans la barre de titre « Liste des pièces », l'icône d'imprimante (« Imprimer la liste des
pièces ») et l'icône d'export (« Exporter la liste des pièces en PDF ») ouvrent la même boîte que
pour le calepinage, avec ses propres réglages : A4 portrait par défaut, et la case « Un groupe par
page ».

![La boîte avant d'imprimer la liste des pièces](../images/fr/parts-10-print-list.png)

La liste imprimée est celle de l'écran : seules les pièces de la sélection quand il y en a une,
sans les groupes ni le récapitulatif masqués par leur œil, dans l'ordre du tri. Chaque page porte en tête le titre,
le nom du document et la date, et son numéro en bas. Viennent d'abord le « Récapitulatif », avec
la ligne « Total » quand les matières ont une masse ou un prix, puis chaque groupe sous son titre,
avec les colonnes de l'écran ; une pièce en miroir est suivie de « (miroir) ».

Les groupes se suivent ; un groupe qui tient sur une page n'est pas coupé. Avec « Un groupe par
page », le récapitulatif est seul sur la première page et chaque groupe commence la sienne : pour
donner à chacun la liste de son matériau ou de sa machine.

## Modifier une pièce

Un clic sur une ligne, ou sur le crayon au bout de son nom, ouvre la boîte de la pièce. Elle
s'ouvre aussi par « Modifier… » dans les « Infos sur l'entité », et dans la
[bibliothèque](library.md) d'un double-clic ou par « Modifier » dans son menu.

En haut, la pièce en 3D. On la tourne en glissant, on la déplace avec Maj, et les autres gestes
sont ceux de la vue 3D, réglés dans les préférences. Les boutons à gauche la montrent en vue
isométrique, de dessus, de face ou de droite ; « Tout voir », ou un double-clic, la recadre.

Dessous :

- « Nom » ;
- « Matériau », choisi dans la liste des matières, chacune avec l'icône de son type et sa
  couleur, et « Finition » ;
- « Provenance » : « Fabriqué », « Acheté » ou « Existant » ;
- « Symétrique » : la pièce est sa propre image en miroir, ses exemplaires en miroir comptent
  avec les autres ;
- « Description » et « URL », facultatives : ce qu'est la pièce, d'où elle vient.

Une page « Propriétés » s'ajoute quand la pièce en a. Rien ne change tant que la boîte est
ouverte : « Valider » applique tout d'un coup, une seule annulation ; « Annuler » ou Échap
n'appliquent rien. Un module a la même boîte, sans matière ni finition.

![La boîte d'une tablette : sa vue 3D, son nom, sa matière](../images/fr/parts-08-box.png)
