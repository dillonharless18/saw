const LOWEST_HZ: f32 = 20.0;
const SHORTEST_DECAY_SECONDS: f32 = 0.002;
const SHARE_WEIGHT: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitSound {
    pub brightness: f32,
    pub low_share: f32,
    pub high_share: f32,
    pub noisiness: f32,
    pub decay: f32,
}

impl HitSound {
    pub fn distance(&self, other: &HitSound) -> f32 {
        let a = self.as_point();
        let b = other.as_point();
        a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt()
    }

    fn as_point(&self) -> [f32; 5] {
        [
            self.brightness.max(LOWEST_HZ).log2(),
            SHARE_WEIGHT * self.low_share,
            SHARE_WEIGHT * self.high_share,
            SHARE_WEIGHT * self.noisiness,
            self.decay.max(SHORTEST_DECAY_SECONDS).log2(),
        ]
    }
}
