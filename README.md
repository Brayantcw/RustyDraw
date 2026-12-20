<p align="center">
  <img src="assets/icon.svg" alt="RustyDraw app icon" width="160">
</p>

<h1 align="center">RustyDraw</h1>

A lightweight, native macOS diagramming app written in Rust, in the spirit of Excalidraw but
built for software, AI and cloud architecture diagrams. It has architecture components
(services, databases, queues, LLMs, agents, vector stores, VPCs and clusters), elbow arrows
that route around shapes, the official AWS, Azure, Google Cloud and Kubernetes icon sets, and a
presentation mode with a laser pointer and a pen.

![Editing the AWS serverless web application example with the AWS icon library open](docs/screenshots/library.png)

## Screenshots

Every built-in shape and component can be restyled: stroke and fill colors, line style,
corners, opacity and arrowheads.

![The style panel for a selected component in the RAG example](docs/screenshots/styling.png)

Presentation mode goes full screen and hides the editor. Point with the laser, circle things
with the pen, or mark them with the highlighter.

![Presenting the Azure baseline web app with pen and highlighter ink](docs/screenshots/present.png)

## Installing

RustyDraw is built from source. There is no signed binary release yet.

### Requirements

- macOS on Apple Silicon or Intel (developed and tested on macOS 26)
- Xcode Command Line Tools: `xcode-select --install`
- Rust 1.88 or later, installed with [rustup](https://rustup.rs):

      curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

  or with Homebrew: `brew install rustup && rustup-init`

### Build and install the app

    git clone https://github.com/Brayantcw/RustyDraw.git
    cd RustyDraw
    ./scripts/bundle.sh                      # release build -> target/RustyDraw.app
    cp -R target/RustyDraw.app /Applications/

Then open RustyDraw from Launchpad, Spotlight or the Applications folder. Because you built the
app on your own Mac it is not quarantined, so Gatekeeper will not block it. If you copy the
`.app` to another Mac, right-click it and choose Open the first time.

To update, pull and run the bundle script again:

    git pull
    ./scripts/bundle.sh && cp -R target/RustyDraw.app /Applications/

### Run without installing

    cargo run --release

### Cloud icon packs

The vendor icon sets are not part of this repository: their licenses allow using them in
diagrams but not redistributing them. Open the Library (`L`), pick the AWS, Azure, Google Cloud
or Kubernetes tab and press Download. The app fetches the official pack from the vendor and
stores it in `~/Library/Application Support/RustyDraw/packs`. Everything else works without
them; the examples fall back to built-in shapes.

## Using it

**Toolbar** (top): Hand `H`/Space, Select `V`/`1`, Rectangle `R`/`2`, Diamond `D`/`3`,
Ellipse `O`/`4`, Arrow `A`/`5`, Text `T`/`6`. The lock (`Q`) keeps the tool after drawing.

**Selecting**: click; Shift-click to add/remove; drag on empty canvas for a selection box; ⌘A all.
Drag to move (groups carry what is inside them), arrow keys nudge (Shift ×10).

**Style panel** (left, when something is selected): stroke and background colors (presets, or
the color wheel for any color, with a hex field), stroke width, solid / dashed / dotted lines,
sharp or round corners for boxes, opacity, arrowheads at either end (none / arrow / dot),
arrow type (straight / elbow), font size, align & distribute, layer order,
duplicate / copy as PNG / delete, label. New shapes and arrows take the last style you picked.
Built-in components (services, databases, VPC / region / cluster groups…) are styled the same
way; their stroke color also tints the badge, and *Default look* restores their original style.
Imported icons keep their own artwork.

**Arrows**: drag from shape to shape; they stay attached. Elbow arrows use right angles, route
around other shapes and avoid running on top of each other. Select an arrow and drag its end
handles to reattach it.

**Library** (`L`): tabs for *All*, *Basic* (built-in services, databases, queues, LLM, agents,
vector DBs, VPC/region/cluster groups), *AWS*, *Azure*, *Google Cloud*, *Kubernetes* and any folder you import.
Search with ⌘K or `/` (Esc clears). **Click an item to add it**: it goes right of the selected
shape, or in a free spot in view, and becomes selected, so clicking several builds a row. You can
still drag items onto the canvas.

**Cloud icon packs**: open the AWS, Azure, Google Cloud or Kubernetes tab and press *Download*: the official
pack is fetched from the vendor, unpacked into `~/Library/Application Support/RustyDraw/packs`
and grouped by the vendor's categories (largest size, SVG preferred, dark variants skipped).
*Remove pack* deletes it. *+ Folder* imports any other icon folder. The packs are not bundled
with the app: their licenses allow use in diagrams, not redistribution. Icons used in a diagram
are embedded in the `.rdraw` file.

**Clipboard & export**: ⌘C / ⌘X / ⌘V copy, cut and paste shapes (pasted at the pointer; plain text
becomes a text element). ⇧⌘C copies the selection (or the whole diagram) as a PNG image.
⌘E exports PNG (2×), ⇧⌘E exports SVG. ⌘S / ⇧⌘S save, ⌘O open (`.rdraw`, JSON).

**Examples** (☰ menu → Examples): a generic RAG service, plus reference architectures rebuilt
from the providers' public docs: the AWS Well-Architected serverless web application, Azure's
baseline zone-redundant App Service web app, and Google Cloud's RAG with Vertex AI and Vector
Search. They use the official icons when that pack is downloaded, built-in shapes otherwise, and
are ordinary diagrams you can edit and save.

**Present** (F5, ⇧⌘P, the screen button in the toolbar, or ☰ → Present): full screen with the
editing UI hidden and the diagram fitted. A bar at the bottom (it fades while you talk) has a
laser pointer `1`/`L` with a fading trail, a pen `2`/`P`, a highlighter `3`/`H`, five ink colors,
undo stroke ⌘Z, clear ink `C`, fit `F`, and exit `Esc`. Scroll or Space-drag to pan, pinch to
zoom: ink stays pinned to the diagram. Ink is never saved into the document.

**View**: scroll to pan, pinch or ⌘-scroll to zoom, ⌘+ / ⌘− , ⇧1 or ⌘0 zoom to fit.


## Development

    cargo run                 # debug build
    cargo test                # unit tests
    cargo clippy              # lints
    ./scripts/bundle.sh       # release .app bundle

The README screenshots are taken from the app itself. Start it with
`RUSTYDRAW_CAPTURE_DIR=/some/folder` set, then press F12 (or write an image name into a file
called `shoot` in that folder) to save the window as a PNG there.

## Project layout

    src/model.rs       document data: shapes, arrows, styles, embedded assets
    src/routing.rs     straight and elbow (A*) arrow routing, label placement
    src/components.rs  built-in architecture components
    src/icons.rs       icon packs: import, naming, search, rasterizing
    src/packs.rs       downloading the official AWS / Azure / Google Cloud / Kubernetes packs
    src/render.rs      canvas painting
    src/canvas.rs      pointer interaction, selection, previews
    src/ui.rs          floating toolbar, style panel, library, zoom bar
    src/app.rs         state, history, operations, files, shortcuts
    src/svg.rs         SVG export
    src/export.rs      PNG export and clipboard image
    src/present.rs     presentation mode: laser pointer, pen, highlighter
    src/sample.rs      example diagrams (RAG, AWS, Azure, Google Cloud references)
    assets/icon.svg    app icon source
    examples/app_icon.rs  renders the icon into the .icns used by scripts/bundle.sh
