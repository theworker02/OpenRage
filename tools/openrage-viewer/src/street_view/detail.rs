//! Procedural street furniture and car bodywork, in metres.
use super::*;

// Loft chamfered body sections. The last sedan had the aerodynamics of a filing cabinet.
fn ring(rear: f32, nose: f32, w: f32, z: f32, r: f32) -> [Vec3; 8] {
    [
        (nose, -w + r),
        (nose, w - r),
        (nose - r, w),
        (rear + r, w),
        (rear, w - r),
        (rear, -w + r),
        (rear + r, -w),
        (nose - r, -w),
    ]
    .map(|(x, y)| Vec3::new(x, y, z))
}
impl Model {
    fn belt(&mut self, a: [Vec3; 8], b: [Vec3; 8], color: Color) {
        for i in 0..8 {
            let j = (i + 1) % 8;
            self.face(&[a[i], a[j], b[j], b[i]], color);
        }
    }
    pub(super) fn car(
        &mut self,
        paint: Color,
        police: bool,
        flash: bool,
        braking: bool,
        wheel_angle: f32,
    ) {
        let silver = [0.66, 0.74, 0.79];
        let dark = [0.008, 0.012, 0.02];
        self.solid(
            [-0.14, -0.08, 0.043],
            [4.6, 2.16, 0.012],
            [0.023, 0.035, 0.054],
            16,
            1.,
            Quat::IDENTITY,
        );
        let sill = ring(-2.03, 2.01, 0.85, 0.22, 0.19);
        let bumper = ring(-2.19, 2.18, 0.94, 0.46, 0.26);
        let hip = ring(-2.13, 2.12, 0.93, 0.79, 0.22);
        let hood = ring(-2.02, 1.91, 0.86, 0.92, 0.23);
        self.belt(sill, bumper, INK);
        self.belt(bumper, hip, paint);
        self.belt(hip, hood, paint.map(|v| v * 1.21));
        self.face(&hood, paint);
        let base = ring(-1.63, 1.18, 0.84, 0.923, 0.13);
        let top = ring(-1.02, 0.48, 0.67, 1.43, 0.12);
        self.belt(base, top, GLASS);
        let roof = ring(-0.96, 0.42, 0.61, 1.5, 0.15);
        self.belt(top, roof, paint);
        self.face(&roof, paint);
        for side in [-1., 1.] {
            let sy = side * 0.86;
            for (x, dx) in [(-1.48, 0.55_f32), (-0.27, 0.), (1.03, -0.65)] {
                let q = Quat::from_rotation_y(dx.atan2(0.51)) * Quat::from_rotation_x(side * 0.24);
                self.solid(
                    [x + dx * 0.5, side * 0.759, 1.18],
                    [0.094, 0.06, dx.hypot(0.51)],
                    paint,
                    4,
                    1.,
                    q,
                );
            }
            self.block([-0.18, sy, 0.92], [2.33, 0.043, 0.047], silver);
            self.block([0., side * 0.945, 0.39], [1.83, 0.055, 0.09], dark);
            if police {
                self.block([0., side * 0.944, 0.63], [1.84, 0.036, 0.34], WHITE);
            }
            for x in [-0.72, 0.07] {
                self.block([x, side * 0.97, 0.759], [0.23, 0.03, 0.043], silver);
            }
            self.block([0.74, side * 0.951, 1.003], [0.2, 0.24, 0.103], paint);
            self.block(
                [2.14, side * 0.5, 0.716],
                [0.07, 0.38, 0.124],
                [2.7, 2.4, 1.72],
            );
            self.block(
                [-2.16, side * 0.483, 0.713],
                [0.061, 0.416, 0.16],
                if braking {
                    [4., 0.026, 0.015]
                } else {
                    [0.56, 0.012, 0.009]
                },
            );
            for x in [-1.37, 1.37] {
                let tilt = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
                for (radius, offset, color) in [
                    (0.844, 0.932, dark),
                    (0.728, 0.972, INK),
                    (0.52, 0.994, silver),
                    (0.439, 1.008, STEEL),
                    (0.143, 1.022, INK),
                ] {
                    self.solid(
                        [x, side * offset, 0.384],
                        [radius, radius, 0.043],
                        color,
                        16,
                        1.,
                        tilt,
                    );
                }
                for i in 0..5 {
                    self.solid(
                        [x, side * 1.022, 0.384],
                        [0.042, 0.022, 0.46],
                        silver,
                        4,
                        1.,
                        Quat::from_rotation_y(wheel_angle + i as f32 * std::f32::consts::PI / 5.),
                    );
                }
            }
            if police {
                self.block(
                    [-0.29, side * 0.4, 1.655],
                    [0.29, 0.38, 0.16],
                    if (side > 0.) == flash {
                        [4., 0.01, 0.01]
                    } else {
                        [0.01, 0.26, 4.]
                    },
                );
            }
        }
        self.block([2.166, 0., 0.59], [0.056, 0.59, 0.225], INK);
        for z in [0.52, 0.59, 0.66] {
            self.block([2.2, 0., z], [0.018, 0.55, 0.02], silver);
        }
        self.block([-2.182, 0., 0.564], [0.04, 0.41, 0.166], WHITE);
        if police {
            self.block([-0.29, 0., 1.54], [0.32, 1.26, 0.082], STEEL);
            self.block([-0.29, 0., 1.618], [0.28, 0.405, 0.117], WHITE);
            self.solid(
                [-0.87, 0., 1.704],
                [0.056, 0.056, 0.47],
                INK,
                6,
                0.28,
                Quat::from_rotation_y(-0.38),
            );
        }
    }
    pub(super) fn canopy(&mut self, x: f32, y: f32) {
        let seed = (x * 0.45 + y).sin();
        for (dx, dy, z, r, color) in [
            (0., 0., 2.44, 2.68, [0.034, 0.216, 0.152]),
            (-0.65, 0.27, 2.96, 1.85, [0.109, 0.425, 0.224]),
            (0.49, -0.46, 2.86, 1.93, [0.066, 0.323, 0.151]),
            (0.32, 0.52, 3.3, 1.67, [0.215, 0.542, 0.162]),
            (-0.12, 0., 3.65, 1.62, [0.317, 0.655, 0.217]),
        ] {
            let center = Vec3::new(x + dx, y + dy, z + seed * 0.35);
            let ring = |elevation: f32| -> [Vec3; 10] {
                std::array::from_fn(|i| {
                    let angle = i as f32 * std::f32::consts::TAU / 10. + seed;
                    let jitter = 1. + 0.13 * (angle * 7. + z * 12. + elevation * 4.).sin();
                    let radius = elevation.cos() * r * 0.54 * jitter;
                    center
                        + Vec3::new(
                            angle.cos() * radius,
                            angle.sin() * radius,
                            elevation.sin() * 0.94 * jitter,
                        )
                })
            };
            let mut lower = ring(-1.55);
            for angle in [-0.65, 0., 0.71, 1.55] {
                let upper = ring(angle);
                for i in 0..10 {
                    let j = (i + 1) % 10;
                    let tint = color.map(|v| v * (0.88 + 0.17 * (i as f32 * 4. + seed).cos()));
                    self.face(&[lower[i], lower[j], upper[j]], tint);
                    self.face(&[lower[i], upper[j], upper[i]], tint);
                }
                lower = upper;
            }
        }
    }
    pub(super) fn pavement(&mut self, length: f32, edge: f32, side: f32) {
        let curb = edge + side * 0.08;
        self.block(
            [length / 2., curb, 0.084],
            [length - 4., 0.16, 0.064],
            [0.82, 0.8, 0.69],
        );
        for stripe in [0.53, 1.37] {
            self.block(
                [length * 0.5, edge - side * stripe, 0.004],
                [length - 4., 0.18, 0.006],
                [0.079, 0.103, 0.13],
            );
        }
        for n in (3..length as usize)
            .step_by(2)
            .take_while(|n| (*n as f32) < length - 2.)
        {
            self.block(
                [n as f32, edge + side * 1.07, 0.09],
                [0.026, 2.1, 0.008],
                STEEL,
            );
        }
        for n in (12..length as usize)
            .step_by(18)
            .take_while(|n| (*n as f32) < length - 6.)
        {
            let x = n as f32;
            let y = edge + side * 1.94;
            self.solid(
                [x, y, 2.38],
                [0.17, 0.17, 4.7],
                INK,
                8,
                0.61,
                Quat::IDENTITY,
            );
            self.block([x, y - side * 0.7, 4.7], [0.095, 1.48, 0.1], STEEL);
            self.block([x, y - side * 1.4, 4.66], [0.63, 0.36, 0.18], INK);
            self.block(
                [x, y - side * 1.4, 4.55],
                [0.56, 0.32, 0.055],
                [2., 1.7, 0.83],
            );
            self.solid(
                [x, y, 0.38],
                [0.32, 0.32, 0.67],
                STEEL,
                8,
                0.74,
                Quat::IDENTITY,
            );
            self.block([x, edge - side * 0.38, 0.024], [0.78, 0.33, 0.03], INK);
            for k in -3..=3 {
                self.block(
                    [x + k as f32 * 0.1, edge - side * 0.38, 0.044],
                    [0.039, 0.32, 0.01],
                    STEEL,
                );
            }
        }
    }
}

impl Model {
    pub(super) fn shop(&mut self, i: usize, h: f32) {
        let accent = [
            [0.08, 0.55, 0.53],
            [0.91, 0.27, 0.12],
            [0.95, 0.65, 0.19],
            [0.19, 0.34, 0.67],
        ][i % 4];
        let x = 0.;
        let stucco = if i % 2 == 0 {
            [0.87, 0.71, 0.51]
        } else {
            [0.67, 0.59, 0.48]
        };
        self.block([x, 6., 0.02], [8., 4., 0.14], [0.55, 0.5, 0.42]);
        self.block(
            [x, 11.8, h / 2.],
            [
                openrage_runtime::Building::WIDTH,
                openrage_runtime::Building::DEPTH,
                h,
            ],
            stucco,
        );
        self.block([x, 11.8, h], [8.05, 8.2, 0.28], WHITE);
        self.block([x, 11.8, h + 0.16], [7.42, 7.6, 0.07], STEEL);
        self.block([x + 1., 11.5, h + 0.57], [2., 1.5, 0.82], WHITE);
        self.solid(
            [x + 1., 11.5, h + 1.],
            [1.2, 1.2, 0.12],
            INK,
            12,
            1.,
            Quat::IDENTITY,
        );
        self.block([x, 7.68, 3.09], [7.9, 0.33, 0.44], accent);
        for n in 0..5 {
            let dx = x - 3. + n as f32 * 1.5;
            self.block([dx, 7.73, 1.42], [1.42, 0.17, 2.52], GLASS);
            self.block([dx, 7.62, 2.04], [1.44, 0.05, 0.075], WHITE);
            self.block([dx, 7.63, 0.42], [1.41, 0.07, 0.14], accent);
            for level in 0..((h - 3.) / 2.87).floor() as usize {
                let z = 4.88 + level as f32 * 2.87;
                self.block([dx, 7.72, z], [1.18, 0.19, 1.88], WHITE);
                self.block([dx, 7.6, z], [0.99, 0.1, 1.66], GLASS);
                self.block([dx, 7.53, z], [0.055, 0.11, 1.7], WHITE);
                self.block([dx, 7.53, z + 0.19], [1.06, 0.12, 0.07], WHITE);
                self.block([dx, 7.52, z - 0.97], [1.37, 0.4, 0.13], WHITE);
            }
        }
        for n in 0..19 {
            let color = if n % 2 == 0 { accent } else { WHITE };
            self.solid(
                [x - 3.6 + 0.4 * n as f32, 7., 2.65],
                [0.4, 1.57, 0.13],
                color,
                4,
                1.,
                Quat::from_rotation_x(0.34),
            );
            self.block(
                [x - 3.6 + 0.4 * n as f32, 6.26, 2.29],
                [0.4, 0.08, 0.24],
                color,
            );
        }
        // Tiny sidewalk tables. Nobody ordered a side of vehicular manslaughter.
        for dx in [-1.8, 1.8] {
            self.solid(
                [x + dx, 5.43, 0.48],
                [0.12, 0.12, 0.84],
                INK,
                7,
                1.,
                Quat::IDENTITY,
            );
            self.solid(
                [x + dx, 5.43, 0.91],
                [1.08, 1.08, 0.095],
                WHITE,
                12,
                1.,
                Quat::IDENTITY,
            );
            for offset in [-0.87, 0.87] {
                self.block([x + dx + offset, 5.43, 0.36], [0.45, 0.5, 0.56], accent);
                self.block(
                    [x + dx + offset * 1.2, 5.43, 0.8],
                    [0.095, 0.5, 0.5],
                    accent,
                );
            }
        }
        for side in [-1., 1.] {
            self.block([x + side * 3.5, 6.33, 0.41], [0.65, 0.72, 0.77], accent);
            self.solid(
                [x + side * 3.5, 6.33, 1.03],
                [0.97, 0.92, 0.64],
                [0.16, 0.47, 0.19],
                9,
                0.62,
                Quat::IDENTITY,
            );
        }
    }
}
