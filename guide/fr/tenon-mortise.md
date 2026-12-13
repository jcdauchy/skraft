# Tenon et mortaise

« Tenon et mortaise » ajoute un tenon au bout d'une pièce et creuse la mortaise dans la pièce
qu'elle touche, en une fois. La pièce **A** reçoit le tenon, la pièce **B** la mortaise. La
mortaise reste liée au tenon : elle le suit quand il change.

Il est dans l'onglet « Composer », groupe « Assembler ». Il n'a pas de raccourci.

## Pas à pas

Les deux pièces doivent d'abord se toucher : le bout de la pièce A contre une face de la pièce
B. Ici, une traverse contre un pied.

1. Choisir « Tenon et mortaise ».

   ![« Tenon et mortaise » dans le groupe « Assembler » du ruban](../images/fr/tenon-mortise-01-tool.png)

2. Cliquer la pièce A : la traverse.
3. Cliquer la pièce B : le pied.
4. Une fenêtre demande les dimensions, avec un dessin à l'échelle du bout de la traverse et de
   l'assemblage vu de profil. Cliquer « Assembler ».

   ![La fenêtre « Tenon et mortaise »](../images/fr/tenon-mortise-02-dialog.png)

La traverse a son tenon, ici vu le pied masqué :

![Le tenon au bout de la traverse](../images/fr/tenon-mortise-03-tenon.png)

Et le pied sa mortaise, vue la traverse masquée :

![La mortaise dans le pied](../images/fr/tenon-mortise-04-mortise.png)

Pour changer un assemblage, reprendre l'outil et cliquer les deux mêmes pièces : la fenêtre
s'ouvre sur les dimensions en place, et son bouton dit « Modifier ».

## Taper les cotes

Rien ne se tape pendant le choix des deux pièces : toutes les dimensions se saisissent dans la
fenêtre. Entrée y vaut le bouton, Échap ferme sans rien changer.

## Les options

Dans la barre d'options :

- « Faire » : « Tenon et mortaise », « Tenon seul » (un clic sur le bout qui reçoit le tenon)
  ou « Mortaise seule » (un clic sur la face, près du coin d'où la mesurer).
- « En rafale » : un clic sur la pièce A près du bout à assembler suffit ; la pièce B est
  trouvée et l'assemblage fait avec les dernières dimensions, sans fenêtre.

Dans la fenêtre :

- « Forme » : « Droit », ou « Rond » pour des petits côtés en demi-cercle.
- « Direction » : « D'équerre » au bout, ou « Parallèle » aux chants de la pièce, proposée pour
  un bout coupé en biais.
- « Proportion » : « Libre », avec l'« Épaisseur » saisie, ou « Au tiers » pour un tenon du
  tiers du bois, centré.
- « Arasement » : de la face de référence au tenon.
- « Longueur » : ce que le tenon dépasse du bout ; pour une mortaise seule, « Profondeur » et,
  sur la face, « Longueur ».
- « Épaulement 1 » et « Épaulement 2 » : ce qui reste de part et d'autre.
- « Renfort 1 » et « Renfort 2 » : un tenon renforcé, le renfort sortant de cette longueur sur
  l'épaulement.
- « Nombre de tenons » : plusieurs tenons côte à côte, séparés de « Entre deux tenons ».
- « Jeu des joues » : ce que la mortaise laisse de chaque côté.
- « Vide au fond » : ce que la mortaise a de plus profond que le tenon.

Le menu « Préréglages » garde les dimensions qui servent souvent. Sur un assemblage en place,
le bouton « Retirer » l'enlève : le tenon et sa mortaise.

## Les touches

| Étape | Touche | Effet |
|---|---|---|
| Choix de la pièce B | Échap | Revient au choix de la pièce A |
| Fenêtre | Entrée | Assemble, ou modifie |
| Fenêtre | Échap | Ferme sans rien changer |

## Bon à savoir

- Le bout qui touche doit être un rectangle.
- Des pièces qui ne se touchent pas sont refusées : « aucun bout de la pièce A ne touche une
  face de la pièce B ». Le message donne alors la distance qui les sépare au plus près.
- En rafale, un clic sur une pièce qu'aucune autre ne touche dit « Aucune pièce ne touche un
  bout de celle-ci ».
- Un tenon rond ne peut être renforcé.
- Sur un bout coupé en biais dans les deux sens, seul un tenon « Parallèle » est possible ; ses
  cotes se mesurent sur la section de la pièce.
- La longueur de la pièce A augmente de celle du tenon : c'est elle que lit la liste des
  pièces.
- Les copies placées de la même façon reçoivent leur mortaise avec les autres : les quatre
  traverses d'un cadre se font en une fois si elles sont des copies d'une même pièce.
- Un [assistant d'IA](ai-assistant.md) peut faire, changer et retirer le même assemblage.

## Voir aussi

- [Cheviller](peg.md) : bloquer le tenon par une cheville.
- [Empreindre](imprint.md) : creuser la forme d'une pièce dans une autre.
- [Soustraire](difference.md) : creuser une fois pour toutes, sans lien.
