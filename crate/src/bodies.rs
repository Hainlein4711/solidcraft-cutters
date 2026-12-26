//! Reading `inspect.measure` replies.

use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    pub name: String,
    pub volume: f64,
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Body {
    fn holds(&self, other: &Body) -> bool {
        (0..2).all(|i| self.min[i] <= other.min[i] + 1e-6 && self.max[i] >= other.max[i] - 1e-6)
    }

    fn area(&self) -> f64 {
        (self.max[0] - self.min[0]) * (self.max[1] - self.min[1])
    }
}

pub fn read(measured: &Value) -> Vec<Body> {
    let bodies = measured["bodies"].as_array();
    bodies
        .into_iter()
        .flatten()
        .filter_map(|b| {
            let corner = |key: &str| -> Option<[f64; 3]> {
                let v = b["bbox"][key].as_array()?;
                Some([
                    v.first()?.as_f64()?,
                    v.get(1)?.as_f64()?,
                    v.get(2)?.as_f64()?,
                ])
            };
            Some(Body {
                name: b["name"].as_str()?.to_string(),
                volume: b["volume_mm3"].as_f64().unwrap_or(0.0),
                min: corner("min")?,
                max: corner("max")?,
            })
        })
        .collect()
}

/// The bodies of `now` that `before` does not name.
pub fn added(now: Vec<Body>, before: &[String]) -> Vec<Body> {
    now.into_iter()
        .filter(|b| !before.contains(&b.name))
        .collect()
}

pub fn names(bodies: &[Body]) -> Vec<String> {
    bodies.iter().map(|b| b.name.clone()).collect()
}

/// The common box of `bodies`, lowest and highest corner.
pub fn extent(bodies: &[Body]) -> ([f64; 3], [f64; 3]) {
    bodies
        .iter()
        .fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), b| {
            (
                [0, 1, 2].map(|i| lo[i].min(b.min[i])),
                [0, 1, 2].map(|i| hi[i].max(b.max[i])),
            )
        })
}

/// Whether the boxes round `a` and `b` overlap as seen from above.
pub fn overlap(a: &Body, b: &Body) -> bool {
    [0, 1]
        .iter()
        .all(|&i| a.min[i] < b.max[i] && b.min[i] < a.max[i])
}

/// A bridge: a bar over the whole opening that a loose piece lies in.
#[derive(Debug, PartialEq)]
pub struct Bar {
    pub corner: [f64; 2],
    pub size: [f64; 2],
}

/// The openings that need bridges, each with its bars: `count` bars across every loose piece,
/// upright or lying.
pub fn bridges(
    openings: &[Body],
    loose: &[Body],
    width: f64,
    count: usize,
    lying: bool,
) -> Vec<(String, Vec<Bar>)> {
    // Bars run a little past the opening, so that no sliver stays at its edge.
    const OVERRUN: f64 = 0.5;
    let (across, along) = if lying { (1, 0) } else { (0, 1) };
    let mut all: Vec<(String, Vec<Bar>)> = Vec::new();
    for piece in loose {
        let Some(opening) = openings
            .iter()
            .filter(|o| o.holds(piece))
            .min_by(|a, b| a.area().total_cmp(&b.area()))
        else {
            continue;
        };
        let at = match all.iter().position(|(name, _)| *name == opening.name) {
            Some(at) => at,
            None => {
                all.push((opening.name.clone(), Vec::new()));
                all.len() - 1
            }
        };
        for i in 0..count {
            let share = (i as f64 + 0.5) / count as f64;
            let middle = piece.min[across] + (piece.max[across] - piece.min[across]) * share;
            // The two halves of a B or an 8 share a bar, instead of two that nearly meet.
            let shared = all[at].1.iter().any(|b| {
                let (from, to) = (b.corner[across], b.corner[across] + b.size[across]);
                (middle - (from + to) / 2.0).abs() < width
                    && from >= piece.min[across]
                    && to <= piece.max[across]
            });
            if shared {
                continue;
            }
            let mut bar = Bar {
                corner: [0.0; 2],
                size: [0.0; 2],
            };
            bar.corner[across] = middle - width / 2.0;
            bar.size[across] = width;
            bar.corner[along] = opening.min[along] - OVERRUN;
            bar.size[along] = opening.max[along] - opening.min[along] + 2.0 * OVERRUN;
            all[at].1.push(bar);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(name: &str, min: [f64; 2], max: [f64; 2]) -> Body {
        Body {
            name: name.into(),
            volume: 1.0,
            min: [min[0], min[1], 0.0],
            max: [max[0], max[1], 1.0],
        }
    }

    #[test]
    fn a_piece_is_bridged_across_the_smallest_opening_round_it() {
        let openings = [
            body("ring", [0.0, 0.0], [100.0, 100.0]),
            body("O", [20.0, 20.0], [40.0, 50.0]),
        ];
        let loose = [body("counter", [25.0, 25.0], [35.0, 45.0])];
        let found = bridges(&openings, &loose, 2.0, 1, false);
        assert_eq!(
            found,
            [(
                "O".to_string(),
                vec![Bar {
                    corner: [29.0, 19.5],
                    size: [2.0, 31.0]
                }]
            )]
        );
        let lying = bridges(&openings, &loose, 2.0, 1, true);
        assert_eq!(
            lying[0].1,
            [Bar {
                corner: [19.5, 34.0],
                size: [21.0, 2.0]
            }]
        );
    }

    #[test]
    fn several_bars_spread_evenly_over_the_piece() {
        let found = bridges(
            &[body("O", [0.0, 0.0], [40.0, 40.0])],
            &[body("c", [10.0, 5.0], [30.0, 35.0])],
            1.0,
            2,
            false,
        );
        assert_eq!(
            found[0].1.iter().map(|b| b.corner[0]).collect::<Vec<_>>(),
            [14.5, 24.5]
        );
    }

    #[test]
    fn two_pieces_one_above_the_other_share_a_bar() {
        let loose = [
            body("low", [5.0, 2.0], [15.0, 9.0]),
            body("high", [5.5, 11.0], [13.5, 18.0]),
        ];
        assert_eq!(
            bridges(
                &[body("B", [0.0, 0.0], [20.0, 20.0])],
                &loose,
                1.5,
                1,
                false
            )[0]
            .1
            .len(),
            1
        );
    }
}
