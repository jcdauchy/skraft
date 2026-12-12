# Changelog

What changes in Skraft from one release to the next, for its users. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/).

An entry is written when a version is tagged (`/changelog` in Claude Code, from
`scripts/changelog.sh`); the release workflow publishes it as the GitHub Release's text.

## [0.0.15] - 2026-12-12

### Added
- **Slice**: cuts parts into slabs by parallel planes, at a distance, in a number of pieces or by a list of spacings; the slabs follow the part when it changes. **Reuse Parts**, on by default, makes the slabs of the same shape one part.
- **Trim**: cuts parts by a plane and keeps the side you choose; it follows the part when it changes, like Slice.
- **Panel**: lines the faces of a part with panels of a thickness, with flat joints or miters between them; panels follow curved faces and rounds, and the part when it changes. It is offered among the quick tools after a part is made.
- A part made by Slice, Trim or Panel opens its tool again from a double-click or its object menu, and **Edit the source part** reaches the part it was made from, the parts made hidden meanwhile. Made unique with **This One**, a part made stays linked to its source.
- **Print** for drawings, the cutting diagram and the parts list, through the system's print dialog; the cutting diagram and the parts list can also be written as a PDF.
- Searches find a command by its shortcut, and each workspace is a command, so it can take a shortcut of its own, shown in the workspace switcher's menu.
- Hovering a body's row in the navigator while its part is closed shows that body in the view, see-through, its edges plain where seen and dashed where hidden.
- In an open part, the body being drawn is filled as it will be: red for a machining, the part's material for a blank.
- **Prism**: a corner dropped on its neighbour merges into it, and Delete over a bent side's diamond makes it straight.

### Changed
- **Draft** is now **Taper**. Older files open as before, but a file saved by this version no longer opens in 0.0.14; shortcuts and pins set for Draft are kept.
- **Taper**: the fixed face and its pull show in magenta, and letting go of all the faces of a taper removes it.
- The navigator marks the path of the module or part you are in with a bar on the left, and leaving a level selects nothing. Esc leaves the open level at every level.
- Drawing navigator: a click enters down to the element clicked, the document row's + adds a presentation, and inactive presentations are dimmed.
- The ribbon lights the tab, or the group label, holding a running tool that is out of sight.
- Messages stay above an open dialog box.
- The **Reshape** group pins fewer tools by default, **Reorient** before **Stretch**; the others are in its menu.
- **Prism**: a corner folded back on itself has a message of its own, apart from sides crossing.

### Fixed
- Setting a shortcut with a modifier, such as Shift+D or Cmd+D, no longer stores the modifier alone.
- Drawings: lines drawn with the x-ray pen no longer show dashed here and there along the edges they lie on.

## [0.0.14] - 2026-12-09

### Added
- **Draft**: slopes the faces you pick by an angle about the plane of a fixed face, which keeps its outline; positive narrows, negative flares. An angle too steep is refused at once, and the steepest that builds is then given.
- A right click on an object in the view opens the same menu as its row in the navigator: **Hide** / **Show**, **Group**, **Ungroup**, **Erase**… A long press does it on a touch screen.
- A double-click on a round, chamfer or draft node opens a menu: edit the operation, or edit the body under it.
- With **Show Hidden Items** on, **Erase** with Shift shows a hidden part again instead of hiding it.
- **Prism**: a double-click on a side's diamond gives it the last bend set in the model.
- Material box: an arrow under the texture shows the **Grain direction** the parts take.

### Changed
- Hidden parts shown by **Show Hidden Items** are drawn faded and see-through, so that they no longer pass for shown ones.
- The ribbon's group menus are split into sections.
- Drawings: in **Rendered** and **Hybrid** views, dimensions pick only the edges and points the view shows.
- Drawings: zoomed in on a sheet, a view's lines stay thin and sharp on screen; the PDF keeps their paper widths.
- Round, chamfer and draft: a value the kernel refuses turns its field red, the reason in its tip, and the preview can no longer be validated.
- An opened round or chamfer node no longer highlights its edges.
- The **Reorient** icon reads better.

### Fixed
- Drawings: small edges behind a face are no longer drawn as dots, which made dark smudges on detailed models.
- Round, chamfer and draft no longer refuse the curved faces and edges of large bodies.
- A cylinder whose radius was changed keeps its side whole for a draft.
- Validating a refused round or chamfer no longer drops the edges picked.

## [0.0.13] - 2026-12-08

### Added
- **Flip**, in the **Manipulate** tab: turns occurrences, parts or the open part's bodies over in place, across the middle of their box, along the direction chosen.
- Drawings: dimensions on perspective and oblique views run along the model's axes and measure true lengths; a 20 mm cube in an iso view now reads 20, not 16.3.
- Drawings: **Radius** dimensions rounds and turned edges seen side on, and a new **Chamfer** dimension reads a chamfer as « 10 × 45° ».
- Drawings: a linear dimension can go from a vertex to a straight edge, or between two parallel edges.
- Drawings: a linear dimension's **Text** place and **Arrows** can be chosen; a dimension too short for them lays its arrows and text outside.
- Drawings: the paper's corners, middles and centre, its border's, and the middles of lines and boxes are points to snap on.
- **Prism**: corners are clicked as lines, then each corner's radius and each side's bend are set by grips on the placed part, or typed (40r gives a side a radius of 40). Fillets too large for their sides shrink to fit, and a corner next to a bent side can be rounded.
- **Parts list**: occurrences placed mirrored make a row of their own, marked by a mirror icon, as OpenCutList's flipped parts; a component checked **Symmetric** keeps one row.
- SketchUp import: instances hidden in SketchUp, or on a hidden tag, come in hidden and stay out of the **Parts list**.

### Changed
- **Group** (G) and **Ungroup** are one pair of commands for everything: parts make a module, bodies or sheet elements a composition. Shortcuts set on the former commands are lost.
- Assemblies are now called **Modules**, and the **Assemble** tab **Compose**. Older files open as they are.
- Drawings: an element's **X** and **Y** on a sheet place the corner of its box, and it turns about its box's middle.
- Drawings: of coincident points, the one nearest the eye is picked, so an iso view's dimensions no longer catch a hidden corner.
- Drawing tools: an edge under the cursor now wins over the guide lines of a tracked point.
- A field's « × » is always shown; on a number it puts back the default value. A value typed in the option bar is kept when you click away.
- Saving an untitled model offers the tab's name.
- Windows 10 or later is required; the installer refuses older systems.
- New version of the SolidCore kernel: more SketchUp and STEP solids import, at the cost of a slower STEP import. Files saved by this version do not open cleanly in 0.0.12 or earlier.

### Fixed
- A part's dimensions on a drawing are no longer lost when the part is rounded or chamfered afterwards.
- A round or a chamfer edited inside another one no longer loses the one above.
- SketchUp import: a solid with a hidden face is no longer left out.
- On Linux, a graphics driver without what Skraft needs no longer crashes the app: the view says which driver to install.
- **Draw In** and **Eyedropper** work in the **Lathe** tool.
- The entity info's fields no longer overflow their card with long labels.

## [0.0.12] - 2026-12-04

### Added
- **Cutting diagram**: when the stock does not hold every part, the diagram places what it can and its summary lists the **Parts not placed**, each with its **Reason**: **Larger than every format** or **Stock used up**.
- **Cutting diagram**: **Stage sorting**, as in OpenCutList, lays each stage's strips **By decreasing size** (the default) or **By decreasing density**.
- User Guide: a **Connect an AI Assistant** page, linked from the home page.

### Changed
- The **Cutting diagram** shows its sheets and bars as thumbnails beside the one chosen, drawn large at a scale shared by all of them, its parts listed under it; the **Summary** comes first, with the stock used and left and the figures. The sheets and bars come in the solver's order: offcuts first, then each format as the settings list it, the fullest first.
- The remote control's mark is always in the title bar, grey while it is off: a click opens its menu, to turn it on, copy the MCP configuration or read how to connect an AI assistant. Its settings move to the **General** tab of the **Preferences**, and the **Debug** tab goes.
- In the web version, a large cutting diagram no longer freezes the page while it is computed.

### Fixed
- In forms and boxes, Tab goes from one field to the next in reading order, **Cancel** before the main button, and outlines the list or colour it reaches; it no longer stops unseen on a field's frame or buttons, nor gets taken by the current tool.
- On a tablet, the **Parts list** scrolls up and down under a finger again, and sideways as a whole; every panel, box and list now follows the finger from the first touch, while a mouse scrolls them only with the wheel or the bar.
- An AI assistant connected to Skraft is told to turn the remote control on from its mark in the title bar, no longer from a menu that is gone.

## [0.0.11] - 2026-12-03

### Added
- Connect an AI assistant such as Claude Desktop to Skraft: the app itself serves it, and **Copy the MCP Configuration** in the remote control's menu of the title bar copies what the assistant needs. The assistant can now also manage materials and their textures, and saves files in your project folder or your Documents.
- Drop a PNG or JPEG image on the window to make it a material's texture, in the material box when it is open, else in the entity info.
- User Guide: an **Install Skraft** page, and a footer on every page leading back to skraft.app and to the source code.

### Changed
- The cutting plan is now called the **Cutting diagram** and is drawn as in OpenCutList: each part in its letter's own colour, dimensions along the origin's edges, saw cuts at their kerf width, lit when hovered; a part hovered marks its occurrence in the view. The origin and the first cuts can be highlighted.
- The **Cutting diagram** button of the **Parts list** shows the problem type's icon.

### Fixed
- **First cuts** now read **Horizontal** or **Vertical**, as the diagram draws them, instead of the ambiguous "across the width"; with a direction set, a sheet's first cuts always run that way.

## [0.0.10] - 2026-12-02

### Added
- **Cutting plan**: each sheet or profile group of the **Parts list** opens its cutting plan, as in OpenCutList: a settings box (problem type, cut, stock, kerf spacing, trim margin), then the plan sliding over the list, with the stock used, efficiency, cuts, kept offcuts and cost, each sheet or bar drawn once with its count. Sheets can also be laid out freely as **Rectangle**, without guillotine cuts.
- The **Parts list** groups parts by material and standard size (sheet thickness, profile section, solid wood thickness), with each group's mass and cost and a total.
- Materials carry their standards (thicknesses, sheet sizes, sections, lengths), allowances, prices and densities, read from OpenCutList's SketchUp files too; a material type's values can be kept as **Presets**.
- A material, part or assembly is edited in a box of its own, on a draft that **OK** applies in one step: a material with its standards and prices, a part with a turnable 3D view, its material, finish, source, description and link. It opens from the entity info, the library, its card, or a pencil in the **Parts list**.
- **Zoom Selection** (View menu and the navigator's right-click menu) frames the selection, while **Zoom Extents** still frames everything.
- A new orbit pivot, **The center of the selection, else the point aimed at**.
- Drawings: a view can have a **Transparent background**, showing what lies under it on the sheet and in the PDF.
- Drawings: the dimensions' text height, a default for the drawing and one per dimension, at ISO sizes.
- Boxes that ask settings before an action, such as **Export**, remember the last choices and keep named **Presets**.

### Changed
- Files saved by 0.0.9 open as they are; from now on, a file format change during the test builds converts older files rather than breaking them.
- With the 3D selection, the **Parts list** shows only the selected parts, as in OpenCutList; clicking a row opens its part's box, hovering it marks its parts in the view. A part marked bought now counts among the bought items.
- Every tool shows the arrow pointer with its icon as a badge, so the point aimed at is no longer hidden; the crosshair is gone.
- With nothing selected, orbiting turns about the body, part or assembly open for editing, not the whole model.
- Drawings: a linear dimension's line snaps on its neighbours and the grid; the first point stays shown while picking the second; an arc's radius is drawn as a leader from its text; an angle's arrows lie along their chord.
- Settings boxes have one look, their forms laid out in columns.

## [0.0.9] - 2026-11-30

### Added
- **User Guide** (File menu): a guide to every tool and command, in French and English, opens in the browser, online with the web version.
- **Export** writes STL and 3MF files for 3D printing; a 3MF file keeps each part as an object of its own, in its colour.
- **Prism**: drag from the last corner to draw an arc tangent to the last side; releasing places its end.
- **Prism** draws an endless guide from the last corner towards the cursor, in the colour of the axis it follows, and infers on the corners already placed.
- **Reorient**: in **Origin** and **Adapt**, hold Shift over a part or a face to keep it, then place the origin, or take an edge, anywhere.
- **Rotate** marks the point the reference was taken at and where it lands as it turns.

### Changed
- The **Box** tool is now called **Cuboid**. A shortcut you set on it, and its saved options, are lost once.
- Inference markers new look: a disc on points, a square on curves, an × where two cross, outlined in white; the origin is a plain orange disc, and the drawing workspace marks its snaps the same way.
- The drawing tools' preview is dashed where faces hide it, so you see where a shape goes into or behind a part.
- Windows such as the preferences open centred on the screen each time.
- Recent files on the start page that no longer exist are greyed out, with an × to forget them.
- Copies of one part used as a tool in a boolean share one body in the result, and change together until made unique.

### Fixed
- Dimensions on a part made of several bodies stay attached to its corners when it is resized (dimensions made before still don't).
- In first-angle projection, top and bottom views are no longer turned 180°.
- A guide started on an axis, a face or an edge is inferred crossing it where it starts.

## [0.0.8] - 2026-11-28

### Added
- **Export** (File menu, ⌘E): write the whole model or the selection as a STEP file, exact, or as a SketchUp file (release 2017 or 2026), with its materials, textures and units, curved faces smoothed.
- **Capture**: frame the view and save it as a PNG or JPEG image, at the ratio, size and background you choose; the image is drawn again at its size, not copied from the screen.
- Inferences find where the edges and faces of the solids cross each other, marked with an ×, and these crossings can be tracked like a vertex.
- The navigator lists assemblies before parts and groups before bodies; a button next to its search sorts each kind by name, in natural order (2 before 10). The parts list sorts names the same way.
- On a touch screen, a finger scrolls the lists of the panels; a long press then a move picks a row up to drag it.

### Changed
- Parts, free bodies, profiles, assemblies and groups have icons of their own, easier to tell apart in the navigator.
- The update prompt is a modal box like the save prompt, with its release notes formatted.
- Blank sheets are A4 landscape, as is the bundled template, and a new sheet takes the paper of the last one made.
- The gesture modifiers in the preferences are shown as key caps; the preferences icon is a gear.
- The view bar goes to the view's edge when the cards of its column end above it.

### Fixed
- **Measure** draws a guide parallel to a chamfer's edges.
- Library thumbnails are redrawn when the colour palette changes.
- A file that could not be written, such as a drawing's PDF, no longer says the materials could not be exported.
- In the web version on iPhone and iPad, **Import** no longer greys out STEP files.
- The web version tells Chrome users how to turn WebGPU back on when Chrome turned it off for their graphics card.

## [0.0.7] - 2026-11-27

### Added
- **Stretch** goes through arcs, rounds, holes and slanted faces: what crosses the cutter is scaled along the axis, so a circle becomes an ellipse and a hole goes oval. The default cutter keeps clear of holes, so a hole goes oval only where you put the cutter yourself.
- The navigator shows a part's material and finish side by side, then a mark for faces painted with a covering or a finish of their own, named in its tooltip.
- The finish of a library part can be changed in the entity info, even when the part is not placed in the model.
- A fillet takes the last radius typed by a double-click or with Shift, from one part to the next.
- The navigator selects as your system's lists do: a click selects a row alone, ⌘-click (Ctrl-click on Windows and Linux) adds or removes it, Shift-click selects the rows in between, and the arrow keys move the selection (Shift extends it) and fold or unfold rows. In the 3D view, Shift still adds or removes.

### Changed
- Colorations are now called **Finishes** and schemes **Sequences**.
- A tool's refusal shows as an error toast near where you work, instead of in the status bar. Warnings and errors go away after 10 seconds, unless they wait for a choice.
- A tall box keeps the rectangle you drew as its profile, as a tall prism or cylinder does.
- A body's sign in the navigator goes − → + → ∩ on each click, in the order of the drawing tools' option bar.
- Files made with an earlier version lose the finishes of their parts and faces, and no longer open when they hold a sequence.

### Fixed
- **Stretch** no longer refuses a cutter beside a concave arc, a round whose surface comes out of a boolean, or some edges lengthened along their curve.
- **Stretch** no longer halves a board stretched back across an arc it had already scaled, and stretches through a chamfer.
- **Stretch** refuses a handle between two cutters that would move nothing, instead of doing nothing silently.
- **Stretch** refuses a compression that would run a part's matter through itself, such as a hole near an end compressed past it, instead of making a broken part.
- A value typed with too many nested parentheses is refused instead of closing the app.
- The web version says plainly when the browser offers no graphics card to WebGPU (some Android phones), and stops its loading bar and the kernel's download.

## [0.0.6] - 2026-11-26

### Added
- Materials come in three families, each a tab of the **Materials** panel: **Materials** say what a part is made of (Generic, Solid Wood, Sheet, Profile), **Coverings** what a face is covered with (Generic, Veneer, Edge Banding), and **Colorations** colour a part or a face over them. A coloration is a **Coat**, covering or tinting at an intensity, or a **Scheme** that lays several coats in order.
- A component says whether it is **Made**, **Bought** or **Existing** (**Source** in the entity info): a bought one is a single row of the parts list (a drawer slide), an existing one has no row (a wall, a fridge).
- SketchUp import lays an instance's paint on its part as a material and a face's paint as a coloration, in the family and type given by OpenCutList when the material has one. STEP import reads the products marked as bought and their material designation.
- A colour box of its own: a hex code field, favourite colours kept from one session to the next, and copy and paste of a colour with a right click or ⌘C / ⌘V over it.
- A texture is turned by quarter turns with a ↻ button on its image, and shows turned as on the parts.
- The material of a library part can be changed in the entity info, even when the part is not placed in the model.
- A window too small for the app shows a message instead, asking to turn the device on a touch screen.
- The web version says on its loading screen why it cannot run when the browser has no WebGPU.

### Changed
- A part's material belongs to the part, not to one of its copies: painting an assembly paints every part under it, and painting only one copy makes it a part of its own.
- A material has a colour or a texture, not both: picking an image gives it the image's mean colour, editable again once the image is removed. Colorations have a colour only.
- The **Shortcuts** tab of the preferences is redesigned: a search line, the commands under their menu, a click on a row to type its new shortcut, ↺ to put the default back, and a warning on shortcuts used twice.
- The entity info lists a part's or assembly's rows first, then those of the selected occurrence; it no longer shows how many times a part or a material is used.
- The preferences and other app windows grow to fit their content.
- In Safari on iPhone and iPad, the browser's bars take the app's colours with less height lost; other browsers lose none.
- Files made with an earlier version no longer open when faces are painted, when a drawing places a composition, or when a view shows chosen occurrences. Materials painted on occurrences and textures of colorations are dropped from older files.

## [0.0.5] - 2026-11-25

### Added
- Skraft works (better) on touch screens, in the web version: on a phone to look at a model (a compact layout, the parts list and drawing board scrolled and pinched with the fingers), on a tablet to model. One finger turns the view, two slide and zoom; a long press is the right click or a selection rectangle; values are typed on the app's own keypad, and a button under the finger steps an operation back.
- The start page shows the recent files as cards with a picture of their model, saved with the file, and a large **New** button.
- On macOS, Quick Look shows a picture of a `.skraft` file, and Skraft's documents get icons of their own.
- **Interface zoom** in the **Interface** tab of the preferences; the zoom shows at the centre of the window when it changes.
- The web version can be added to a phone's home screen, with its icon, and shows its version while it loads.

### Changed
- The Windows installer and the macOS disk image have a look of their own.
- The **Journal** filters its events by two lists, what happened and who did it.
- The interface zoom set before this version is not kept: Skraft starts again at 100 %.

### Fixed
- **Select** no longer leaves a part lit when the cursor leaves the 3D view.

## [0.0.4] - 2026-11-24

### Added
- **Imprint** is pointed: pick the parts to go through, then the parts that imprint them, as with **Subtract**, several at once. Copies of a part placed alike come along, so a frame of one rail placed four times is linked in two clicks, and a part may imprint its own copies.
- The solid tools and **Imprint** mark each part picked by its role, with an A or B badge at the point clicked: what receives the change is drawn selected, what makes it see-through as the body it becomes.
- The middle of two tracked points is shown as a violet dot, to snap on.

### Changed
- **Imprint** is much faster on dowels and straight or filleted tenons: milliseconds instead of seconds.
- **Imprint**: the clearances are named by opening and depth, with no extra depth by default, and the confirmation is laid out around a figure.
- Linked bodies are drawn with dashed edges and marked in the navigator. Moving, turning, copying or rounding one is refused with a tip naming its source, and a double-click on it selects that source.
- **Move** and **Rotate** keep the selection once done, so a part can be moved or turned in several goes; Esc lets it go.
- Hovering tints the faces only, and a selection rectangle shows the selection it will leave as it is drawn, Shift included.
- **Check for updates** moved from the **File** menu to a button in the About window.

### Fixed
- **Put Back** places copies that enter each other in a chain, which closes a frame round a rail moved in its plane.
- Stretching mirrored or taller parts, or only one copy of a part, keeps their mortises and grooves following their sources.
- The navigator tells for each copy whether it imprints, and hiding a part drops it from the selection.
- Right after a copy, typing x5 in the measurements box sets the count.

## [0.0.3] - 2026-11-24

### Added
- **Imprint**: a part that enters other parts cuts its whole shape into them, with a clearance all around and an extra depth. The machining follows the part when it moves or changes; a part moved off its machining is flagged, with **Put Back** or **Separate** to settle it, and two parts overlapping inside the same part are told.
- **Reorient**: change a part's axes (swap length and width, swap front and back, adapt to a face and an edge, move the origin) without moving it. The parts list reads length, width and thickness along these axes, and a texture's grain runs along the length.
- Drawing: a view can show its subject in perspective, and a view can be framed on a detail of its subject (turned, zoomed and slid right on the sheet, with **Frame View**).
- Drawing: a dialog chooses what a view shows, when it is added and later on.
- Skraft tells you in the title bar when a new version is out and opens its download page.
- A file reopens with the view it was saved with: the 3D camera and the drawing's active sheet.

### Changed
- Files holding a drawing view in perspective, made with an earlier version, no longer open.
- New boxes and prisms are born oriented: length along their longest side, thickness across their largest faces.
- **Library**: the components and the compositions are shown in one card, which lists what the workspace uses.
- **Materials**: the card is a catalog of tiles or rows, a material is edited in the entity info, and unused materials can be purged. Choosing a material no longer changes the tool.
- Drawing: the active sheet's presentation is outlined on the board.
- **Move** no longer has rotation grips: turning a part is the job of **Rotate**.
- **Rotate**: a dotted line joins a radius to the point aimed at off the plane, and only the last point tracked stays shown.
- Opening a textured file no longer freezes the window: each material shows its colour until its texture is loaded.

### Fixed
- **Make Unique** and **Explode** now work on parts and assemblies picked under the Parts scope.
- Rounds and chamfers: letting go of the last edge removes the round, and a size typed before the edges load is applied.
- Drawing: a view is redrawn when the model, a material or a texture it shows changes, and a PDF waits for the textures before being written.
- Links in the app (About Skraft, updates) now open in the browser on the desktop.
- Zoomed in close, faces behind the eye no longer sweep across the view; edges no longer thin out where they meet a face, and the axes always show over the edges they lie on.

## [0.0.2] - 2026-11-22

### Added
- **About Skraft**: a window with the version, the credits, the licenses and a link to the source code, in the **File** menu, the command palette and the macOS app menu.
- Drop a file on the window to open it (Skraft files, materials, templates) or import it (STEP, SketchUp).
- Browser version: a loading screen with progress, and the document's name in the tab.

### Changed
- **Parts list**: the column headers show the unit, and the columns widen to fit the decimals.
- **Navigator**: the right-click menu is reordered, and a row stays highlighted while its menu is open.
- Light themes: hovering no longer looks like a selection.

### Fixed
- Deleting the only solid inside a round or chamfer no longer crashes the app: it stays, empty, and shows an error.
- **Show the unit** now applies to the dimensions of drawings.
- Browser version: importing a SketchUp file no longer crashes the app.
- Safari: the mouse wheel zooms instead of orbiting.
- Preferences: the units example shows 5 or 6 decimals when they are chosen.

## [0.0.1] - 2026-11-22

First test version of Skraft, a simple and intuitive 3D modeller built on real solids, thanks
to the SolidCore kernel. Everything you draw is a part with its own material, gathered into
assemblies, its copies all changing together. It runs on macOS (Apple silicon and Intel),
Windows and Linux.

The file format is not final yet: files saved with this version may not open in a later test
version, so don't keep important work only in Skraft.
