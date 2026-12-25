//! The four tools, as the SolidCraft commands they run.

use std::f64::consts::PI;

use serde_json::{Value, json};

use crate::bodies::{self, Body};
use crate::common::{PlanError, boolean, choice, field, number, round, text};
use crate::sketch::{self, Picked, Sketch};

/// Runs a SolidCraft command and returns its reply.
pub trait Host {
    type Error: From<PlanError>;
    fn run(&mut self, command: &str, params: Value) -> Result<Value, Self::Error>;
}

const CUTTER: &str = "Cookie Cutter";
const STAMP: &str = "Stamp";
const HANDLE: &str = "Stamp Handle";
const STENCIL: &str = "Stencil";

/// The room between a new part and what the design holds already.
const BESIDE: f64 = 10.0;
/// How far a cutting tool runs past the faces it cuts.
const OVERRUN: f64 = 1.0;
/// SolidCraft lets a plugin run 256 commands at a time; bridges may take this many of them.
const MOST_BRIDGE_STEPS: usize = 220;

pub fn run<H: Host>(host: &mut H, entry: &str, params: &Value) -> Result<Value, H::Error> {
    match entry {
        "cookie-cutter" => cookie_cutter(host, params),
        "stamp" => stamp(host, params),
        "stencil" => stencil(host, params),
        "text-stencil" => text_stencil(host, params),
        other => Err(field("entry", format!("unknown entry: {other}")).into()),
    }
}

/// The picked outline: its sketch and the one closed shape.
fn outline<H: Host>(host: &mut H, params: &Value) -> Result<(Value, Sketch, usize), H::Error> {
    let picked = sketch::profiles(params, "outline")?
        .ok_or_else(|| field("outline", "pick a closed shape of a sketch"))?;
    let [profile] = picked.profiles[..] else {
        return Err(field("outline", "pick one closed shape").into());
    };
    let read = inspect(host, &picked, "outline")?;
    Ok((picked.sketch, read, profile))
}

fn inspect<H: Host>(host: &mut H, picked: &Picked, key: &'static str) -> Result<Sketch, H::Error> {
    let inspected = host.run("sketch.inspect", json!({"sketch": picked.sketch}))?;
    let read = Sketch::read(&inspected, key)?;
    read.check(&picked.profiles, key)?;
    Ok(read)
}

/// Shows the sketch again, which SolidCraft hides once it is used: the stamp for a cutter is
/// picked from the same one.
fn show<H: Host>(host: &mut H, sketch: &Value) -> Result<(), H::Error> {
    host.run("browser.visibility", json!({"items": [sketch], "visible": true}))?;
    Ok(())
}

fn measure<H: Host>(host: &mut H) -> Result<Vec<Body>, H::Error> {
    Ok(bodies::read(&host.run("inspect.measure", json!({}))?))
}

/// The first body a command's reply says it made.
fn made<E: From<PlanError>>(reply: &Value, key: &'static str) -> Result<String, E> {
    reply["created_bodies"][0]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| field(key, "SolidCraft could not build a body from it").into())
}

/// A wall of `thickness` along the outside of the filled `profiles`, between two heights.
fn wall(sketch: &Value, profiles: &[usize], thickness: f64, (from, to): (f64, f64)) -> Value {
    json!({
        "sketch": sketch, "profiles": profiles, "thin": true, "side": "outside",
        "thickness": round(thickness), "start_offset": round(from), "distance": round(to - from),
    })
}

fn slab(sketch: &Value, profiles: &[usize], (from, to): (f64, f64)) -> Value {
    json!({
        "sketch": sketch, "profiles": profiles, "touching": "one_body",
        "start_offset": round(from), "distance": round(to - from),
    })
}

/// Sets `names` down on Z = 0, beside what the design held before. `flip` turns them over first.
fn settle<H: Host>(
    host: &mut H,
    before: &[Body],
    names: &[String],
    flip: bool,
) -> Result<(), H::Error> {
    let placed: Vec<Body> = measure(host)?
        .into_iter()
        .filter(|b| names.contains(&b.name))
        .collect();
    let (lo, hi) = bodies::extent(&placed);
    let x = if before.is_empty() {
        0.0
    } else {
        bodies::extent(before).1[0] + BESIDE - lo[0]
    };
    let mut call = json!({"bodies": names});
    if flip {
        call["origin"] = json!([0.0, round((lo[1] + hi[1]) / 2.0), 0.0]);
        call["axis"] = json!([1.0, 0.0, 0.0]);
        call["angle"] = json!("180 deg");
        call["translate"] = json!([round(x), 0.0, round(hi[2])]);
    } else {
        call["translate"] = json!([round(x), 0.0, round(-lo[2])]);
        if x.abs() < 1e-9 && lo[2].abs() < 1e-9 {
            return Ok(());
        }
    }
    host.run("solid.move", call)?;
    Ok(())
}

fn cookie_cutter<H: Host>(host: &mut H, params: &Value) -> Result<Value, H::Error> {
    let height = number(params, "height", 15.0, (8.0, 60.0))?;
    let thickness = number(params, "wall", 1.2, (0.8, 4.0))?;
    let blade = number(params, "blade", 0.45, (0.3, 2.0))?;
    let blade_height = number(params, "blade_height", 3.0, (0.0, 20.0))?;
    let rim = number(params, "rim_width", 4.0, (0.0, 15.0))?;
    let rim_height = number(params, "rim_height", 2.0, (0.8, 6.0))?;
    if blade > thickness {
        return Err(field(
            "blade",
            format!("must be at most the wall thickness of {thickness} mm"),
        )
        .into());
    }
    if blade_height + rim_height + 1.0 > height {
        let most = round(height - rim_height - 1.0);
        return Err(field(
            "blade_height",
            format!("must be at most {most} mm at this height"),
        )
        .into());
    }
    let (sketch, read, profile) = outline(host, params)?;
    let filled = read.filled(profile);
    let before = measure(host)?;

    // As it is used: the blade below, the rim on top. It is turned over for the printer, so the
    // cookie comes out the way the sketch is drawn.
    let mut rings = vec![(thickness, (blade_height, height))];
    if blade_height > 0.0 {
        rings.push((blade, (0.0, height)));
    }
    if rim > 0.0 {
        rings.push((thickness + rim, (height - rim_height, height)));
    }
    let mut parts = Vec::new();
    for (i, (thickness, span)) in rings.into_iter().enumerate() {
        let mut call = wall(&sketch, &filled, thickness, span);
        if i == 0 {
            call["body_name"] = json!(CUTTER);
        }
        parts.push(made::<H::Error>(
            &host.run("solid.extrude", call)?,
            "outline",
        )?);
    }
    join(host, &parts)?;
    let name = parts.swap_remove(0);
    let built = single(
        host,
        &before,
        &name,
        "outline",
        "the outline is too fine for this wall",
    )?;
    settle(host, &before, std::slice::from_ref(&name), true)?;
    show(host, &sketch)?;
    Ok(json!({
        "body": name,
        "cookie_size": size(&built, 2.0 * if rim > 0.0 { thickness + rim } else { thickness }),
        "notes": ["Print it as it lies, rim down, without supports. It is mirrored on purpose: turned over for cutting, it gives the shape as drawn."],
    }))
}

/// The body's x and y size less `margin`.
fn size(body: &Body, margin: f64) -> [f64; 2] {
    [0, 1].map(|i| ((body.max[i] - body.min[i] - margin) * 100.0).round() / 100.0)
}

fn join<H: Host>(host: &mut H, parts: &[String]) -> Result<(), H::Error> {
    if let [first, rest @ ..] = parts
        && !rest.is_empty()
    {
        host.run(
            "solid.combine",
            json!({"target": first, "tools": rest, "operation": "join"}),
        )?;
    }
    Ok(())
}

/// The body `name`, when it is all that was added; otherwise the part fell into pieces.
fn single<H: Host>(
    host: &mut H,
    before: &[Body],
    name: &str,
    key: &'static str,
    why: &str,
) -> Result<Body, H::Error> {
    let mut added = bodies::added(measure(host)?, &bodies::names(before));
    match added.pop() {
        Some(body) if added.is_empty() && body.name == name && body.volume > 0.0 => Ok(body),
        _ => Err(field(key, why).into()),
    }
}

const PEG: f64 = 8.0;
const PEG_CLEARANCE: f64 = 0.3;
/// What stays of the plate over the socket.
const SOCKET_FLOOR: f64 = 1.2;

fn stamp<H: Host>(host: &mut H, params: &Value) -> Result<Value, H::Error> {
    let clearance = number(params, "clearance", 0.5, (0.0, 3.0))?;
    let plate = number(params, "plate", 4.0, (2.0, 10.0))?;
    let relief = number(params, "relief", 2.0, (0.5, 6.0))?;
    let line_width = number(params, "line_width", 1.2, (0.4, 5.0))?;
    let handle = boolean(params, "handle", true)?;
    let grip = number(params, "handle_diameter", 20.0, (12.0, 60.0))?;
    let grip_height = number(params, "handle_height", 25.0, (10.0, 80.0))?;
    if handle && plate < SOCKET_FLOOR + 1.6 {
        return Err(field(
            "plate",
            format!(
                "must be at least {} mm to hold the handle",
                SOCKET_FLOOR + 1.6
            ),
        )
        .into());
    }
    let (sketch, read, profile) = outline(host, params)?;
    let lines = sketch::curves(params, "lines", &sketch)?;
    let motif = match sketch::profiles(params, "motif")? {
        Some(picked) if picked.sketch != sketch => {
            return Err(field("motif", "pick shapes of the outline's sketch").into());
        }
        Some(picked) => {
            read.check(&picked.profiles, "motif")?;
            picked.profiles
        }
        None if lines.is_empty() => read.inside(profile),
        None => Vec::new(),
    };
    if motif.is_empty() && lines.is_empty() {
        return Err(field(
            "motif",
            "there are no closed shapes inside the outline; pick shapes or lines to raise",
        )
        .into());
    }
    let filled = read.filled(profile);
    let before = measure(host)?;

    // As it is used: the motif below, the plate on top.
    let too_narrow = "the outline is too narrow for this clearance";
    let top = relief + plate;
    let mut call = slab(&sketch, &filled, (relief, top));
    call["body_name"] = json!(STAMP);
    let body = made::<H::Error>(&host.run("solid.extrude", call)?, "outline")?;
    trim(host, &sketch, &filled, clearance, (relief, top), &body)?;
    single(host, &before, &body, "outline", too_narrow)?;

    // The motif, kept within the plate's edge.
    let limit = made::<H::Error>(
        &host.run("solid.extrude", slab(&sketch, &filled, (0.0, relief)))?,
        "outline",
    )?;
    trim(host, &sketch, &filled, clearance, (0.0, relief), &limit)?;
    let with_limit = measure(host)?;
    if !motif.is_empty() {
        host.run("solid.extrude", slab(&sketch, &motif, (0.0, relief)))?;
    }
    if !lines.is_empty() {
        host.run("solid.extrude", json!({
            "sketch": sketch, "curves": lines, "thin": true, "side": "center", "thickness": round(line_width),
            "distance": round(relief),
        }))?;
    }
    let raised = bodies::added(measure(host)?, &bodies::names(&with_limit));
    let plate_box = with_limit.iter().find(|b| b.name == limit);
    if !plate_box.is_some_and(|plate| raised.iter().any(|b| bodies::overlap(plate, b))) {
        return Err(field("motif", "lies outside the outline").into());
    }
    let raised = bodies::names(&raised);
    host.run(
        "solid.combine",
        json!({"target": limit, "tools": raised, "operation": "intersect"}),
    )?;
    let mut held = bodies::names(&before);
    held.push(body.clone());
    let raised = bodies::names(&bodies::added(measure(host)?, &held));
    let mut parts = vec![body.clone()];
    parts.extend(raised);
    join(host, &parts)?;
    let built = single(host, &before, &body, "motif", "does not hold on the plate")?;

    let mut result = vec![body.clone()];
    if handle {
        let [x, y] = read.centre(profile);
        let depth = plate - SOCKET_FLOOR;
        host.run("solid.cylinder", json!({
            "base": [round(x), round(y), round(read.z + top - depth)], "diameter": PEG, "height": round(depth + OVERRUN),
            "operation": "cut", "targets": [body],
        }))?;
        let cut = single(
            host,
            &before,
            &body,
            "handle",
            "there is no room for its socket",
        )?;
        let socket = PI * PEG * PEG / 4.0 * depth;
        if (built.volume - cut.volume - socket).abs() > socket * 1e-3 {
            return Err(field(
                "handle",
                "there is no plate for its socket in the middle of the outline; turn the handle off or make the outline bigger",
            )
            .into());
        }
    }
    settle(host, &before, std::slice::from_ref(&body), true)?;
    if handle {
        let placed = measure(host)?;
        let base = [
            bodies::extent(&placed).1[0] + BESIDE + grip / 2.0,
            (built.min[1] + built.max[1]) / 2.0,
            0.0,
        ];
        let peg = plate - SOCKET_FLOOR - PEG_CLEARANCE;
        let reply = host.run("solid.cylinder", json!({
            "base": base.map(round), "diameter": round(grip), "height": round(grip_height), "body_name": HANDLE,
        }))?;
        let name = made::<H::Error>(&reply, "handle")?;
        host.run("solid.cylinder", json!({
            "base": [round(base[0]), round(base[1]), round(grip_height - OVERRUN)], "diameter": PEG - PEG_CLEARANCE,
            "height": round(peg + OVERRUN), "operation": "join", "targets": [name],
        }))?;
        result.push(name);
    }
    show(host, &sketch)?;
    let mut notes = vec![
        "Print it as it lies, motif up, without supports. It is mirrored on purpose: the print in the dough reads as drawn.",
    ];
    if handle {
        notes.push("Glue the handle's peg into the socket in the plate's back.");
    }
    Ok(json!({"bodies": result, "plate_size": size(&built, 0.0), "notes": notes}))
}

/// Takes `clearance` off all round the outline of `body`.
fn trim<H: Host>(
    host: &mut H,
    sketch: &Value,
    filled: &[usize],
    clearance: f64,
    (from, to): (f64, f64),
    body: &str,
) -> Result<(), H::Error> {
    if clearance > 0.0 {
        let mut call = wall(sketch, filled, clearance, (from - OVERRUN, to + OVERRUN));
        call["side"] = json!("inside");
        call["operation"] = json!("cut");
        call["targets"] = json!([body]);
        host.run("solid.extrude", call)?;
    }
    Ok(())
}

struct Plate {
    thickness: f64,
    margin: f64,
    bridge: f64,
    count: usize,
    lying: bool,
}

impl Plate {
    fn read(params: &Value) -> Result<Self, PlanError> {
        Ok(Self {
            thickness: number(params, "thickness", 1.0, (0.4, 5.0))?,
            margin: number(params, "margin", 10.0, (2.0, 100.0))?,
            bridge: number(params, "bridge_width", 1.5, (0.4, 10.0))?,
            count: choice(params, "bridges", &["1", "2", "3"])?
                .parse()
                .unwrap_or(1),
            lying: choice(params, "bridge_direction", &["vertical", "horizontal"])? == "horizontal",
        })
    }
}

fn stencil<H: Host>(host: &mut H, params: &Value) -> Result<Value, H::Error> {
    let plate = Plate::read(params)?;
    let picked = sketch::profiles(params, "shapes")?
        .ok_or_else(|| field("shapes", "pick one or more closed shapes of a sketch"))?;
    let read = inspect(host, &picked, "shapes")?;
    perforate(host, &plate, &picked, &read, "shapes")
}

fn text_stencil<H: Host>(host: &mut H, params: &Value) -> Result<Value, H::Error> {
    let plate = Plate::read(params)?;
    let height = number(params, "text_height", 20.0, (5.0, 300.0))?;
    let font = text(params, "font", "", 200)?;
    let words = [
        text(params, "text", "STENCIL", 40)?,
        text(params, "text_2", "", 40)?,
        text(params, "text_3", "", 40)?,
    ]
    .into_iter()
    .filter(|line| !line.is_empty())
    .collect::<Vec<_>>()
    .join("\n");
    if words.is_empty() {
        return Err(field("text", "must not be empty").into());
    }
    let made = host.run(
        "sketch.create",
        json!({"plane": "XY"}),
    )?;
    let sketch = made["sketch"].clone();
    let mut call = json!({
        "sketch": sketch, "text": words, "at": [0.0, 0.0], "height": height, "align": "center",
    });
    if !font.is_empty() {
        call["font"] = json!(font);
    }
    host.run("sketch.text", call)?;
    host.run("sketch.finish", json!({}))?;
    let inspected = host.run("sketch.inspect", json!({"sketch": sketch}))?;
    let read = Sketch::read(&inspected, "text")?;
    let picked = Picked {
        sketch,
        profiles: read.drawn(),
    };
    if picked.profiles.is_empty() {
        return Err(field("text", "has no closed shapes in this font").into());
    }
    let built = perforate(host, &plate, &picked, &read, "text")?;
    // Only here: the preview runs this too, and a view that moves would get in the way of picking.
    host.run("view.fit", json!({}))?;
    Ok(built)
}

/// A plate with the picked shapes cut out, and bridges to the pieces that would fall out.
fn perforate<H: Host>(
    host: &mut H,
    plate: &Plate,
    picked: &Picked,
    read: &Sketch,
    key: &'static str,
) -> Result<Value, H::Error> {
    let before = measure(host)?;
    let held = bodies::names(&before);
    host.run(
        "solid.extrude",
        json!({
            "sketch": picked.sketch, "profiles": picked.profiles, "distance": plate.thickness,
        }),
    )?;
    let openings = bodies::added(measure(host)?, &held);
    if openings.is_empty() {
        return Err(field(key, "SolidCraft could not build a body from it").into());
    }
    let opening_names = bodies::names(&openings);
    let (lo, hi) = bodies::extent(&openings);
    let reply = host.run(
        "solid.box",
        json!({
            "corner": [round(lo[0] - plate.margin), round(lo[1] - plate.margin), round(read.z)],
            "length": round(hi[0] - lo[0] + 2.0 * plate.margin),
            "width": round(hi[1] - lo[1] + 2.0 * plate.margin),
            "height": plate.thickness,
            "body_name": STENCIL,
        }),
    )?;
    let name = made::<H::Error>(&reply, key)?;
    let holes = read.has_holes(&picked.profiles);
    host.run(
        "solid.combine",
        json!({
            "target": name, "tools": opening_names, "operation": "cut", "keep_tools": holes,
        }),
    )?;

    let mut bridged = 0;
    if holes {
        let mut known = held.clone();
        known.extend(opening_names.iter().cloned());
        let mut loose = bodies::added(measure(host)?, &known);
        // The plate itself is the piece that reaches the edge; SolidCraft names any piece first.
        let edge = lo[0] - plate.margin + 1e-3;
        let Some(at) = loose.iter().position(|b| b.min[0] <= edge) else {
            return Err(field(key, "leaves nothing of the plate").into());
        };
        let main = loose.swap_remove(at).name;
        let bridges = bodies::bridges(&openings, &loose, plate.bridge, plate.count, plate.lying);
        let steps = bridges.len() + bridges.iter().map(|(_, bars)| bars.len()).sum::<usize>();
        if steps > MOST_BRIDGE_STEPS {
            return Err(field(
                key,
                "has too many loose pieces for one stencil; make it in two parts",
            )
            .into());
        }
        let unused: Vec<&String> = opening_names
            .iter()
            .filter(|name| !bridges.iter().any(|(opening, _)| opening == *name))
            .collect();
        if !unused.is_empty() {
            host.run("solid.remove", json!({"bodies": unused}))?;
        }
        bridged = loose.len();
        for (opening, bars) in bridges {
            let mut tools = Vec::new();
            for bar in bars {
                let reply = host.run("solid.box", json!({
                    "corner": [round(bar.corner[0]), round(bar.corner[1]), round(read.z)],
                    "length": round(bar.size[0]), "width": round(bar.size[1]), "height": plate.thickness,
                }))?;
                tools.push(made::<H::Error>(&reply, key)?);
            }
            host.run(
                "solid.combine",
                json!({"target": opening, "tools": tools, "operation": "intersect"}),
            )?;
        }
        let mut parts = vec![main.clone()];
        parts.extend(
            bodies::names(&bodies::added(measure(host)?, &held))
                .into_iter()
                .filter(|n| *n != main),
        );
        join(host, &parts)?;
        if main != name {
            host.run("body.rename", json!({"body": main, "name": name}))?;
        }
    }
    let built = single(
        host,
        &before,
        &name,
        key,
        "leaves pieces that would fall out; try the other bridge direction",
    )?;
    settle(host, &before, std::slice::from_ref(&name), false)?;
    Ok(json!({
        "body": name,
        "size": size(&built, 0.0),
        "bridged_pieces": bridged,
        "notes": ["Print it flat, without supports."],
    }))
}
