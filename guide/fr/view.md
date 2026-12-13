# La vue

La vue montre le modèle en 3D. On y tourne, on zoome et on se déplace à la souris ou au
trackpad, selon le style de navigation choisi dans les « Préférences ».

## La barre de vue

La barre de vue, contre le bord gauche de la vue, rassemble ses réglages ; on la passe au bord
droit en la tirant par sa poignée. Le premier bouton
ouvre les « Vues standard » : « Dessus », « Face », « Droite », « Arrière », « Gauche » et
« Iso ». Les suivants : le « Zoom étendu », la « Projection parallèle », le « Rayon X »,
« Masquer le reste du modèle » et « Afficher la coupe ». Le dernier bouton ▾ en ajoute
d'autres, à épingler dans la barre.

Les vues standard et les cadrages sont aussi dans l'onglet « Inspecter », groupe « Vue », du
ruban, avec leurs raccourcis (⌘ sur Mac, Ctrl ailleurs) :

| Commande | Raccourci |
|---|---|
| « Dessus » | ⌘1 |
| « Face » | ⌘2 |
| « Droite » | ⌘3 |
| « Arrière » | ⌘4 |
| « Gauche » | ⌘5 |
| « Iso » | ⌘6 |
| « Zoom étendu » | Maj+Z |
| « Masquer le reste du modèle » | W |
| « Masquer le reste de la pièce » | Maj+W |

![La barre de vue : « Vues standard » en haut](../images/fr/view-01-bar.png)

La vue de dessus et la vue de face :

![Vue de dessus](../images/fr/view-02-top.png)

![Vue de face](../images/fr/view-03-front.png)

## Cadrer

« Zoom étendu » (Maj+Z) cadre tout le modèle. « Zoom sélection » ne cadre que la sélection,
sans changer la direction de la vue : dans un grand modèle, on va ainsi droit à une petite
pièce. On le trouve dans le groupe « Vue » du ruban, le ▾ de la barre de vue, la
[« Palette de commandes »](palette.md),
et au clic droit sur une ligne du « Navigateur », qui choisit cette ligne si elle n'est pas
déjà sélectionnée. Sans sélection, il est grisé.

![Le cylindre cadré par « Zoom sélection »](../images/fr/view-05-zoom-selection.png)

## Masquer le reste

Quand on modifie une pièce ou un module, le reste du modèle s'estompe. « Masquer le reste du
modèle » (W) le fait disparaître.

Dans une pièce ouverte, on descend encore d'un niveau en ouvrant une
[composition](bodies.md) ou un [profil](profile.md) : le reste de la pièce s'estompe à son
tour. « Masquer le reste de la pièce » (Maj+W), dans le ▾ de la barre de vue, le fait
disparaître. Autour d'un profil ouvert, il ne reste alors que son contour.

Les deux réglages sont enregistrés avec le document. Ensemble, le « Zoom étendu » cadre ce qui
reste affiché.

## Ce que la vue montre

Dans le ▾ de la barre de vue ou la [« Palette de commandes »](palette.md) :

- « Grille » montre une grille au sol ;
- « Axes » montre ou masque les axes ;
- « Guides » montre ou masque les guides ;
- « Silhouettes » trace le contour apparent des faces courbes, comme le flanc d'un cylindre.

## Masquer une pièce

« Effacer », avec Maj maintenu, masque la pièce cliquée au lieu de l'effacer. Dans le
« Navigateur », l'œil au bout de sa ligne la masque ou la montre.

![Le cylindre masqué](../images/fr/view-04-hidden.png)

« Voir les éléments masqués » les montre en transparence, pour les retrouver : on peut alors
les cliquer comme les autres.

![Le cylindre masqué, vu en transparence](../images/fr/view-06-show-hidden.png)

Pour en faire réapparaître une, « Effacer » avec Maj maintenu la réaffiche : au survol, tant que
Maj est enfoncé, elle se montre déjà telle qu'elle reviendra. « Tout afficher » les rend toutes
visibles.

## Le menu d'une pièce

Un clic droit sur une pièce, dans la vue, ouvre son menu, quel que soit l'outil tant qu'il n'a
rien commencé :

- « Masquer », ou « Afficher » sur une pièce masquée ;
- « Grouper », quand plusieurs pièces sont sélectionnées ;
- « Aplatir » et « Dégrouper », sur un module ;
- « Effacer ».

Si la pièce fait partie de la sélection, le menu agit sur toute la sélection ; sinon, sur elle
seule. L'ouvrir ne change rien : la pièce reste surlignée tant qu'il est ouvert.

![Le menu du cylindre masqué, ouvert d'un clic droit](../images/fr/view-07-menu.png)

Sur une ligne du « Navigateur », le clic droit ouvre le même menu, avec en plus « Zoom
sélection » et « Renommer ». Sur un écran tactile, un appui long, relâché sans bouger, ouvre le
menu ; un appui long suivi d'un glissement trace un rectangle de sélection.

## Les panneaux

Les panneaux se montrent ou se masquent par la « Palette de commandes » : « Panneau Infos sur
l'entité », « Panneau Matières », « Panneau Navigateur » et « Panneau Bibliothèque ». Ils se
replient d'un clic sur leur titre et se déplacent en tirant ce titre.
