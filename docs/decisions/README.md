# Decision records

Why Skraft is built the way it is: one record per structuring decision — its context, the
decision, the alternatives weighed and its consequences. A record is not rewritten: a later
decision supersedes it. The design pages ([../README.md](../README.md)) describe the present
state and link the records behind it.

| # | Decision | Status |
|---|---|---|
| 0001 | [The kernel runs off the UI thread, as stateless jobs](0001-asynchronous-kernel.md) | accepted (2026-11-09) |
| 0002 | [One inference engine, on the exact B-rep](0002-central-inference-engine.md) | accepted (2026-11-09) |
| 0003 | [Two levels of settings: the document's, the user's](0003-document-settings-and-user-preferences.md) | accepted (2026-11-09; the view's background out of the document 2026-11-13) |
| 0004 | [Render a part's final B-rep as one instanced mesh](0004-part-mesh-as-instanced-rendering-unit.md) | accepted (2026-11-09) |
| 0005 | [Every object is an occurrence of a part or an assembly](0005-parts-assemblies-occurrences.md) | accepted (2026-11-10; the material on the definition since 0057) |
| 0006 | [A title bar instead of a menu strip; native menus hold File only](0006-title-bar-instead-of-menus.md) | accepted (2026-11-10; File-only menus 2026-11-13; view commands out 2026-11-17) |
| 0007 | [Procedural parts: a parametric blank and machinings anchored on it](0007-procedural-parts.md) | proposed (discussed on 2026-11-11, set aside: nothing decided nor built) |
| 0008 | [The Stretch tool is OpenCutList's Smart Reshape stretch](0008-stretch-after-ocl-smart-reshape.md) | accepted (2026-11-11) |
| 0009 | [Stretch rewrites the B-rep record, on the recipe](0009-stretch-rewrites-brep-record.md) | accepted (2026-11-11) |
| 0010 | [File format version 1 until the first release](0010-file-format-v1-until-release.md) | accepted (2026-11-12; amended by 0065: revisions converted until 0.1.0) |
| 0011 | [Per-occurrence costs: one GPU instance, lookups through indexes](0011-per-occurrence-costs-instances-and-indexes.md) | accepted (2026-11-12) |
| 0012 | [Import SketchUp models through a JSON export of their structure](0012-sketchup-import-through-json-export.md) | superseded by 0043 (2026-11-20) |
| 0013 | [Cutters and locks as a typed Behavior on the component](0013-stretch-behavior-on-component.md) | accepted (2026-11-12) |
| 0014 | [Each open document holds its whole state; one kernel service and one renderer are shared](0014-documents-own-their-state.md) | accepted (2026-11-13) |
| 0015 | [A ribbon with workspaces holds the tools, as data with pins](0015-ribbon-with-workspaces.md) | accepted (2026-11-13; amended by 0047) |
| 0016 | [The sketch lives in the part: a profile is kept by the body it makes](0016-sketch-lives-in-the-part.md) | accepted (2026-11-13) |
| 0017 | [Copy and paste through document fragments and an in-app clipboard with a token](0017-copy-paste-fragments-and-app-clipboard.md) | accepted (2026-11-14) |
| 0018 | [A part is positive and negative bodies](0018-part-bodies.md) | accepted (2026-11-14) |
| 0019 | [Profile edits keep the shape by sides and stored radii, without a solver](0019-profile-edits-keep-shape-without-solver.md) | accepted (2026-11-14) |
| 0020 | [One control protocol, several transports](0020-control-protocol-one-method-set.md) | accepted (2026-11-15) |
| 0021 | [Copies as a list of placements computed by the tool](0021-copies-as-placement-lists.md) | accepted (2026-11-15) |
| 0022 | [Quick tools hand back through a one-level return slot](0022-quick-tool-return-slot.md) | superseded by 0036 (2026-11-19) |
| 0023 | [A turned body is a half profile turned a whole turn about the body's Z](0023-turned-body-half-profile-about-body-z.md) | accepted (2026-11-15) |
| 0024 | [Body definitions may be groups: a CSG tree without history](0024-body-groups.md) | accepted (2026-11-16) |
| 0025 | [A part may be empty](0025-empty-parts.md) | accepted (2026-11-16) |
| 0026 | [Navigation styles: presets of other programs, each gesture editable](0026-navigation-styles-presets.md) | accepted (2026-11-16) |
| 0027 | [Parts paste into an open part as bodies, bodies out of one as a new part](0027-paste-across-the-part-boundary.md) | accepted (2026-11-16) |
| 0028 | [One immediate drawer for everything drawn over the model](0028-one-immediate-drawer-for-overlays.md) | accepted (2026-11-17) |
| 0029 | [Selection scope « Parts »: a second selection, as paths](0029-selection-scope-parts-as-paths.md) | accepted (2026-11-17) |
| 0030 | [Automatic names are stored, numbered from #1](0030-stored-automatic-names.md) | accepted (2026-11-17) |
| 0031 | [Tools pick first, as OpenCutList's](0031-tools-select-first.md) | accepted (2026-11-17) |
| 0032 | [Dashes laid on the segment, in model units, the guides' on screen](0032-dashes-laid-on-the-segment.md) | accepted (2026-11-18) |
| 0033 | [The undo history is capped by memory](0033-history-memory-cap.md) | accepted (2026-11-18) |
| 0034 | [Section caps: colour from the back faces, extent from a stencil](0034-section-caps-from-back-faces-and-stencil.md) | accepted (2026-11-18) |
| 0035 | [Custom cursors through a winit fork](0035-custom-cursors-winit-fork.md) | accepted (2026-11-18) |
| 0036 | [A tool stack: a tool over another suspends it, as it is](0036-tool-stack.md) | accepted (2026-11-19) |
| 0037 | [Solid tools take sets of targets and tools, as OpenCutList's](0037-solid-tools-sets-of-parts.md) | accepted (2026-11-19) |
| 0038 | [The document's components in a card of their own, placed at the cursor by their origin](0038-components-library-card.md) | accepted (2026-11-19) |
| 0039 | [The .skraft file is a ZIP of JSON entries](0039-file-format-zip-of-json-entries.md) | accepted (2026-11-19) |
| 0040 | [Typed properties, their schema optional](0040-typed-properties-schema-optional.md) | accepted (2026-11-19) |
| 0041 | [Textures by box projection, materials alone in a .skraftmat](0041-textures-and-materials-files.md) | accepted (2026-11-19) |
| 0042 | [Body nodes: an operation applied to the children, the part's tree as its history](0042-body-nodes-operators.md) | accepted (2026-11-19; steps 1-2 built) |
| 0043 | [Read SketchUp files directly with skpwright, in the kernel](0043-sketchup-files-read-with-skpwright.md) | accepted (2026-11-20) |
| 0044 | [Bodies and occurrences moved in the tree: the navigator's drag and « Sortir du groupe »](0044-moving-bodies-in-the-tree.md) | accepted (2026-11-20; built) |
| 0045 | [The intersection, a third sign of bodies](0045-intersection-a-third-sign.md) | accepted (2026-11-20; built) |
| 0046 | [Faces pushed back by their slope, in their shader](0046-faces-pushed-back-in-their-shader.md) | accepted (2026-11-20; built) |
| 0047 | [A workspace shapes the editor: its ribbon, panels, stage, look and commands; the document's](0047-workspaces-shape-the-editor.md) | accepted (2026-11-20) |
| 0048 | [Drawing: free sheets in the document, for the workshop and for clients](0048-drawing-sheets-in-the-document.md) | accepted (2026-11-20; layers and templates replaced by 0049) |
| 0049 | [Drawing: a tree of presentations, sheets and definitions, no layers](0049-drawing-a-tree-of-presentations-and-definitions.md) | accepted (2026-11-21; built) |
| 0050 | [Drawing: every sheet on one board, one of them active](0050-drawing-every-sheet-on-one-board.md) | accepted (2026-11-21; built) |
| 0051 | [Drawing: a view's content and point of view chosen from the sheet](0051-drawing-views-chosen-and-framed-on-the-sheet.md) | accepted (2026-11-23; built; perspective dimensioned since 0075) |
| 0052 | [Drawing: a view frames what it shows](0052-drawing-a-view-frames-what-it-shows.md) | accepted (2026-11-23; built) |
| 0053 | [The desktop app detects new versions but does not install them](0053-update-check-without-self-install.md) | accepted (2026-11-23; built) |
| 0054 | [Changing a component's axes: one operation, dimensions read on the axes](0054-changing-a-components-axes.md) | accepted (2026-11-23; « Retourner » dropped as designed, 2026-11-24) |
| 0055 | [Linked bodies: a part imprints its final solid in the parts it enters](0055-linked-bodies-through-imprints.md) | accepted (2026-11-23; steps 1 to 4 built) |
| 0056 | [Touch screens: a phone looks at a model, a tablet models](0056-touch-screens-phone-views-tablet-models.md) | accepted (2026-11-25; step 1 built) |
| 0057 | [Materials, coverings, finishes: three families, on the part's definition](0057-materials-on-the-definition-typed-sources.md) | accepted (2026-11-26; step 1 built) |
| 0058 | [Stretch: what crosses a cutter curved is scaled along the axis](0058-stretch-scales-curves-across-a-cutter.md) | accepted (2026-11-27; prototype) |
| 0059 | [Exporters: STEP exact, by the kernel; SketchUp later, as meshes](0059-exporters-step-exact-skp-meshed.md) | accepted (2026-11-28; STEP, SketchUp built; STL, 3MF 2026-11-30) |
| 0060 | [Capture: a frame over the view, rendered off screen](0060-capture-a-frame-over-the-view-rendered-off-screen.md) | accepted (2026-11-28; built) |
| 0061 | [Intersections of the scene inferred: edge × edge, edge × face, line × face](0061-intersections-of-the-scene-inferred.md) | accepted (2026-11-28; built) |
| 0062 | [Cutting plans: our own solver in Rust, measured against PackingSolver](0062-cutting-plans-our-own-solver-measured-against-packingsolver.md) | accepted (2026-12-02, as skraft-packing's 0001); proposed 2026-11-30; moved there, no longer updated here |
| 0063 | [Cutting plans: a cut tree, stages, stock at a cost, offcuts kept](0063-cutting-plans-workshop-criteria.md) | accepted (2026-11-30; built: cut tree, trims, stages, stock at a cost, offcuts kept; amended 2026-12-01); moved to skraft-packing as its 0002, no longer updated here |
| 0064 | [Material standards, typed by family and type; the parts list grouped by them](0064-material-standards-and-parts-list-groups.md) | accepted (2026-11-30; steps 1, 2 built) |
| 0065 | [Format revisions during the test builds, their steps dropped at 0.1.0](0065-format-revisions-during-test-builds.md) | accepted (2026-11-30; counter built, no step yet) |
| 0066 | [Cutting plans in the app: a group's plan beside the parts list](0066-cutting-plans-in-the-parts-list.md) | proposed (2026-12-01; steps 1 to 3 built) |
| 0067 | [Presets and action boxes: an action's settings asked before it runs, kept by name](0067-presets-and-action-boxes.md) | proposed (2026-12-01; steps 1 to 4 built) |
| 0068 | [A card's face slides over another, its title bar included](0068-card-faces-slide.md) | accepted (2026-12-02; built for the parts list's plan) |
| 0069 | [A material and a part are edited in a box of their own, opened from anywhere](0069-resource-editors-in-modal-boxes.md) | proposed (2026-12-02; step 1 built) |
| 0070 | [The MCP server ships in the app's binary, as `skraft --mcp`](0070-mcp-server-in-the-app-binary.md) | accepted (2026-12-03) |
| 0071 | [The web computes the cutting diagrams in a web worker of their own](0071-cutting-diagrams-in-a-web-worker-of-their-own.md) | accepted (2026-12-03; built) |
| 0072 | [A cutting diagram shows its bins as thumbnails beside the one chosen](0072-cutting-diagram-thumbnails-and-one-bin-shown.md) | accepted (2026-12-03; built; amended 2026-12-03: the parts not placed shown) |
| 0073 | [One action « Grouper », what it makes named by what it holds](0073-group-and-compositions.md) | accepted (2026-12-04; built) |
| 0074 | [What gathers parts is a « Module »](0074-modules.md) | accepted (2026-12-07; built) |
| 0075 | [A perspective view is dimensioned along its subject's axes](0075-dimensions-on-perspective-views.md) | accepted (2026-12-07; built) |
| 0076 | [A profile is drawn and edited as corners with radii](0076-profiles-as-corners-with-radii.md) | accepted (2026-12-07; built) |
| 0077 | [A draft is an action tool making a body node](0077-drafts-as-a-body-node.md) | accepted (2026-12-08; built) |
| 0078 | [Generators: parts made from a source, kept with their parameters](0078-generators-parts-made-from-a-source.md) | accepted (2026-12-09; built) |
| 0079 | [A panel's edges along a circular arc are exact](0079-paneling-exact-curved-edges.md) | accepted (2026-12-10) |
| 0080 | [Printing goes through a PDF, drawn on one canvas with the screen](0080-printing-through-pdf-one-canvas.md) | accepted (2026-12-11; built) |
| 0081 | [The parts list is sorted by a strategy kept with the file](0081-parts-list-sort-strategy.md) | accepted (2026-12-13; built) |
| 0082 | [The parts list is filtered by a search, its letters the whole model's](0082-parts-list-filter.md) | accepted (2026-12-13; built) |
