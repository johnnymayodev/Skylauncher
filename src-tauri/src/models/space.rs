//! Turning, moving and sizing things in space.

pub type Point = [f32; 3];

/// Where something is and how it's turned, compared to what it's attached to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub position: Point,
    /// As a quaternion, with the real part last.
    pub turn: [f32; 4],
    pub size: Point,
}

/// Three directions, and then the position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform(pub [Point; 4]);

impl Transform {
    /// Turned around the first, then the second and then the third axis, and then moved.
    pub fn turned(by: Point, position: Point) -> Self {
        let around = |axis: usize| {
            let (sin, cos) = (by[axis] / 2.0).sin_cos();
            let mut turn = [0.0, 0.0, 0.0, cos];
            turn[axis] = sin;
            Self::from(Place {
                position: [0.0; 3],
                turn,
                size: [1.0; 3],
            })
        };
        let mut all = around(0).then(&around(1)).then(&around(2));
        all.0[3] = position;
        all
    }

    /// Does this first and then `next`.
    pub fn then(&self, next: &Self) -> Self {
        Self(std::array::from_fn(|row| {
            let turned = next.turn(self.0[row]);
            if row == 3 {
                add(turned, next.0[3])
            } else {
                turned
            }
        }))
    }

    pub fn turn(&self, [x, y, z]: Point) -> Point {
        std::array::from_fn(|i| x * self.0[0][i] + y * self.0[1][i] + z * self.0[2][i])
    }

    pub fn apply(&self, point: Point) -> Point {
        add(self.turn(point), self.0[3])
    }
}

impl From<Place> for Transform {
    fn from(place: Place) -> Self {
        let length = place.turn.iter().map(|it| it * it).sum::<f32>().sqrt();
        let [x, y, z, w] = if length > 0.0 {
            place.turn.map(|it| it / length)
        } else {
            [0.0, 0.0, 0.0, 1.0]
        };
        let directions = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y + z * w),
                2.0 * (x * z - y * w),
            ],
            [
                2.0 * (x * y - z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z + x * w),
            ],
            [
                2.0 * (x * z + y * w),
                2.0 * (y * z - x * w),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        let sized = |i: usize| directions[i].map(|it| it * place.size[i]);
        Self([sized(0), sized(1), sized(2), place.position])
    }
}

pub fn add(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] + b[i])
}

pub fn scale(point: Point, by: f32) -> Point {
    point.map(|it| it * by)
}

pub fn dot(a: Point, b: Point) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// With a length of one, or as it was if it has none.
pub fn normal(point: Point) -> Point {
    let length = dot(point, point).sqrt();
    if length > 0.0 {
        scale(point, 1.0 / length)
    } else {
        point
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_sizes_and_moves_in_that_order() {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let arm = Transform::from(Place {
            position: [10.0, 0.0, 0.0],
            // A quarter turn around the third axis.
            turn: [0.0, 0.0, half, half],
            size: [2.0, 1.0, 1.0],
        });
        let close = |a: Point, b: Point| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
        assert!(close(arm.apply([1.0, 0.0, 0.0]), [10.0, 2.0, 0.0]));
        let hand = Transform([
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
        ]);
        assert!(close(hand.then(&arm).apply([0.0; 3]), [10.0, 2.0, 0.0]));

        let quarter = std::f32::consts::FRAC_PI_2;
        let item = Transform::turned([quarter, quarter, 0.0], [5.0, 0.0, 0.0]);
        // The second axis goes to the third, and from there to the first.
        assert!(close(item.apply([0.0, 1.0, 0.0]), [6.0, 0.0, 0.0]));
    }
}
