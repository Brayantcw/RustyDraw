<p align="center">
    <img src="assets/icon.svg" alt="RustyDraw app icon" width="112">
</p>

<h1 align="center">RustyDraw</h1>

<p align="center"><strong>Architecture diagrams you can draw by hand, generate from code, and edit with an AI agent.</strong></p>

<p align="center">
    <img alt="Platform: macOS" src="https://img.shields.io/badge/platform-macOS-24292f">
    <img alt="Apple Silicon app: about 13 MB" src="https://img.shields.io/badge/Apple%20Silicon%20app-~13%20MB-1769aa">
    <img alt="Rust 1.88 or later" src="https://img.shields.io/badge/Rust-1.88%2B-b94718">
    <img alt="MCP over stdio" src="https://img.shields.io/badge/MCP-stdio-007a70">
</p>

<p align="center">
    <a href="#download-for-macos"><strong>Download for macOS</strong></a> ·
    <a href="#quick-start">Quick start</a> ·
    <a href="#examples">Examples</a> ·
    <a href="#cli">CLI</a> ·
    <a href="#mcp-server">MCP server</a> ·
    <a href="#editor-guide">Editor guide</a> ·
    <a href="#development">Development</a>
</p>

![Editing the AWS serverless web application example with the AWS icon library open](docs/screenshots/library.png)

RustyDraw is a native macOS editor and a headless Rust CLI. Start with a blank canvas,
a small JSON graph, or an infrastructure file. The result is an editable diagram:
move a service, and its arrows stay connected. The editor and CLI run locally without
an account, API key, or Node.js installation.

**About 13 MB on Apple Silicon.** That's the complete, uncompressed macOS app bundle
built with [the release script](scripts/bundle.sh). Optional cloud icon packs and the
Node.js adapter are separate downloads.

| Start with | What you can do |
| --- | --- |
| **The canvas** | Drag in services, agents, databases, and cloud icons. Group them inside VPCs and clusters. |
| **A graph** | Describe nodes and edges, then let RustyDraw size containers and route arrows around shapes. |
| **Existing code** | Import Mermaid, Docker Compose, Kubernetes YAML, or Terraform HCL with the optional Node.js adapter. |
| **An AI agent** | Use MCP to generate a first draft or change a saved diagram without moving existing shapes. |
| **A design review** | Export SVG or PNG, or present full screen with a laser pointer and temporary ink. |

## Download for macOS

**[View downloads on GitHub Releases](https://github.com/Brayantcw/RustyDraw/releases)**

Choose the installer for your Mac under **Assets**. If no release is listed yet,
[build from source](#quick-start). Check **Apple menu > About This Mac** to find your chip.

| Mac | Installer | ZIP archive |
| --- | --- | --- |
| Apple Silicon (M-series) | `RustyDraw-arm64.dmg` | `RustyDraw-arm64.zip` |
| Intel | `RustyDraw-x86_64.dmg` | `RustyDraw-x86_64.zip` |

Open the DMG, drag **RustyDraw** into **Applications**, then eject the disk image.
For the ZIP, unpack it and move the app into **Applications**. Neither requires Rust or Node.js.

> [!IMPORTANT]
> These builds are ad-hoc signed, not notarized by Apple. Compare `shasum -a 256 RustyDraw-arm64.dmg`
> (substitute your filename) with `SHA256SUMS` on the same release. If macOS blocks the first launch,
> only approve a build you trust via **System Settings > Privacy & Security > Open Anyway**.

## Quick start

On macOS (Apple Silicon or Intel), install the [Xcode Command Line Tools](https://developer.apple.com/xcode/resources/)
with `xcode-select --install` and [Rust 1.88+](https://rustup.rs/). Then run:

```sh
git clone https://github.com/Brayantcw/RustyDraw.git
cd RustyDraw
cargo run --release --locked
```

Choose **Menu > Examples** to explore a built-in diagram, or **Menu > Open** and select
[ai-saas.rdraw](ai-saas.rdraw). Move a component, try **Menu > Auto layout**, then press
`F5` to present. No cloud icon packs are required.

<details>
<summary><strong>Install RustyDraw.app in Applications</strong></summary>

Build the app bundle from the repository root:

```sh
./scripts/bundle.sh
cp -R target/RustyDraw.app /Applications/
```

Launch RustyDraw from Spotlight or Applications. To update, pull the latest changes and
repeat the two commands above.

</details>

## Examples

| Diagram | Source | Editable | Preview |
| --- | --- | --- | --- |
| AI SaaS: multi-AZ VPC, tenant API, PostgreSQL, Redis, AI workers, and monitoring | [JSON](ai-saas.json) | [RustyDraw](ai-saas.rdraw) | [SVG](ai-saas.svg) |
| Support agent: API gateway, retrieval, and LLM inference | [JSON](examples/architecture.json) | Import with **Menu > Import architecture JSON** | [Generate with the CLI](#cli) |

<details>
<summary><strong>View the AI SaaS architecture generated with MCP</strong></summary>

![AI SaaS architecture with ingress, authentication, storage, AI workers, and monitoring](ai-saas.svg)

</details>

<details>
<summary><strong>See styling and presentation mode</strong></summary>

Every built-in shape and component can be restyled: stroke and fill colors, line style,
corners, opacity and arrowheads.

![The style panel for a selected component in the RAG example](docs/screenshots/styling.png)

Presentation mode goes full screen and hides the editor. Point with the laser, circle things
with the pen, or mark them with the highlighter.

![Presenting the Azure baseline web app with pen and highlighter ink](docs/screenshots/present.png)

</details>

## CLI

Generate an editable diagram and a documentation-ready SVG without opening a window:

```sh
cargo build --release --locked
draw=./target/release/rustydraw
"$draw" validate < examples/architecture.json
"$draw" generate < examples/architecture.json > support.rdraw
"$draw" svg < examples/architecture.json > support.svg
```

**Which file should I edit?** The architecture JSON describes relationships. The native
`.rdraw` document stores positions, styles, attached arrows, and embedded icons. Regenerating
from the spec creates a fresh layout. To keep manual changes, [edit the document](#incremental-editing)
and export the revised SVG from the editor.

### Architecture JSON

Open **Menu > Import architecture JSON** and choose [the example](examples/architecture.json).
RustyDraw creates an unsaved, editable diagram with attached arrows. Save it as a separate
`.rdraw` file. **Menu > Auto layout** arranges the whole canvas left to right or top to bottom.
Undo with Command-Z. Layout keeps cycles in the same layer and uses input order to break ties.
Give a node a `parent` matching the ID of a `Region`, `Vpc`, or `Cluster` to group it.
Containers can nest up to 32 levels including the leaf. They expand to fit their children.
In the editor, auto layout infers membership from the smallest fully enclosing container.
It skips canvases with unattached arrow ends.

Run `rustydraw example` for a starting graph or give an agent the `schema` output
(JSON Schema 2020-12) and ask it to return only a JSON
object, without coordinates or Markdown. `kinds` lists the supported case-sensitive components.
Use short labels, unique nonblank node IDs, and edges between distinct existing IDs.
`direction` defaults to `right`; use `down` for a vertical flow. Example:

```json
{
    "direction": "down",
    "nodes": [{"id": "api", "kind": "Service"}, {"id": "db", "kind": "Database"}],
    "edges": [{"from": "api", "to": "db", "label": "SQL"}]
}
```

Always call `validate` before rendering: it checks graph references and duplicate IDs beyond
the schema. Success returns JSON with node and edge counts. Errors return a nonzero status
and a JSON `error` on stderr; pass that message back to the agent for correction. Both
`generate` and `svg` consume the architecture spec, not the saved editor document.

## MCP server

The optional adapter requires Node.js 22+ and the native CLI. From the repository root:

```sh
cargo build --release --locked
npm ci --prefix agent --ignore-scripts
```

In VS Code, open **MCP: List Servers**, choose `rustydraw` and start it. The workspace
configuration is in [.vscode/mcp.json](.vscode/mcp.json). Other clients can launch
`node /absolute/path/to/rustydraw/agent/index.mjs mcp` over stdio. Set `RUSTYDRAW_BIN`
to override the default executable in `target/release`. No HTTP listener is needed.

Try this prompt in an MCP client with permission to save files:

> Use RustyDraw to draw a support agent behind an API gateway. Put the agent, a vector
> database, and an LLM inside a VPC. Label the retrieval and generation paths. Validate
> the graph, then save the editable diagram and an SVG preview.

| Tool | Input | Result |
| --- | --- | --- |
| `discover` | Format and source text | Validated architecture JSON |
| `validate` | Architecture JSON | Node and edge counts or a validation error |
| `generate` | Architecture JSON | Editable `.rdraw` document |
| `svg` | Architecture JSON | SVG markup |
| `edit` | Native document and ordered operations | Updated document with existing positions preserved |

All tools return text. The client decides what to save. The adapter does not scan
directories, execute infrastructure, or write diagrams.
Remove sensitive configuration before sharing source with an AI client.

### Source import

For example, call `discover` with `{ "format": "mermaid", "source": "flowchart LR\nWeb --> API" }`.

The same importers work without an MCP client. Each reads stdin and outputs validated
architecture JSON, which can be opened via **Import architecture JSON** or piped to the CLI:

```sh
node agent/index.mjs import mermaid < flow.mmd | ./target/release/rustydraw generate > flow.rdraw
node agent/index.mjs import compose < compose.yaml > services.json
node agent/index.mjs import kubernetes < manifests.yaml > workloads.json
node agent/index.mjs import terraform < main.tf > resources.json
```

Discovery is static and approximate. Review the graph before relying on it:

- Mermaid: LR, TD and TB flowcharts, labels, cylinders and subgraphs. Styling is not preserved; undirected edges follow declaration order.
- Compose: service names and `depends_on` (list or map), not resolved overrides or runtime traffic.
- Kubernetes: namespaces, Services and matching Pods, Deployments, StatefulSets and DaemonSets in YAML documents or Lists.
- Terraform: resource blocks and direct references in the supplied HCL. No module expansion, variable evaluation or plan execution.

### Incremental editing

`rustydraw edit` reads `{ "document": ..., "operations": [...] }` on stdin. Use the numeric
IDs in the native document, not the string IDs in the architecture spec. Operations run in
order. Each add or connect increments `next_id` once. For example, with `next_id` 9:

```json
[
    {"op":"rename", "id":1, "label":"Browser"},
    {"op":"add", "kind":"Cache", "label":"Redis"},
    {"op":"connect", "from":1, "to":10, "label":"Read"},
    {"op":"remove", "id":6}
]
```

New shapes go to the right of existing shapes unless given `pos: [x, y]`. Removing a shape
removes its attached arrows. Existing geometry and styles stay intact. Invalid operations
fail the entire request without returning a partial document. Write output to a separate file.
For example, with `jq` and a saved diagram containing shape 1:

```sh
jq '{document: ., operations: [{op:"rename",id:1,label:"Browser"}]}' diagram.rdraw | ./target/release/rustydraw edit > revised.rdraw
```

## Editor guide

| Action | Shortcut |
| --- | --- |
| Open the library / search | `L` / `⌘K` |
| Fit the diagram | `⇧1` or `⌘0` |
| Save / open | `⌘S` / `⌘O` |
| Export PNG / SVG | `⌘E` / `⇧⌘E` |
| Present / exit | `F5` / `Esc` |

<details>
<summary><strong>All controls, cloud icon packs, and presentation tools</strong></summary>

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

</details>

## Development

```sh
cargo run --locked           # debug editor
cargo test --locked          # native tests
cargo clippy --locked        # lints

# Optional: source import and MCP integration tests (Node.js 22+)
cargo build --locked         # debug CLI used by the test client
npm ci --prefix agent --ignore-scripts
npm test --prefix agent
```

The README screenshots are taken from the app itself. Start it with
`RUSTYDRAW_CAPTURE_DIR=/some/folder` set, then press F12 (or write an image name into a file
called `shoot` in that folder) to save the window as a PNG there.

### Packaging and releases

On macOS, install [uv](https://docs.astral.sh/uv/) for the isolated DMG builder.
Run `./scripts/bundle.sh` followed by `bash scripts/package.sh` from the repository root.
The second step packages the existing app for its native architecture, verifies the mounted
DMG and extracted ZIP, and writes both archives and `SHA256SUMS` to `target/dist/`.

Use **Actions > macOS release > Run workflow** to test both architectures and download
the workflow artifacts without publishing. After review, pushing a version tag matching
the Cargo package version (for example, `v0.1.0`) triggers the [release workflow](.github/workflows/release.yml).
It runs Rust and MCP tests on both architectures and publishes a GitHub Release with
generated notes, four archives, and a combined checksum file only if both builds pass.

<details>
<summary><strong>Project layout</strong></summary>

    src/cli.rs         architecture schema, validation, generation, document edits
    src/layout.rs      layered graph layout and nested containers
    agent/index.mjs    MCP stdio server and import CLI
    agent/import.mjs   Mermaid, Compose, Kubernetes, and Terraform importers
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

</details>
