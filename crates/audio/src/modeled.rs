//! Eight decaying modes per struck/plucked note, plus a filtered exciter.
//! The synth owns the gate, final amplitude, filter and FX. These are models,
//! not sampled instruments. All state is local to a voice; no audio-thread I/O.
use dawwny_core::VoiceModel;
use std::f32::consts::{FRAC_PI_2, TAU};

#[derive(Clone, Copy, Debug, Default)]
// Keep equal fields adjacent so all eight modes can advance together.
struct Modes {
    phase: [f32; 8],
    ratio: [f32; 8],
    gain: [f32; 8],
    decay: [f32; 8],
}

// Fold a cycle to [-pi/2, pi/2], then evaluate sin there. Phase 0.25 is
// the positive-going zero crossing. Avoids eight trig calls per sample.
#[inline]
fn wave(phase: f32) -> f32 {
    let x = FRAC_PI_2 * (1.0 - (4.0 * phase - 2.0).abs());
    let y = x * x;
    x * (1.0
        + y * (-0.166_666_67
            + y * (0.008_333_334 + y * (-0.000_198_412_7 + y * (2.755_732e-6 - y * 2.505_211e-8)))))
}

#[inline]
fn advance(phase: &mut f32, step: f32) {
    *phase += step;
    if *phase >= 1.0 {
        *phase -= 1.0;
    }
}

#[inline]
fn fall(value: &mut f32, factor: f32) {
    *value *= factor;
    if value.abs() < 1e-12 {
        *value = 0.0;
    }
}

impl Modes {
    #[inline]
    fn next(&mut self, step: f32) -> [f32; 8] {
        let mut out = [0.0; 8];
        for (i, value) in out.iter_mut().enumerate() {
            // Fade a partial before it crosses Nyquist. Clamping also
            // keeps the stored phase within one cycle at extreme pitches.
            let delta = (step * self.ratio[i]).min(0.49);
            let edge = ((0.49 - delta) * 20.0).min(1.0);
            *value = wave(self.phase[i]) * self.gain[i] * edge;
            advance(&mut self.phase[i], delta);
            fall(&mut self.gain[i], self.decay[i]);
        }
        out
    }
}

// Multiples of the played fundamental, relative strengths, and time
// constants in seconds. A zero lifetime means a continually excited mode.
struct Body {
    ratios: [f32; 8],
    levels: [f32; 8],
    lives: [f32; 8],
    // high-pass Hz, low-pass Hz, level, lifetime
    exciter: [f32; 4],
}

fn body(model: VoiceModel) -> Body {
    match model {
        // Slightly stretched upper strings, a quiet companion string and
        // a low-passed hammer. The strongest mode is always exactly in tune.
        VoiceModel::Felt => Body {
            ratios: [1., 2.0003, 3.001, 4.003, 5.007, 7.018, 10.055, 1.0011],
            levels: [0.478, 0.176, 0.18, 0.14, 0.094, 0.144, 0.093, 0.139],
            lives: [2.96, 0.84, 0.61, 0.203, 0.129, 0.093, 0.062, 1.41],
            exciter: [142., 1900., 0.44, 0.024],
        },
        // A shorter, stiffer string and harder hammer than the felt model.
        // A faster beating second string decays before the main course.
        VoiceModel::Upright => Body {
            ratios: [1., 2.0006, 3.003, 4.008, 5.016, 6.027, 9.093, 1.0024],
            levels: [0.491, 0.245, 0.179, 0.163, 0.105, 0.125, 0.11, 0.117],
            lives: [1.73, 0.76, 0.364, 0.217, 0.152, 0.095, 0.072, 0.728],
            exciter: [316., 3230., 0.359, 0.017],
        },
        // A pickup emphasizes the second harmonic; inharmonic tine modes
        // ring at the strike, then leave a long and much cleaner sustain.
        VoiceModel::Tine => Body {
            ratios: [1., 2., 3., 4., 6.267, 8.52, 12.22, 17.54],
            levels: [0.685, 0.26, 0.136, 0.052, 0.221, 0.046, 0.031, 0.035],
            lives: [2.85, 0.64, 0.235, 0.145, 0.17, 0.08, 0.045, 0.031],
            exciter: [920., 5100., 0.085, 0.009],
        },
        VoiceModel::Nylon => Body {
            ratios: [1., 2.0002, 3.0007, 4.002, 5.004, 6.007, 8.015, 11.04],
            levels: [0.617, 0.384, 0.273, 0.10, -0.168, -0.129, -0.088, 0.075],
            lives: [1.14, 0.51, 0.29, 0.22, 0.16, 0.11, 0.081, 0.033],
            exciter: [240., 3320., 0.66, 0.025],
        },
        VoiceModel::Steel => Body {
            ratios: [1., 2.0005, 3.002, 4.005, 5.01, 7.027, 10.08, 14.22],
            levels: [0.552, 0.344, 0.157, 0.219, 0.087, -0.071, -0.089, 0.059],
            lives: [1.38, 0.78, 0.55, 0.43, 0.28, 0.23, 0.17, 0.089],
            exciter: [1450., 5710., 0.45, 0.015],
        },
        VoiceModel::FingerBass => Body {
            ratios: [1., 2.0002, 3.001, 4.002, 5.005, 7.014, 9.03, 13.12],
            levels: [0.665, 0.48, 0.294, 0.118, -0.071, -0.103, -0.067, 0.037],
            lives: [1.87, 1.43, 0.73, 0.32, 0.16, 0.103, 0.06, 0.045],
            exciter: [340., 2950., 0.48, 0.012],
        },
        VoiceModel::Glass => Body {
            ratios: [1., 2.704, 4.53, 5.96, 7.29, 9.18, 11.38, 14.74],
            levels: [0.68, 0.301, 0.134, 0.093, 0.095, 0.038, 0.022, 0.014],
            lives: [2.71, 1.42, 0.86, 0.45, 0.31, 0.21, 0.11, 0.06],
            exciter: [2200., 11000., 0.16, 0.006],
        },
        VoiceModel::Reed => Body {
            ratios: [1., 2., 3., 4., 5., 6., 7., 9.],
            levels: [0.703, 0.035, 0.283, 0.041, 0.163, 0.026, 0.071, 0.039],
            lives: [0.; 8],
            exciter: [830., 4700., 0.061, 0.],
        },
        VoiceModel::Bow => Body {
            // Faint companion strings either side of the centered root.
            ratios: [1., 2., 3., 4., 5., 7., 0.9984, 1.0016],
            levels: [0.546, 0.255, 0.175, 0.146, 0.093, 0.072, 0.083, 0.083],
            lives: [0.; 8],
            exciter: [990., 6300., 0.041, 0.],
        },
        VoiceModel::Kit | VoiceModel::BrushKit => {
            unreachable!("Drums use a pitched body and a separate exciter")
        }
    }
}

// The kit's ratios are in Hz; its gate is still controlled by the MIDI note.
// A short shared bend is applied to drumheads, not to metal or noise.
fn drum(note: u8) -> (Body, f32, f32) {
    let mut shell = Body {
        ratios: [0.; 8],
        levels: [0.; 8],
        lives: [0.; 8],
        exciter: [0.; 4],
    };
    let mut sweep = (0.0, 0.0);
    match note {
        35 | 36 => {
            let base = if note == 35 { 46.0 } else { 54.0 };
            shell.ratios[..3].copy_from_slice(&[base, base * 1.94, 173.0]);
            shell.levels[..3].copy_from_slice(&[1.14, 0.32, 0.19]);
            shell.lives[..3].copy_from_slice(&[0.141, 0.042, 0.017]);
            shell.exciter = [1100., 6500., 0.43, 0.006];
            sweep = (1.94, 0.019);
        }
        38 | 40 => {
            let base = if note == 38 { 184.0 } else { 215.0 };
            shell.ratios[..4].copy_from_slice(&[base, base * 1.79, base * 2.28, 913.]);
            shell.levels[..4].copy_from_slice(&[0.555, 0.29, 0.174, 0.115]);
            shell.lives[..4].copy_from_slice(&[0.075, 0.043, 0.028, 0.019]);
            shell.exciter = [1050., 6320., 1.32, if note == 38 { 0.089 } else { 0.058 }];
            sweep = (0.19, 0.016);
        }
        37 => {
            shell.ratios[..3].copy_from_slice(&[493., 1261., 2113.]);
            shell.levels[..3].copy_from_slice(&[0.32, 0.26, 0.195]);
            shell.lives[..3].copy_from_slice(&[0.019, 0.01539, 0.012]);
            shell.exciter = [1200., 8430., 1.49, 0.011];
        }
        56 | 75 | 76 | 77 => {
            let base = match note {
                56 => 511.,
                75 => 1930.,
                76 => 848.,
                _ => 608.,
            };
            shell.ratios[..3].copy_from_slice(&[base, base * 1.508, base * 2.43]);
            shell.levels[..3].copy_from_slice(&[0.51, 0.49, 0.205]);
            let life = if note == 56 { 0.105 } else { 0.035 };
            shell.lives[..3].copy_from_slice(&[life, life * 0.81, 0.012]);
            shell.exciter = [1100., 9100., 0.46, 0.01];
            if note == 56 {
                shell.ratios[3] = 2440.;
                shell.levels[3] = 0.17;
                shell.lives[3] = 0.049;
                shell.exciter = [991., 8620., 0.8, 0.017];
            }
        }
        39 => shell.exciter = [620., 3050., 3.26, 0.083],
        42 | 44 | 46 | 49 | 51 | 52 | 53 | 55 | 57 | 59 => {
            let (pitch, life, noise) = match note {
                42 => (1., 0.054, 1.89),
                44 => (0.88, 0.034, 1.6),
                46 => (1., 0.206, 1.39),
                49 => (0.72, 0.6, 1.21),
                51 => (0.54, 0.59, 0.61),
                52 => (0.61, 0.42, 1.35),
                53 => (0.43, 0.68, 0.24),
                55 => (0.93, 0.25, 1.24),
                57 => (0.65, 0.74, 1.14),
                _ => (0.47, 0.78, 0.56),
            };
            shell.ratios =
                [3230., 4093., 5267., 6141., 7279., 8297., 9661., 11547.].map(|x| x * pitch);
            let metal = match note {
                51 | 59 => 0.135,
                53 => 0.207,
                _ => 0.051,
            };
            shell.levels = [1., 0.84, 0.73, 0.93, 0.66, 0.53, 0.47, 0.38].map(|x| x * metal);
            shell.lives = [1., 0.93, 0.68, 0.75, 0.84, 0.51, 0.63, 0.44].map(|x| x * life);
            shell.exciter = [4260. * pitch, 11500., noise, life * 0.8];
            if note > 46 {
                // Suspended metal rings in clusters. The struck bell has
                // a clearer center; the diffuse wash builds behind it.
                let ride = matches!(note, 51 | 53 | 59);
                let scale = if note == 53 { 1.0 } else { pitch / 0.71 };
                shell.ratios =
                    [1056., 1655., 2095., 2753., 2863., 2891., 3295., 4060.].map(|x| x * scale);
                let level = match note {
                    51 | 59 => 0.069,
                    53 => 0.115,
                    _ => 0.055,
                };
                shell.levels = [0.5, 0.7, 0.65, 0.79, 1., 0.79, 0.52, 0.46].map(|x| x * level);
                shell.lives = [0.48, 0.55, 0.76, 0.92, 0.87, 0.91, 0.57, 0.29].map(|x| x * life);
                let high = match note {
                    51 | 59 => 4280.,
                    52 => 3190.,
                    53 => 8100.,
                    55 => 8610.,
                    _ => 6260.,
                };
                shell.exciter = [
                    if ride { 870. } else { 1440. },
                    high,
                    noise * 1.11,
                    life * 1.15,
                ];
            }
        }
        54 => {
            // Paired small jingles with a short tambourine head.
            shell.ratios = [202., 2716., 2773., 4361., 4987., 5510., 6802., 8516.];
            shell.levels = [0.31, 0.17, 0.12, 0.11, 0.13, 0.093, 0.076, 0.052];
            shell.lives = [0.048, 0.072, 0.101, 0.092, 0.086, 0.064, 0.051, 0.062];
            shell.exciter = [2250., 12200., 1.08, 0.069];
        }
        58 => {
            shell.ratios[..3].copy_from_slice(&[1013., 1786., 2504.]);
            shell.levels[..3].copy_from_slice(&[0.165, 0.196, 0.282]);
            shell.lives[..3].copy_from_slice(&[0.23, 0.18, 0.16]);
            shell.exciter = [1150., 7320., 1.42, 0.189];
            sweep = (0.4, 0.09);
        }
        60..=66 => {
            // Bongos, congas and timbales: shell, skin, edge and a
            // shorter contact noise for the hand-muted articulation.
            let (base, life, strike) = match note {
                60 => (414., 0.045, 1.09),
                61 => (337., 0.058, 0.83),
                62 => (286., 0.024, 1.21),
                63 => (261., 0.103, 0.66),
                64 => (202., 0.131, 0.63),
                65 => (317., 0.102, 1.12),
                _ => (245., 0.169, 1.06),
            };
            shell.ratios = [1., 1.56, 2.03, 2.44, 3.15, 4.72, 6.18, 8.35].map(|x| x * base);
            shell.levels = [0.68, 0.28, 0.176, 0.09, 0.066, 0.061, 0.042, 0.037];
            shell.lives = [1., 0.72, 0.37, 0.33, 0.28, 0.19, 0.16, 0.13].map(|x| x * life);
            shell.exciter = [927., 7690., strike, if note >= 65 { 0.041 } else { 0.017 }];
            if note >= 65 {
                shell.levels = [0.33, 0.36, 0.41, 0.28, 0.24, 0.27, 0.26, 0.185];
                shell.lives = [0.79, 0.62, 1., 0.83, 0.54, 0.49, 0.35, 0.37].map(|x| x * life);
            }
            if note == 60 || note == 62 {
                shell.levels = [0.245, 0.21, 0.43, 0.285, 0.186, 0.107, 0.092, 0.054];
            }
            sweep = (if note >= 65 { 0.11 } else { 0.24 }, 0.012);
        }
        67 | 68 | 80 | 81 => {
            let (base, life) = match note {
                67 => (1103., 0.089),
                68 => (827., 0.123),
                80 => (2262., 0.03),
                _ => (2262., 0.807),
            };
            shell.ratios = [1., 1.57, 2.08, 2.71, 3.42, 4.36, 5.81, 6.34].map(|x| x * base);
            shell.levels = if note >= 80 {
                [0.083, 0.098, 0.157, 0.171, 0.138, 0.097, 0.077, 0.063]
            } else {
                [0.319, 0.265, 0.123, 0.089, 0.171, 0.147, 0.13, 0.09]
            };
            shell.lives = [1., 0.93, 0.67, 0.88, 0.69, 0.71, 0.47, 0.51].map(|x| x * life);
            shell.exciter = [1780., 14670., 0.78, 0.011];
        }
        69 => shell.exciter = [2760., 11900., 1.84, 0.076],
        70 | 82 => shell.exciter = [1910., 9400., 1.65, 0.047],
        71 | 72 => {
            let life = if note == 71 { 0.055 } else { 0.28 };
            shell.ratios[..2].copy_from_slice(&[2190., 4380.]);
            shell.levels[..2].copy_from_slice(&[0.34, 0.054]);
            shell.lives[..2].copy_from_slice(&[life, life * 0.55]);
            shell.exciter = [1680., 8860., 0.22, life];
            sweep = (-0.19, 0.024);
        }
        73 | 74 => {
            let life = if note == 73 { 0.071 } else { 0.232 };
            shell.ratios[..3].copy_from_slice(&[532., 896., 1760.]);
            shell.levels[..3].copy_from_slice(&[0.215, 0.176, 0.129]);
            shell.lives[..3].copy_from_slice(&[life, life * 0.79, life * 0.69]);
            shell.exciter = [430., 5960., 1.83, life];
        }
        78 | 79 => {
            let life = if note == 78 { 0.058 } else { 0.144 };
            shell.ratios[..3].copy_from_slice(&[481., 962., 1454.]);
            shell.levels[..3].copy_from_slice(&[0.56, 0.28, 0.073]);
            shell.lives[..3].copy_from_slice(&[life, life, life * 0.68]);
            shell.exciter = [380., 2300., 0.31, life * 0.38];
            sweep = (if note == 78 { 0.83 } else { -0.62 }, 0.085);
        }
        _ => {
            let base = match note {
                41 => 85.,
                43 => 106.,
                45 => 122.,
                47 => 140.,
                48 => 159.,
                50 => 179.,

                _ => 104. * 2.0_f32.powf((note as f32 - 40.) / 24.),
            };
            shell.ratios[..4].copy_from_slice(&[base, base * 1.57, base * 2.11, base * 2.83]);
            shell.levels[..4].copy_from_slice(&[0.79, 0.315, 0.179, 0.096]);
            shell.lives[..4].copy_from_slice(&[0.146, 0.082, 0.052, 0.031]);
            shell.exciter = [670., 6900., 0.41, 0.014];
            sweep = (0.275, 0.026);
        }
    }
    (shell, sweep.0, sweep.1)
}

// A small jazz kit: muted beater, softer shell impacts, higher drum heads
// and a brush gliding over the snare wires instead of a stick crack.
// Auxiliary percussion retains its General MIDI mapping.
fn brush_drum(note: u8) -> (Body, f32, f32) {
    let (mut shell, mut bend, mut time) = drum(note);
    match note {
        35 | 36 => {
            shell.ratios = shell.ratios.map(|x| x * 1.19);
            shell.levels[..3].copy_from_slice(&[1.03, 0.437, 0.216]);
            shell.lives[..3].copy_from_slice(&[0.112, 0.053, 0.023]);
            shell.exciter = [168., 2280., 0.42, 0.013];
            bend = 0.79;
            time = 0.022;
        }
        38 | 40 => {
            let base = if note == 38 { 198. } else { 226. };
            shell.ratios = [1., 1.56, 2.12, 2.72, 3.34, 4.49, 5.7, 7.9].map(|x| x * base);
            shell.levels = [0.348, 0.176, 0.129, 0.098, 0.069, 0.054, 0.042, 0.026];
            shell.lives = [0.051, 0.035, 0.037, 0.031, 0.028, 0.024, 0.022, 0.019];
            shell.exciter = if note == 38 {
                shell.levels = shell.levels.map(|level| level * 0.61);
                [790., 6670., 1.35, 0.063]
            } else {
                // The wire fan stays in contact. There is little attack
                // from the shell itself; most energy is in the moving bristles.
                shell.levels = shell.levels.map(|level| level * 0.094);
                [910., 8190., 1.15, 0.276]
            };
            bend = 0.098;
            time = 0.021;
        }
        41 | 43 | 45 | 47 | 48 | 50 => {
            shell.ratios = shell.ratios.map(|x| x * 1.15);
            shell.levels = shell.levels.map(|x| x * 0.82);
            shell.exciter = [557., 4190., 1.12, 0.037];
            bend = 0.147;
        }
        42 | 44 | 46 | 49 | 51 | 52 | 53 | 55 | 57 | 59 => {
            shell.ratios = shell.ratios.map(|x| x * 0.835);
            shell.levels = shell.levels.map(|x| x * 0.65);
            shell.exciter[0] *= 0.71;
            shell.exciter[1] *= 0.85;
            shell.exciter[2] *= 0.85;
            shell.exciter[3] *= 1.18;
        }
        _ => {}
    }
    (shell, bend, time)
}

// Broadband stick-slip excitation under the individually tuned string modes.
// Subtract the fundamental of a discontinuity-corrected ramp to avoid
// boosting the same low partial twice. Fade before the second harmonic folds.
fn string_edge(phase: f32, step: f32) -> f32 {
    let p = if phase < 0.25 {
        phase + 0.75
    } else {
        phase - 0.25
    };
    let correction = if p < step {
        -(p / step - 1.).powi(2)
    } else if p > 1. - step {
        ((p - 1.) / step + 1.).powi(2)
    } else {
        0.
    };
    let raw = -FRAC_PI_2 * (2. * p - 1. - correction);
    (raw - wave(phase)) * ((0.23 - step) * 25.).min(1.)
}

fn envelope(seconds: f32, time: f32, rate: f32) -> (f32, f32) {
    if time == 0.0 {
        (1.0, 1.0)
    } else {
        ((-seconds / time).exp(), (-1.0 / (time * rate)).exp())
    }
}

fn random(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state as f32 * (2.0 / u32::MAX as f32) - 1.0
}

#[derive(Clone, Copy, Debug, Default)]
struct Exciter {
    level: f32,
    decay: f32,
    low: f32,
    high: f32,
    bass: f32,
    top: f32,
    mid: f32,
}

impl Exciter {
    fn new([low, high, volume, time]: [f32; 4], rate: f32, seconds: f32, strength: f32) -> Self {
        let (gain, decay) = envelope(seconds, time, rate);
        Self {
            level: gain * volume * strength,
            decay,
            low: 1.0 - (-TAU * (low / rate).min(0.24)).exp(),
            high: 1.0 - (-TAU * (high / rate).min(0.46)).exp(),
            ..Default::default()
        }
    }

    fn next(&mut self, state: &mut u32) -> f32 {
        if self.level == 0.0 {
            return 0.0;
        }
        let white = random(state);
        self.bass += self.low * (white - self.bass);
        self.top += self.high * (white - self.bass - self.top);
        self.mid += self.high * (self.top - self.mid);
        let out = self.mid * self.level;
        fall(&mut self.level, self.decay);
        out
    }
}

// A damped bridge/cavity has its own resonant frequency, unlike a harmonic.
// Feed it the strike and a little string vibration so that even two notes
// with the same pitch can have very different bodies. Constant-peak bandpass,
// transposed direct form II. Coefficients are calculated once per note.
#[derive(Clone, Copy, Debug, Default)]
struct Bridge {
    a1: f32,
    a2: f32,
    b: f32,
    z1: f32,
    z2: f32,
}
impl Bridge {
    fn new(frequency: f32, q: f32, gain: f32, rate: f32) -> Self {
        let omega = TAU * (frequency / rate).min(0.42);
        let alpha = omega.sin() / (2.0 * q);
        let inv = 1.0 / (1.0 + alpha);
        Self {
            a1: 2.0 * omega.cos() * inv,
            a2: (alpha - 1.0) * inv,
            b: gain * alpha * inv,
            ..Default::default()
        }
    }
    fn next(&mut self, sample: f32) -> f32 {
        let x = self.b * sample;
        let y = self.z1 + x;
        self.z1 = self.a1 * y + self.z2;
        self.z2 = self.a2 * y - x;
        if self.z1.abs().max(self.z2.abs()) < 1.0e-14 {
            self.z1 = 0.0;
            self.z2 = 0.0;
        }
        y
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ModeledVoice {
    modes: Modes,
    noise: Exciter,
    state: u32,
    bend: f32,
    bend_decay: f32,
    motion: f32,
    drum_key: u8,
    bridge: Bridge,
    color: Bridge,
    strike_gain: f32,
    strike_decay: f32,
    contact_phase: f32,
    contact_step: f32,
    contact_decay: f32,
    contact: f32,
    breath: f32,
}

impl ModeledVoice {
    fn strike(
        &mut self,
        model: VoiceModel,
        hz: f32,
        velocity: f32,
        age: u64,
        rate: f32,
        seed: u32,
    ) {
        self.state = (seed ^ hz.to_bits().rotate_left(9) ^ 0x846c_a68b).max(1);
        let seconds = age as f32 / rate;
        let (shape, mut bend, mut time) = if model.is_kit() {
            let note = (69.0 + 12.0 * (hz / 440.0).log2()).round() as u8;
            self.drum_key = note;
            if matches!(model, VoiceModel::BrushKit) {
                brush_drum(note)
            } else {
                drum(note)
            }
        } else {
            (body(model), 0., 0.)
        };
        let kit = model.is_kit();
        let (lo, hi, snap, length) = match model {
            VoiceModel::Upright => ((461., 1.55, 0.39), (1960., 1.86, 0.65), 0.309, 0.109),
            VoiceModel::Felt => ((339., 1.3, 0.51), (2320., 1.5, 0.47), 0.21, 0.145),
            VoiceModel::Tine => ((670., 1.24, 0.34), (2810., 1.86, 0.41), 0.29, 0.087),
            VoiceModel::Nylon => ((112., 4.25, 0.85), (218., 3.4, 0.49), 0.34, 0.085),
            VoiceModel::Steel => ((192., 2.0, 0.52), (2320., 1.75, 0.69), 0.33, 0.04),
            VoiceModel::FingerBass => ((146., 1.7, 0.52), (1430., 2.24, 1.34), 0.42, 0.065),
            VoiceModel::Glass => ((1420., 2., 0.34), (4600., 2.1, 0.17), 0.37, 0.042),
            VoiceModel::Reed => ((806., 3.1, 0.71), (2260., 1.7, 0.74), 0.0, 0.0),
            VoiceModel::Bow => ((512., 2.23, 0.53), (2490., 1.74, 1.31), 0.0, 0.0),
            VoiceModel::BrushKit => ((780., 1.69, 0.56), (3090., 1.26, 0.55), 0., 0.),
            VoiceModel::Kit => ((1710., 4.2, 1.28), (3420., 2.7, 1.41), 0., 0.),
        };
        self.bridge = Bridge::new(lo.0, lo.1, lo.2, rate);
        self.color = Bridge::new(hi.0, hi.1, hi.2, rate);
        let (snap_level, snap_decay) = envelope(seconds, length, rate);
        self.strike_gain = snap * snap_level;
        self.strike_decay = snap_decay;
        if matches!(
            model,
            VoiceModel::Nylon | VoiceModel::Steel | VoiceModel::FingerBass
        ) {
            // A plucked string initially has a little excess tension. It
            // settles quickly; the held pitch is never detuned.
            bend = 0.0041 * velocity;
            time = 0.034;
        }
        let fundamental = if kit { 1.0 } else { hz };
        let register = if kit {
            1.0
        } else {
            (220.0 / hz).powf(0.26).clamp(0.51, 1.55)
        };
        let (bend_level, bend_decay) = envelope(seconds, time, rate);
        self.bend = bend * bend_level;
        self.bend_decay = bend_decay;
        let phase_time = age as f64 / rate as f64 + (bend * time * (1.0 - bend_level)) as f64;
        // Vary strike position, never tuning. Replaying the same events is
        // deterministic, but two successive strikes have different attacks.
        let position = random(&mut self.state) * 0.082;
        let touch = velocity * velocity;
        for (i, ratio) in shape.ratios.into_iter().enumerate() {
            let time = shape.lives[i] * register;
            let (gain, decay) = envelope(seconds, time, rate);

            let articulation = if i == 0 {
                1.0
            } else {
                let edge = (ratio * 0.21).min(1.0);
                let tilt = if kit { 0.20 } else { 0.58 };
                (1.0 - tilt * edge * (1.0 - touch)) * (1.0 + position * (i as f32 * 1.7).sin())
            };
            // Different registers have different useful bandwidths. At
            // shorter vibrating lengths, the steel/nylon pick moves
            // toward the midpoint and suppresses some even harmonics.
            let color = match model {
                VoiceModel::Upright if i != 0 && i != 7 => {
                    (471.0 / hz).powf(1.18).clamp(0.14, 1.03)
                }
                VoiceModel::Felt if i != 0 && i != 7 => (446.0 / hz).powf(1.32).clamp(0.12, 1.01),
                VoiceModel::Nylon if i == 1 => ((429.0 - hz) / 194.).clamp(0.105, 1.09),
                VoiceModel::Steel if i > 1 => (381.0 / hz).clamp(0.18, 1.0),
                VoiceModel::Reed if i == 2 => (395.0 / hz).powi(2).clamp(0.17, 1.04),
                VoiceModel::Reed if i > 2 => (236.0 / hz).powi(2).clamp(0.09, 1.06),
                _ => 1.0,
            };
            let spread = match model {
                VoiceModel::Felt | VoiceModel::Upright | VoiceModel::Bow => 0.38,
                VoiceModel::Nylon | VoiceModel::Steel => 0.21,
                _ => 0.075,
            };
            let phase = if i == 0 {
                0.25
            } else if matches!(model, VoiceModel::Bow) && i > 5 {
                // Opposite phases keep the combined fundamental centered.
                if i == 6 {
                    0.33 + position
                } else {
                    0.17 - position
                }
            } else {
                1.25 + spread * random(&mut self.state)
            };
            self.modes.phase[i] =
                (phase as f64 + phase_time * fundamental as f64 * ratio as f64).fract() as f32;
            self.modes.ratio[i] = ratio;
            self.modes.gain[i] = shape.levels[i] * gain * articulation * color;
            self.modes.decay[i] = decay;
        }
        self.noise = Exciter::new(shape.exciter, rate, seconds, 0.32 + 0.68 * touch);
        // A brief body knock precedes the sustained harmonic tone.
        let (resonance, life, amount) = match model {
            VoiceModel::Nylon => (138., 0.026, 0.249),
            VoiceModel::Upright => (241., 0.013, 0.145),
            VoiceModel::Felt => (201., 0.016, 0.134),
            VoiceModel::Steel => (207., 0.023, 0.13),
            VoiceModel::Bow => (225., 0.084, 0.073),
            _ => (0., 0., 0.),
        };
        self.contact_step = (resonance * (1.0 + 0.46 * position)) / rate;
        self.contact_phase = (0.25 + age as f32 * self.contact_step).fract();
        let (value, decay) = envelope(seconds, life, rate);
        self.contact = amount * value * (0.56 + 0.44 * velocity);
        self.contact_decay = decay;
        self.breath = (0.5 + 0.47 * random(&mut self.state) + seconds * 0.89).fract();
        self.motion = (0.5 + 0.25 * random(&mut self.state) + seconds * 4.63).fract();
    }

    /// Called in both live monitoring and offline rendering. Oscillator tuning
    /// and any pitch modulation have already been applied to frequency.
    pub(crate) fn sample(
        &mut self,
        model: VoiceModel,
        frequency: f32,
        velocity: f32,
        age: u64,
        rate: f32,
        seed: u32,
    ) -> f32 {
        if self.state == 0 {
            self.strike(model, frequency, velocity, age, rate, seed);
        }
        let kit = model.is_kit();
        let mut step = if kit { 1.0 } else { frequency } * (1.0 + self.bend) / rate;
        let bow = matches!(model, VoiceModel::Bow);
        let pressure = if bow || matches!(model, VoiceModel::Reed) {
            let slow = wave(self.breath);
            let flutter = wave(self.motion);
            advance(&mut self.breath, 0.89 / rate);
            advance(&mut self.motion, (4.62 + 0.51 * slow) / rate);
            if bow {
                // A delayed, centered vibrato. Each player has independent
                // timing and pressure, including when a chord starts together.
                let depth = ((age as f32 / rate - 0.08) * 4.).clamp(0., 1.);
                step *= 1. + 0.00235 * depth * flutter;
            }
            1. + 0.133 * flutter + 0.154 * slow
        } else {
            1.
        };
        fall(&mut self.bend, self.bend_decay);
        let mut exciter = self.noise.next(&mut self.state);
        if self.drum_key == 39 {
            // Three staggered hand impacts, then a softer, diffuse tail.
            let ms = age as f32 * 1000.0 / rate;
            if ms < 33.0 {
                exciter *= (1.0 - (ms % 11.0) * 0.114).max(0.07);
            } else {
                exciter *= 0.34;
            }
        }
        let phase = self.modes.phase[0];
        let partials = self.modes.next(step);
        let fundamental = partials[0];
        let mut upper: f32 = partials[1..].iter().sum();
        if bow {
            let age_s = age as f32 / rate;
            upper *= 0.68 + 0.32 * (1. - age_s * 3.9).max(0.);
        }
        upper *= pressure;
        let mut tone = fundamental + upper;
        if kit {
            if matches!(model, VoiceModel::BrushKit) && matches!(self.drum_key, 38 | 40) {
                // Snare 38 is a brush tap, 40 the long sideways sweep.
                let t = age as f32 / rate;
                let wash = exciter + self.bridge.next(exciter) + self.color.next(exciter);
                let pressure = if self.drum_key == 38 {
                    0.37 + 0.44 * (1. - ((t - 0.024) / 0.024).abs()).max(0.)
                } else {
                    let travel = (1. - ((t - 0.184) / 0.184).abs()).max(0.);
                    0.067 + 0.96 * travel * (1.41 - 0.41 * travel)
                };
                return tone + pressure * wash;
            }
            if matches!(self.drum_key, 49 | 51 | 52 | 53 | 55 | 57 | 59) {
                let wash = exciter + self.bridge.next(exciter) + self.color.next(exciter);
                let rise = (age as f32 / (0.036 * rate)).min(1.);
                return tone + (0.41 + 0.42 * rise) * wash;
            }
            let pulse = match self.drum_key {
                58 => 28.0 + 32.0 * self.bend, // vibraslap
                69 => 107.0,                   // cabasa
                71 | 72 => 22.0,               // whistle trill
                73 => 83.0,                    // short guiro
                74 => 57.0,
                _ => return tone + exciter,
            };
            let cycle = 0.5 + 0.5 * wave(self.motion);
            advance(&mut self.motion, pulse / rate);
            let gain = if matches!(self.drum_key, 71 | 72) {
                0.65 + 0.35 * cycle
            } else {
                0.12 + 0.88 * cycle * cycle
            };
            return (tone + exciter) * gain;
        }

        let age_s = age as f32 / rate;
        // Let the hammer/fingertip make contact before the string blooms.
        let bloom = match model {
            VoiceModel::Nylon => (age_s / 0.007).min(1.0),
            VoiceModel::Upright => (age_s / 0.005).min(1.0),
            VoiceModel::Felt => (age_s / 0.011).min(1.0),
            VoiceModel::Steel => (age_s / 0.005).min(1.0),
            _ => 1.,
        };
        tone *= bloom;
        if self.contact > 0.0 {
            tone += self.contact * wave(self.contact_phase);
            advance(&mut self.contact_phase, self.contact_step);
            fall(&mut self.contact, self.contact_decay);
        }
        let edge = match model {
            VoiceModel::Nylon => self.strike_gain * 0.58,
            VoiceModel::Steel => self.strike_gain * 0.79,
            VoiceModel::FingerBass => self.strike_gain * 0.72,
            VoiceModel::Upright => self.strike_gain * 0.34,
            VoiceModel::Felt => self.strike_gain * 0.18,
            VoiceModel::Bow => (0.24 + 0.166 * (1. - age_s * 4.5).max(0.)) * pressure,
            _ => 0.0,
        };
        let scrape = if edge > 0.0001 && step < 0.23 {
            string_edge(phase, step) * edge * (0.21 + 0.79 * velocity)
        } else {
            0.0
        };
        let energy = tone + 1.53 * exciter;
        let board = self.bridge.next(energy) + self.color.next(energy + scrape);
        let gain = 0.78 + self.strike_gain;
        fall(&mut self.strike_gain, self.strike_decay);
        (tone + board + exciter + 0.48 * scrape) * gain
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use VoiceModel::*;

    const PITCHED: [VoiceModel; 9] = [
        Felt, Upright, Tine, Nylon, Steel, FingerBass, Glass, Reed, Bow,
    ];

    fn render(
        model: VoiceModel,
        hz: f32,
        touch: f32,
        rate: usize,
        frames: usize,
        seed: u32,
    ) -> Vec<f32> {
        let mut voice = ModeledVoice::default();
        (0..frames)
            .map(|i| voice.sample(model, hz, touch, i as u64, rate as f32, seed))
            .collect()
    }

    fn energy(samples: &[f32]) -> f32 {
        samples.iter().map(|x| x * x).sum::<f32>() / samples.len() as f32
    }

    fn note_hz(note: u8) -> f32 {
        440.0 * 2.0_f32.powf((note as f32 - 69.0) / 12.0)
    }

    #[test]
    fn bounded_modes_and_band_edge() {
        assert!(std::mem::size_of::<ModeledVoice>() <= 256);
        for i in 0..1024 {
            let phase = i as f32 / 1024.;
            assert!((wave(phase) + (phase * TAU).cos()).abs() < 1e-6);
        }
        let mut block = Modes {
            phase: [0.5; 8],
            ratio: [3.; 8],
            gain: [1.; 8],
            decay: [1.; 8],
        };
        assert!((block.next(0.16)[0] - 0.2).abs() < 1e-5);
        assert_eq!(block.next(0.17), [0.; 8]);
        for rate in [8000, 44100, 192000] {
            for model in PITCHED.into_iter().chain([Kit, BrushKit]) {
                for hz in [note_hz(0), 220., note_hz(127) * 4.] {
                    let samples = render(model, hz, 1.0, rate, 2048, 101);
                    assert!(samples.iter().all(|x| x.is_finite() && x.abs() < 5.0));
                }
            }
        }
    }

    #[test]
    fn fundamental_stays_centered_with_independently_decaying_overtones() {
        for rate in [16000, 44100, 48000] {
            for model in PITCHED {
                // Integer-cycle windows of A2, A3 and A4. A pitch offset
                // appears as a rotation between the windows.
                for hz in [110., 220., 440.] {
                    let x = render(model, hz, 0.87, rate, rate / 2, 124);
                    let phase = |offset: usize| {
                        let (mut re, mut im) = (0., 0.);
                        for (i, v) in x[offset..offset + rate / 10].iter().enumerate() {
                            let angle = TAU * hz * i as f32 / rate as f32;
                            re += v * angle.sin();
                            im += v * angle.cos();
                        }
                        assert!(re.hypot(im) > 0.075 * (rate / 10) as f32);
                        im.atan2(re)
                    };
                    let cycles = (phase(rate * 4 / 10) - phase(rate / 10)) / TAU;
                    let cents = 1200. * (1. + cycles / (0.3 * hz)).log2();
                    assert!(
                        cents.abs() < 1.25,
                        "{model:?} at {hz} Hz, rate {rate}: {cents} cents"
                    );
                }
            }
        }
    }

    #[test]
    fn touch_changes_spectrum_and_strikes_are_reproducible() {
        for model in PITCHED {
            let soft = render(model, 220., 0.24, 48000, 4800, 11);
            let hard = render(model, 220., 1., 48000, 4800, 11);
            let brightness =
                |s: &[f32]| s.windows(2).map(|p| (p[0] - p[1]).powi(2)).sum::<f32>() / energy(s);
            assert!(brightness(&hard) > 1.15 * brightness(&soft), "{model:?}");
            assert_eq!(hard, render(model, 220., 1., 48000, 4800, 11));
            assert_ne!(hard, render(model, 220., 1., 48000, 4800, 12));
        }
        let mut chased = ModeledVoice::default();
        for age in 480000..480100 {
            assert!(chased.sample(Nylon, 440., 1., age, 48000., 7).abs() < 0.001);
        }
    }

    #[test]
    fn kit_articulations_are_audible_and_open_hats_ring_longer() {
        for model in [Kit, BrushKit] {
            let hit = |note| render(model, note_hz(note), 0.85, 48000, 14400, 10);
            for note in 35..=81 {
                let x = hit(note);
                assert!(energy(&x[..2400]) > 0.001, "quiet MIDI note {note}");
                assert_ne!(x, hit(note + 1));
            }
            assert!(energy(&hit(81)[9600..]) > 100. * energy(&hit(80)[9600..]));
            assert!(energy(&hit(46)[9600..]) > 20. * energy(&hit(42)[9600..]));
        }
    }

    #[test]
    fn shorter_upright_strings_and_longer_brush_strokes() {
        let upright = render(Upright, 220., 0.8, 48000, 96000, 5);
        let felt = render(Felt, 220., 0.8, 48000, 96000, 5);
        let tail = |x: &[f32]| energy(&x[84000..]) / energy(&x[..4800]);
        assert!(tail(&upright) < 0.75 * tail(&felt));
        let snare = |note| render(BrushKit, note_hz(note), 0.9, 48000, 14400, 5);
        let swish = |x: &[f32]| energy(&x[4800..7200]) / energy(&x[..960]);
        assert!(swish(&snare(40)) > 2.0);
        assert!(swish(&snare(38)) < 0.1);
    }
}
