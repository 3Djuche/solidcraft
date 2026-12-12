//! A drawing view's line of sight and its turn in the paper plane, from the view's paper basis.
//! The basis is paper x and paper y; the view looks along `y × x`.

use cad_values::Vec3;

use crate::det;
use crate::vec_geom::Vec3Geom;

/// Two unit sight directions closer than this (one minus their dot product) are the same view.
const SAME_SIGHT: f64 = 1e-6;

/// The direction a paper basis `(x, y)` looks along: `y × x`.
#[must_use]
pub fn paper_sight(x: Vec3, y: Vec3) -> Vec3 {
    y.cross(x)
}

/// Sight direction and `up` for paper basis `(x, y)` turned anticlockwise by an angle whose sine
/// and cosine are `sin` and `cos`. `up` is `x sin + y cos`, which is paper y at a turn of zero.
#[must_use]
pub fn turned_looking(x: Vec3, y: Vec3, sin: f64, cos: f64) -> (Vec3, Vec3) {
    (paper_sight(x, y), x * sin + y * cos)
}

/// Whether `a` and `b` are the same sight direction.
#[must_use]
pub fn same_sight(a: Vec3, b: Vec3) -> bool {
    a.dot(b) > 1.0 - SAME_SIGHT
}

/// Anticlockwise degrees of paper `y` measured in the basis `(base_x, base_y)`.
#[must_use]
pub fn in_plane_degrees(y: Vec3, base_x: Vec3, base_y: Vec3) -> f64 {
    det::atan2(y.dot(base_x), y.dot(base_y)).to_degrees()
}

/// Turns `v` about the unit `axis` by an angle whose sine and cosine are `sin` and `cos`.
fn turned_about(v: Vec3, axis: Vec3, sin: f64, cos: f64) -> Vec3 {
    v * cos + axis.cross(v) * sin + axis * (axis.dot(v) * (1.0 - cos))
}

/// Sight direction and `up` of a view looking along `direction` with `up` toward the top of the
/// paper, orbited as the model orbits under a drag: `turn` radians about `world_up` (positive when
/// the pointer goes right, so the side facing the viewer turns to the right) and then `tilt` radians
/// about the view's own right (positive when the pointer goes down, so the top tips toward the
/// viewer). Upside down, past a pole, the turn goes the other way so the model still follows the
/// pointer. The `up` returned is a unit at right angles to the unit direction. `None` when the
/// direction or `world_up` is not a direction, or `up` lies along the direction.
#[must_use]
pub fn orbited_looking(
    direction: Vec3,
    up: Vec3,
    world_up: Vec3,
    turn: f64,
    tilt: f64,
) -> Option<(Vec3, Vec3)> {
    if !turn.is_finite() || !tilt.is_finite() {
        return None;
    }
    let sight = direction.normalized()?;
    let up = (up - sight * up.dot(sight)).normalized()?;
    let world_up = world_up.normalized()?;
    let turn = if up.dot(world_up) >= 0.0 { turn } else { -turn };
    let (sin, cos) = det::sin_cos(-turn);
    let (sight, up) = (
        turned_about(sight, world_up, sin, cos),
        turned_about(up, world_up, sin, cos),
    );
    let right = sight.cross(up).normalized()?;
    let (sin, cos) = det::sin_cos(-tilt);
    let (sight, up) = (
        turned_about(sight, right, sin, cos),
        turned_about(up, right, sin, cos),
    );
    let sight = sight.normalized()?;
    let up = (up - sight * up.dot(sight)).normalized()?;
    Some((sight, up))
}

#[cfg(test)]
mod tests {
    use cad_values::Vec3;

    use crate::det;
    use crate::vec_geom::Vec3Geom;

    use super::{in_plane_degrees, orbited_looking, paper_sight, same_sight, turned_looking};

    #[test]
    fn a_quarter_turn_of_the_front_basis_looks_along_y_with_x_up() {
        let (direction, up) = turned_looking(Vec3::X, Vec3::Z, 1.0, 0.0);
        assert_eq!(direction, Vec3::Y);
        assert_eq!(up, Vec3::X);
        assert!(same_sight(paper_sight(Vec3::X, Vec3::Z), direction));
        assert!(!same_sight(direction, Vec3::Z));
        assert_eq!(in_plane_degrees(up, Vec3::X, Vec3::Z), 90.0);

        let (direction, up) = turned_looking(Vec3::X, Vec3::Z, 0.0, 1.0);
        assert_eq!(direction, Vec3::Y);
        assert_eq!(up, Vec3::Z);
        assert_eq!(in_plane_degrees(up, Vec3::X, Vec3::Z), 0.0);
    }

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).len() < 1e-12
    }

    #[test]
    fn no_drag_leaves_the_view_as_it_was() {
        let (direction, up) = orbited_looking(Vec3::Y, Vec3::Z, Vec3::Z, 0.0, 0.0).unwrap();
        assert!(close(direction, Vec3::Y));
        assert!(close(up, Vec3::Z));
    }

    #[test]
    fn a_drag_to_the_right_turns_the_front_view_about_the_up_axis() {
        // A quarter turn right from the front: the side that faced the viewer goes right, so the
        // view now looks from the left, along +x, with z still up.
        let (direction, up) =
            orbited_looking(Vec3::Y, Vec3::Z, Vec3::Z, std::f64::consts::FRAC_PI_2, 0.0).unwrap();
        assert!(close(direction, Vec3::X), "{direction}");
        assert!(close(up, Vec3::Z), "{up}");
    }

    #[test]
    fn a_drag_down_tips_the_top_toward_the_viewer() {
        // A quarter tilt down from the front looks straight down on the top, with +y (away from
        // the front viewer) toward the top of the paper.
        let (direction, up) =
            orbited_looking(Vec3::Y, Vec3::Z, Vec3::Z, 0.0, std::f64::consts::FRAC_PI_2).unwrap();
        assert!(close(direction, -Vec3::Z), "{direction}");
        assert!(close(up, Vec3::Y), "{up}");
    }

    #[test]
    fn up_stays_a_unit_at_right_angles_to_the_sight() {
        let mut direction = Vec3::new(-1.0, 1.0, -1.0);
        let mut up = Vec3::new(-1.0, 1.0, 2.0);
        for step in 0..500 {
            let step = f64::from(step);
            (direction, up) = orbited_looking(
                direction,
                up,
                Vec3::Z,
                0.013 * det::sin(step),
                0.021 * det::cos(step),
            )
            .unwrap();
            assert!((direction.len() - 1.0).abs() < 1e-12);
            assert!((up.len() - 1.0).abs() < 1e-12);
            assert!(direction.dot(up).abs() < 1e-12);
        }
    }

    #[test]
    fn upside_down_a_drag_to_the_right_still_turns_the_near_side_right() {
        // Past the top pole the view is upside down; a turn right must then look from the right
        // side's mirror, as the 3D view does.
        let (direction, up) =
            orbited_looking(Vec3::Y, -Vec3::Z, Vec3::Z, std::f64::consts::FRAC_PI_2, 0.0).unwrap();
        assert!(close(direction, -Vec3::X), "{direction}");
        assert!(close(up, -Vec3::Z), "{up}");
    }

    #[test]
    fn what_is_not_a_view_is_refused() {
        assert!(orbited_looking(Vec3::ZERO, Vec3::Z, Vec3::Z, 0.1, 0.1).is_none());
        assert!(orbited_looking(Vec3::Y, Vec3::Y, Vec3::Z, 0.1, 0.1).is_none());
        assert!(orbited_looking(Vec3::Y, Vec3::Z, Vec3::Z, f64::NAN, 0.1).is_none());
        assert!(orbited_looking(Vec3::Y, Vec3::Z, Vec3::ZERO, 0.1, 0.1).is_none());
    }
}
