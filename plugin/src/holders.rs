//! Holders (#13): a solid bin with a pocket for each battery, memory card, bit or thing of one's own
//! size, as many as fit.

use crate::geometry::{circle, cmd, extrude, pattern, r4, sketch, BinOptions, Op, FLOOR_Z};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Round(f64),
    /// along X, along Y
    Slot(f64, f64),
    /// across the flats
    Hex(f64),
}

/// What a holder holds: its name in the form, its pocket (the item and room to lift it out) and
/// how deep the pocket is unless asked otherwise: enough to stand, with something left to grip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Holder {
    pub name: &'static str,
    shape: Shape,
    depth: f64,
}

pub const HOLDERS: &[Holder] = &[
    Holder { name: "AA batteries", shape: Shape::Round(15.0), depth: 25.0 },
    Holder { name: "AAA batteries", shape: Shape::Round(11.0), depth: 22.0 },
    Holder { name: "C batteries", shape: Shape::Round(26.8), depth: 25.0 },
    Holder { name: "D batteries", shape: Shape::Round(34.8), depth: 30.0 },
    Holder { name: "18650 cells", shape: Shape::Round(19.1), depth: 30.0 },
    Holder { name: "CR2032 coin cells", shape: Shape::Slot(20.6, 3.8), depth: 12.0 },
    Holder { name: "SD cards", shape: Shape::Slot(24.6, 2.7), depth: 16.0 },
    Holder { name: "microSD cards", shape: Shape::Slot(11.6, 1.4), depth: 8.0 },
    Holder { name: "Hex bits (1/4 in)", shape: Shape::Hex(6.75), depth: 12.0 },
];

/// Pockets of a size of one's own: their names in the form. The size is the pocket's, so the room
/// to lift things out is part of it.
pub const OWN_ROUND: &str = "Own size, round";
pub const OWN_RECT: &str = "Own size, rectangular";
pub const OWN_HEX: &str = "Own size, hexagonal";
/// How deep they are unless asked otherwise.
const OWN_DEPTH: f64 = 20.0;

/// The wall between pockets by default (mm).
pub const GAP: f64 = 2.0;
/// The lowest a pocket goes: over the magnet and screw holes (mm from the bottom of the bin).
const LOWEST: f64 = FLOOR_Z + 1.0;
/// The shallowest pocket that still holds something.
const SHALLOWEST: f64 = 3.0;
/// SolidCraft's most copies in one sketch pattern.
const MAX_POCKETS: u32 = 500;

impl Holder {
    /// The holder called `s`; `own` is the pocket's size along X (a round one's diameter, a hexagon's
    /// flats) and Y, for those of one's own size.
    pub fn find(s: &str, own: [f64; 2]) -> Option<Holder> {
        let mine = [(OWN_ROUND, Shape::Round(own[0])), (OWN_RECT, Shape::Slot(own[0], own[1])), (OWN_HEX, Shape::Hex(own[0]))]
            .map(|(name, shape)| Holder { name, shape, depth: OWN_DEPTH });
        HOLDERS.iter().chain(&mine).find(|h| h.name.eq_ignore_ascii_case(s.trim())).copied()
    }

    fn size(&self) -> [f64; 2] {
        match self.shape {
            Shape::Round(d) => [d, d],
            Shape::Slot(w, d) => [w, d],
            // two corners along Y, flats along X
            Shape::Hex(f) => [f, f * 2.0 / 3f64.sqrt()],
        }
    }
}

/// How many pockets fit across and deep, how far apart, and where the first one's middle is.
struct Layout {
    count: [u32; 2],
    step: [f64; 2],
    first: [f64; 2],
}

fn layout(o: &BinOptions, h: &Holder) -> Result<Layout, String> {
    let (cx, cy, w, d) = o.outline();
    let inset = o.holder_inset();
    let (room, mid, size) = ([w - 2.0 * inset, d - 2.0 * inset], [cx, cy], h.size());
    let mut l = Layout { count: [0; 2], step: [0.0; 2], first: [0.0; 2] };
    for i in 0..2 {
        let n = ((room[i] / (size[i] + o.holder_gap)).floor() as u32).max((room[i] >= size[i]) as u32);
        if n == 0 {
            return Err(format!("Holder: {} need a bigger bin (a pocket is {:.1} mm, and there are {:.1} mm inside).", h.name, size[i], room[i]));
        }
        l.count[i] = n;
        l.step[i] = room[i] / n as f64;
        l.first[i] = mid[i] - room[i] / 2.0 + l.step[i] / 2.0;
    }
    if l.count[0] * l.count[1] > MAX_POCKETS {
        return Err(format!("Holder: {} pockets are more than {MAX_POCKETS}: use a smaller bin or more room between them.", l.count[0] * l.count[1]));
    }
    Ok(l)
}

/// How deep the pockets are in a bin whose fill stops at `top`.
fn depth(o: &BinOptions, h: &Holder, top: f64) -> f64 {
    if o.holder_depth > 0.0 { o.holder_depth } else { h.depth.min(top - LOWEST) }
}

/// Whether the holder fits; the number of its pockets.
pub fn check(o: &BinOptions, h: &Holder) -> Result<u32, String> {
    let most = o.holder_top(o.units) - LOWEST;
    if most < SHALLOWEST {
        return Err("Holder: the bin is too low for pockets: make it taller, or its fill higher.".into());
    }
    if o.holder_depth > most + 1e-6 {
        return Err(format!("Holder: pockets can be at most {:.1} mm deep in this bin.", (most * 10.0).floor() / 10.0));
    }
    layout(o, h).map(|l| l.count[0] * l.count[1])
}

pub(crate) fn commands(out: &mut Vec<Value>, o: &BinOptions, h: &Holder, top: f64) {
    let Ok(l) = layout(o, h) else { return };
    let [x, y] = l.first;
    let mut items = vec![match h.shape {
        Shape::Round(d) => circle(x, y, d),
        Shape::Slot(w, d) => cmd("sketch.rectangle.two_point", json!({"p0": [r4(x - w / 2.0), r4(y - d / 2.0)], "p1": [r4(x + w / 2.0), r4(y + d / 2.0)]})),
        Shape::Hex(f) => {
            let r = f / 3f64.sqrt();
            let pts: Vec<[f64; 2]> = (0..6).map(|i| {
                let t = (30.0 + 60.0 * i as f64).to_radians();
                [r4(x + r * t.cos()), r4(y + r * t.sin())]
            }).collect();
            cmd("sketch.line", json!({"points": pts, "closed": true}))
        }
    }];
    items.extend(pattern(l.count[0], l.step[0], l.count[1], l.step[1]));
    let name = format!("{} Holder pockets", o.name);
    sketch(out, top, &name, items);
    // sized for the planned height, so a bin made taller in Parameters keeps its pockets
    out.push(extrude(&name, depth(o, h, o.holder_top(o.sized_units)), Op::Cut(&o.name), None, "negative"));
}
