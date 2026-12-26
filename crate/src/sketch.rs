//! What the tools read from a sketch: its plane, and which closed shapes lie inside which.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::common::{PlanError, field};

/// The profiles picked in a dialog, all of one sketch.
#[derive(Debug, PartialEq)]
pub struct Picked {
    pub sketch: Value,
    pub profiles: Vec<usize>,
}

pub fn profiles(params: &Value, key: &'static str) -> Result<Option<Picked>, PlanError> {
    let picks = picks(params, key)?;
    let mut found: Option<Picked> = None;
    for pick in picks {
        let (Some("profile"), Some(sketch), Some(index)) = (
            pick["type"].as_str(),
            pick.get("sketch"),
            pick["index"].as_u64(),
        ) else {
            return Err(field(key, "pick closed shapes of a sketch"));
        };
        let picked = found.get_or_insert_with(|| Picked {
            sketch: sketch.clone(),
            profiles: Vec::new(),
        });
        if picked.sketch != *sketch {
            return Err(field(key, "pick shapes of one sketch only"));
        }
        if !picked.profiles.contains(&(index as usize)) {
            picked.profiles.push(index as usize);
        }
    }
    Ok(found)
}

/// The ids of the sketch curves picked, all of `sketch`.
pub fn curves(params: &Value, key: &'static str, sketch: &Value) -> Result<Vec<String>, PlanError> {
    picks(params, key)?
        .iter()
        .map(|pick| {
            let (Some("external_sketch_curve" | "sketch_curve"), Some(id)) =
                (pick["type"].as_str(), pick["id"].as_str())
            else {
                return Err(field(key, "pick lines or curves of a sketch"));
            };
            if pick.get("sketch") != Some(sketch) {
                return Err(field(key, "pick lines of the outline's sketch"));
            }
            Ok(id.to_string())
        })
        .collect()
}

fn picks<'a>(params: &'a Value, key: &'static str) -> Result<&'a [Value], PlanError> {
    match params.get(key).filter(|v| !v.is_null()) {
        None => Ok(&[]),
        Some(v) => v
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| field(key, "must be a list")),
    }
}

/// A sketch as `sketch.inspect` describes it.
pub struct Sketch {
    /// The height of its plane, which lies parallel to the ground.
    pub z: f64,
    origin: [f64; 3],
    x_dir: [f64; 3],
    y_dir: [f64; 3],
    regions: Vec<Region>,
}

struct Region {
    outer: BTreeSet<String>,
    holes: Vec<BTreeSet<String>>,
    centroid: [f64; 2],
}

impl Sketch {
    pub fn read(inspected: &Value, key: &'static str) -> Result<Self, PlanError> {
        let plane = &inspected["world_plane"];
        let vector = |name: &str| -> Option<[f64; 3]> {
            let v = plane[name].as_array()?;
            Some([
                v.first()?.as_f64()?,
                v.get(1)?.as_f64()?,
                v.get(2)?.as_f64()?,
            ])
        };
        let (Some(origin), Some(x), Some(y)) = (vector("origin"), vector("x_dir"), vector("y_dir"))
        else {
            return Err(field(key, "the sketch has no plane"));
        };
        // The z component of x cross y: 1 when the sketch lies flat and is seen from above.
        if x[0] * y[1] - x[1] * y[0] < 1.0 - 1e-9 {
            return Err(field(
                key,
                "the sketch must lie on the XY plane or on a plane parallel to it",
            ));
        }
        let loop_of = |v: &Value| {
            v.as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| c.as_str().map(str::to_string))
                .collect()
        };
        let regions = inspected["profiles"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| Region {
                outer: loop_of(&p["curves"]),
                holes: p["holes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(loop_of)
                    .collect(),
                centroid: [0, 1].map(|i| p["centroid_sketch"][i].as_f64().unwrap_or(0.0)),
            })
            .collect();
        Ok(Self {
            z: origin[2],
            origin,
            x_dir: x,
            y_dir: y,
            regions,
        })
    }

    pub fn check(&self, picked: &[usize], key: &'static str) -> Result<(), PlanError> {
        if picked.iter().all(|&p| p < self.regions.len()) {
            Ok(())
        } else {
            Err(field(
                key,
                "a picked shape is no longer in the sketch; pick it again",
            ))
        }
    }

    /// The shapes straight inside `profile`: those that fill its holes.
    pub fn inside(&self, profile: usize) -> Vec<usize> {
        let holes = &self.regions[profile].holes;
        (0..self.regions.len())
            .filter(|&i| i != profile && holes.contains(&self.regions[i].outer))
            .collect()
    }

    /// `profile` and everything inside it: together they are its outline, filled.
    pub fn filled(&self, profile: usize) -> Vec<usize> {
        let mut all = vec![profile];
        let mut next = 0;
        while next < all.len() {
            for inner in self.inside(all[next]) {
                if !all.contains(&inner) {
                    all.push(inner);
                }
            }
            next += 1;
        }
        all
    }

    pub fn has_holes(&self, profiles: &[usize]) -> bool {
        profiles.iter().any(|&p| !self.regions[p].holes.is_empty())
    }

    pub fn len(&self) -> usize {
        self.regions.len()
    }

    /// The shapes a text is made of: every one that is not the inside of another.
    pub fn drawn(&self) -> Vec<usize> {
        // A shape inside a shape inside a letter is drawn again, so the depth decides.
        (0..self.len())
            .filter(|&i| self.depth(i).is_multiple_of(2))
            .collect()
    }

    fn depth(&self, mut profile: usize) -> usize {
        let mut depth = 0;
        while let Some(outer) =
            (0..self.len()).find(|&o| o != profile && self.inside(o).contains(&profile))
        {
            profile = outer;
            depth += 1;
            if depth > self.len() {
                break;
            }
        }
        depth
    }

    /// The centre of area of `profile` in the world's x and y.
    pub fn centre(&self, profile: usize) -> [f64; 2] {
        let [u, v] = self.regions[profile].centroid;
        [0, 1].map(|i| self.origin[i] + u * self.x_dir[i] + v * self.y_dir[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A face: outline c1 with the eyes c2 and c3, and a pupil c4 in the eye c3.
    fn face() -> Value {
        json!({
            "world_plane": {"origin": [1.0, 2.0, 3.0], "x_dir": [0.0, 1.0, 0.0], "y_dir": [-1.0, 0.0, 0.0]},
            "profiles": [
                {"curves": ["c1"], "holes": [["c2"], ["c3"]], "centroid_sketch": [4.0, 5.0]},
                {"curves": ["c2"], "holes": [], "centroid_sketch": [0.0, 0.0]},
                {"curves": ["c3"], "holes": [["c4"]], "centroid_sketch": [0.0, 0.0]},
                {"curves": ["c4"], "holes": [], "centroid_sketch": [0.0, 0.0]},
            ],
        })
    }

    #[test]
    fn nesting_is_read_from_the_holes() {
        let s = Sketch::read(&face(), "outline").unwrap();
        assert_eq!(s.inside(0), [1, 2]);
        assert_eq!(s.filled(0), [0, 1, 2, 3]);
        assert_eq!(s.filled(2), [2, 3]);
        assert_eq!(s.drawn(), [0, 3]);
        assert!(s.has_holes(&[2]) && !s.has_holes(&[1, 3]));
    }

    #[test]
    fn a_centre_follows_a_turned_sketch() {
        let s = Sketch::read(&face(), "outline").unwrap();
        assert_eq!((s.z, s.centre(0)), (3.0, [-4.0, 6.0]));
    }

    #[test]
    fn a_sketch_that_does_not_lie_flat_is_refused() {
        for (x, y) in [
            ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            ([1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
        ] {
            let mut standing = face();
            standing["world_plane"]["x_dir"] = json!(x);
            standing["world_plane"]["y_dir"] = json!(y);
            assert!(Sketch::read(&standing, "outline").is_err());
        }
    }

    #[test]
    fn picks_must_come_from_one_sketch() {
        let pick =
            |sketch: u64, index: u64| json!({"type": "profile", "sketch": sketch, "index": index});
        let one = json!({"outline": [pick(2, 0), pick(2, 3), pick(2, 0)]});
        assert_eq!(profiles(&one, "outline").unwrap().unwrap().profiles, [0, 3]);
        assert!(profiles(&json!({"outline": [pick(2, 0), pick(4, 0)]}), "outline").is_err());
        assert!(profiles(&json!({}), "outline").unwrap().is_none());
    }
}
