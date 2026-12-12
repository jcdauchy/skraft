<!-- src: 19f034c3adf9 -->
# Editing a profile

<!-- src: 957f900f77c2 -->
A part made with the [Prism](prism.md), the [Cuboid](cuboid.md), the [Cylinder](cylinder.md)
or the [Lathe](turn.md) keeps its outline: its profile. It is edited afterwards with the
“Profile” tool: move a corner or a side, round a corner, bend a side. The part follows.

<!-- src: abdf7012e590 -->
Where: open the part with a double-click, then its solid with another double-click. Or click
“Profile” on the solid's row, in the “Navigator”.

<!-- src: c1c2736dcbb4 -->
## Step by step

<!-- src: 2b64e3fe76e8 -->
Here, a shelf 400 by 150, 18 thick, seen from above.

<!-- src: 4f12aecd4fd0 -->
1. Double-click the shelf to open it, then double-click again to open its profile. The outline
   shows with its grips: a square at each corner; under the pointer, a diamond in the middle of
   the side hovered.

<!-- src: c0e63147c690 -->
   ![The shelf's profile, the top side under the pointer](../images/en/profile-01-grips.png)

<!-- src: ace511758b3d -->
2. Click the top side's diamond, then type the height of its bulge: `30`, then Enter. The side
   bends outwards.
3. Bring the pointer near the top right corner: a small round grip shows just inside it. Click
   it, then type the radius: `40`, then Enter. The fillet stays tangent to the right side as to
   the bent side.

<!-- src: b3740c6f5274 -->
   ![The bent side and the rounded corner](../images/en/profile-02-edited.png)

<!-- src: 8e9d6b281d9a -->
4. Escape, or a click off the part, closes the profile.

<!-- src: 4503c1e68ad2 -->
Each grip has a single gesture. It is taken by a click and dropped by another, or dragged;
Escape cancels the gesture under way. Each gesture is then undone in one go.

<!-- src: c4b988f3d2ae -->
- **A corner** (square) moves alone: its two sides pivot to follow it. With Shift held, its two
  sides keep their direction and move with it: a rectangle stays a rectangle. The pointer says
  so: “Sides kept”.
  Dropped on a neighbouring corner, it merges with it: the pointer snaps to it and shows
  “Merge the corners”. On the click, the corner moved goes away with the side that joined them;
  the neighbour stays in its place and keeps its fillet.
- **A side**, taken anywhere along it, moves parallel to itself; its neighbours get longer or
  shorter. A bent side keeps its bulge.
- **The diamond** in the middle of a side sets its bulge: the side goes through the pointer.
  Brought back onto the side, it straightens it; it also snaps to the half circle. Its measure
  shows dashed: the chord and the bulge, or the radius from the arc's centre. The copy key,
  short press, goes from one to the other. A double click on the diamond takes the last bulge
  given again, in the measure shown (the bulge, or the radius) and on the same side.
- **The round** inside a corner sets its fillet. Brought back onto the corner, it makes it
  sharp.
- **A double-click on a straight side** adds a corner there.
- **Delete** on a corner removes it; on a round, makes the corner sharp; on a diamond,
  straightens the side.

<!-- src: 3de366bf9818 -->
The roundings stay tangent whatever is pulled: a fillet is a radius carried by its corner, not
an arc laid once and for all. An S curve, an ogee, is a zigzag of rounded corners: pulling one
of its corners keeps it smooth.

<!-- src: 8638e33fd08a -->
## Typing dimensions

<!-- src: dedc06b25497 -->
Values are written in the “Measurements” while a grip is held, and Enter applies them ([Typing
values](values.md)).

<!-- src: 755c437e3fbc -->
- **A corner or a side** (“Distance”): the distance moved, in the mouse's direction; for a
  corner, also a point, `[300;0;0]` or `<0;20;0>`.
- **A bent side** (“Bulge”): the height of its bulge, `30`, outwards for a straight side
  (negative: the other way); or its radius followed by `r`, `250r`. Measured by its radius
  (“Radius”, after a short press on the copy key): the radius alone, `250`. This choice stays
  for the next diamonds.
- **A fillet** (“Fillet”): its radius, `40`.
- **A disc** (“Radius”): a cylinder's profile has a single grip, its radius.

<!-- src: 033ee144f2c9 -->
## The keys

<!-- src: a48435575e3a -->
On Mac, the copy key is Option; elsewhere, Ctrl.

<!-- src: d48b0524935a -->
| Grip | Key | Effect |
|---|---|---|
| Corner | Shift held | Keep its sides' direction |
| Corner | → ← ↑ | Lock the move on the red, green or blue axis |
| Corner | Delete | Remove the corner |
| Corner | dropped on a neighbour | Merge the two corners |
| Straight side | double click | Add a corner |
| Diamond | Option, short press | Measure and type the bulge or the radius |
| Diamond | double click | Take the last bulge again |
| Diamond | Delete | Straighten the side |
| Round | Shift held, double click | Take the last fillet radius again |
| Round | Delete | Make the corner sharp |
| All | Escape | Cancel the gesture under way; with none, close the profile |

<!-- src: af1b7967e28a -->
## Good to know

<!-- src: e1d74b3147dc -->
- A fillet too large for its sides is reduced, and its round then shows in another colour; the
  radius asked is kept and comes back when there is room again.
- Two fillets sharing a side too short are reduced together, until they meet without a break.
- A turned part's profile is edited the same way. A corner or a side stops on the axis without
  crossing it, and a corner lying on the axis slides along it.
- The thickness is not set here: it is stretched with [Stretch](stretch.md).
- “The outline would cross itself, or have no area: not applied”. So does a corner dropped on
  another corner that is not its neighbour.
- “At least three corners are needed, or a bent side: not applied”: when removing or merging a
  corner of a triangle, for example.
- “A corner would have no angle, its arc tangent to the side next to it: not applied”: the bulge
  reaches its limit, that of a half circle on the side (half the side) when its neighbours are
  square to it. Just below, it goes through.
- “This corner cannot be rounded: its sides already run on there without an angle”.
- “Radius too small for this side: at least 200”: a radius typed with `r` must be at least half
  the side.

<!-- src: 77c43a270dc4 -->
## See also

<!-- src: 4a548cd7926f -->
- [Prism](prism.md): draw an outline, round and bend it while drawing.
- [Lathe](turn.md): a half profile turned about an axis.
- [Stretch](stretch.md): change the thickness.
