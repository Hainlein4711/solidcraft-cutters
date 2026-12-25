# Cutters & Stencils for SolidCraft

![Cookie cutters, a stamp and a stencil made with this plugin](images/workshop-card.png)

Cookie cutters, matching stamps and stencils to 3D print, for [SolidCraft](https://solidcraft.io/). Draw a closed shape in a sketch, insert an SVG, or just type a text. Stencils get bridges by themselves, so the middle of an O or an A stays in place.

**Requires SolidCraft 0.68.0 or newer.** If the install fails, update SolidCraft first.

## Install

1. **SolidCraft Workshop:** Open Cutters & Stencils on [SolidCraft Workshop](https://workshop.solidcraft.io) and click **Open in SolidCraft**.
2. **Or Install from URL:** In SolidCraft choose **Preferences › Plugins › Install from URL…** and enter:
   ```text
   Hainlein4711/solidcraft-cutters
   ```

The plugin requests no folder access, no command groups, and no network permissions.

## Tools

| Tool | Description |
|---|---|
| `cutters.cookie-cutter` | A cutter along the outside of a closed shape: a thin blade, a stronger wall and a rim to press on. |
| `cutters.stamp` | A stamp that fits into the cutter, with raised shapes and lines and a separate handle to glue in. |
| `cutters.stencil` | A plate with the picked shapes cut out, and bridges to every piece that would fall out. |
| `cutters.text-stencil` | The same plate from up to three lines of text, without drawing a sketch first. |

## How to use it

1. Make a sketch on the XY plane, or on a plane parallel to it. Draw a closed shape, or use **Insert SVG** in the sketch.
2. Start a tool and pick the shape. Text Stencil needs no sketch.
3. The new part is set down on Z = 0 beside what is already there, the way it prints without supports. The sketch of a cutter or stamp stays visible, so you can pick the same outline for the other one.

Cutters and stamps look mirrored when they lie on the print bed. That is right: turned over, they give the cookie the way you drew it.

### Cookie Cutter

![A heart-shaped cookie cutter](images/cookie-cutter.png)

The inside of the cutter is exactly the shape you drew, so the cookie has its size. Shapes inside the outline are ignored.

| Field | Default | Range | What it does |
|---|---|---|---|
| `height` | 15 mm | 8–60 | Total height. |
| `wall` | 1.2 mm | 0.8–4 | Thickness of the wall above the blade. |
| `blade` | 0.45 mm | 0.3–2 | Thickness of the blade, at most the wall. One line of a 0.4 mm nozzle is about 0.45 mm. |
| `blade_height` | 3 mm | 0–20 | How deep the thin blade is; 0 leaves it out. |
| `rim_width` | 4 mm | 0–15 | How far the rim stands out from the wall; 0 leaves it out. |
| `rim_height` | 2 mm | 0.8–6 | Thickness of the rim. |

### Stamp

![A stamp with a face, and its handle](images/stamp.png)

![The Stamp dialog in SolidCraft with its preview](images/in-app.png)

Pick the same outline as for the cutter. With nothing else picked, every shape straight inside the outline is raised. Or pick the shapes yourself, and lines and curves to raise as ridges. Whatever crosses the edge of the plate is cut off there.

| Field | Default | Range | What it does |
|---|---|---|---|
| `clearance` | 0.5 mm | 0–3 | Gap between the stamp and the cutter's wall, all round. |
| `plate` | 4 mm | 2–10 | Plate thickness; at least 2.8 mm with a handle. |
| `relief` | 2 mm | 0.5–6 | How far the motif stands out. |
| `line_width` | 1.2 mm | 0.4–5 | Width of raised lines. |
| `handle` | on | | A round grip with an 8 mm peg, printed separately and glued into a socket in the plate's back. |
| `handle_diameter` | 20 mm | 12–60 | |
| `handle_height` | 25 mm | 10–80 | |

The socket sits at the centre of the outline's area. Where there is no plate, as in a crescent, turn the handle off.

### Stencil and Text Stencil

![A stencil that reads BOA 80, with bridges in the letters](images/text-stencil.png)

| Field | Default | Range | What it does |
|---|---|---|---|
| `thickness` | 1 mm | 0.4–5 | Plate thickness. |
| `margin` | 10 mm | 2–100 | From the shapes to the edge of the plate. |
| `bridge_width` | 1.5 mm | 0.4–10 | Width of the bridges. |
| `bridges` | `1` | `1`, `2`, `3` | Bars across each loose piece; two or three hold large pieces better. |
| `bridge_direction` | `vertical` | `vertical`, `horizontal` | Which way the bars run. |

Text Stencil also has `text`, `text_2` and `text_3` (40 characters each), `text_height` (20 mm, 5–300) and `font`. For bold letters pick a bold font.

A text with many round letters takes a while: 38 letters and digits took about 20 seconds on our test machine. If there are too many loose pieces for one run, the tool says so before it builds the bridges; split the text into two stencils then.

## Before you use it with food

Printed parts are not food-safe by themselves. Dough and dirt stay in the grooves between the layers, filaments contain additives, and a brass nozzle can leave traces of metal. Use a filament that its maker sells for food contact, wash the part by hand right after use, and treat it as a part for short use. This plugin cannot make a print food-safe.

The default sizes are starting values. They have been checked as geometry in SolidCraft, but not yet in test prints.

## More plugins

- [FDM Toolkit](https://github.com/Hainlein4711/solidcraft-fdm-toolkit): checks before printing, clearances, inserts, splitting for the printer.
- [Workshop Jigs](https://github.com/Hainlein4711/solidcraft-workshop-jigs): drilling templates and router jigs.
- [Tool Inserts](https://github.com/Hainlein4711/solidcraft-tool-inserts): drawer inserts from an outline.

## Build

`./build.sh` needs Rust, `wasm-tools` and `solidcraft-cli` (set `SOLIDCRAFT_CLI` to its path). It runs the unit tests, checks the package, runs the cases in `cutters/tests` on the real host and packs `cutters.zip`.

## Licence

MIT or Apache-2.0, at your choice. See [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
