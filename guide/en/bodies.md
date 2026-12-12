<!-- src: bc46ffc68199 -->
# Grouping and ungrouping

<!-- src: ea387e500d39 -->
An open part shows its bodies: its blanks and its machinings. The “Navigator” lists them under
the part. Here, a rail drilled with two holes: a blank and two machinings.

<!-- src: a9c88d263b9d -->
![The rail's bodies in the “Navigator”](../images/en/bodies-01-navigator.png)

<!-- src: beeee0a5dc6c -->
Bodies can be gathered into a **composition**: they move together, copy together, and a
machining in a composition takes material away only from the blanks of its composition.

<!-- src: bbf20ec1b2b1 -->
1. In the open part, select the bodies to group: here the two holes.
2. In the “Compose” tab, “Components” group, choose “Group” (shortcut G).

<!-- src: 82523e7b378d -->
   ![“Group” in the ribbon's “Components” group](../images/en/bodies-02-tool.png)

<!-- src: 1b449ab036b0 -->
The two holes now make a composition.

<!-- src: 533fb05c8be1 -->
![The composition in the “Navigator”](../images/en/bodies-03-grouped.png)

<!-- src: 977ec691447d -->
“Group” is the same command everywhere: outside a part, it gathers the selected parts into a
[module](modelling.md#grouping-the-parts-into-modules); on a sheet, the elements into a
[composition](annotate.md#compositions). “Ungroup”, next to it, undoes what “Group” did: a
selected composition gives its bodies back to the part, a module its parts. Both are also on
the right click, in the view, on what is selected ([A part's menu](view.md#a-parts-menu)).

<!-- src: 9a6bd73f3c01 -->
To take a single body out of a composition, open it with a double-click, then right-click the
body in the “Navigator” and choose “Move Out of Composition”. The body comes back to the part's
level.

<!-- src: 29b98740359c -->
![A hole taken out of the composition](../images/en/bodies-04-moved-out.png)

<!-- src: 67afc8caedac -->
## Seeing a body from the “Navigator”

<!-- src: f7514eef818e -->
With the part closed, unfolding its row in the “Navigator” lists its bodies. Hovering one of them
draws it in the view, through the part: filled with the colour of what it is, red for a
machining, the part's material for a blank; its edges plain where they are seen, dashed where the
material hides them. A composition shows what it gives, a “Profile” only its outline.

<!-- src: 8043c51757fb -->
![A hole hovered in the “Navigator”, drawn through the rail](../images/en/bodies-05-hover.png)

<!-- src: 4e642cca463c -->
With the part open, its bodies are already drawn: hovering a row marks the body in the view.
