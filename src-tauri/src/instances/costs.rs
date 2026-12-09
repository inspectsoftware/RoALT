use std::collections::{BTreeMap, HashMap, VecDeque};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::Gpu;

pub const MODEL_KEY: &str = "tuner_model";
pub const STEADY_FOR: Duration = Duration::from_secs(30);
const KEPT_WINDOWS: usize = 20;
const KEPT_BUCKETS: usize = 48;
const MEASURED_FROM: usize = 5;
const FRESH_MS: i64 = 30 * 24 * 3_600_000;
const SAME_RAM: f64 = 0.02;
const CPU_ROOM: f64 = 0.85;
const COMMIT_ROOM: f64 = 0.90;
const COMMIT_SPARE_MB: f64 = 1024.0;
const AVAIL_SPARE_MB: f64 = 1536.0;
const GPU_ROOM: f64 = 85.0;
const GPU_COUNTS_FROM: f64 = 0.5;
const SMOOTH_MINUTES: f64 = 10.0;
const SMOOTH_EPISODES: f64 = 1.0;
const CORE_TICKS: f64 = 1e7;
const SAVING: f64 = 0.20;
const ROOM_GAIN: u32 = 1;
const HIDE_MS: i64 = 24 * 3_600_000;

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Confidence {
    Measured,
    Estimated,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RoomLimit {
    Cpu,
    Ram,
    Gpu,
    Smooth,
}

/// How many more alts fit now, with the current load, and which resource runs out first.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Room {
    pub more: u32,
    pub limit: RoomLimit,
    pub confidence: Confidence,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "camelCase")]
pub enum Power {
    Ac,
    Battery,
}

impl Power {
    pub fn of(battery: Option<bool>) -> Power {
        if battery == Some(true) { Power::Battery } else { Power::Ac }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FpsBucket {
    To10,
    To20,
    To30,
    To60,
    Free,
}

impl FpsBucket {
    const ALL: [FpsBucket; 5] = [FpsBucket::To10, FpsBucket::To20, FpsBucket::To30, FpsBucket::To60, FpsBucket::Free];

    pub fn of(cap: Option<u32>) -> FpsBucket {
        match cap.filter(|&c| c > 0) {
            Some(0..=10) => FpsBucket::To10,
            Some(11..=20) => FpsBucket::To20,
            Some(21..=30) => FpsBucket::To30,
            Some(31..=60) => FpsBucket::To60,
            _ => FpsBucket::Free,
        }
    }

    fn id(self) -> &'static str {
        match self {
            FpsBucket::To10 => "10",
            FpsBucket::To20 => "20",
            FpsBucket::To30 => "30",
            FpsBucket::To60 => "60",
            FpsBucket::Free => "free",
        }
    }

    /// The FPS cap that launches into this bucket; None for no cap.
    pub fn cap(self) -> Option<u16> {
        match self {
            FpsBucket::To10 => Some(10),
            FpsBucket::To20 => Some(20),
            FpsBucket::To30 => Some(30),
            FpsBucket::To60 => Some(60),
            FpsBucket::Free => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Shown,
    Minimized,
    Micro,
}

impl Window {
    const ALL: [Window; 3] = [Window::Shown, Window::Minimized, Window::Micro];

    pub fn of(minimized: bool, micro: bool) -> Window {
        match (minimized, micro) {
            (true, _) => Window::Minimized,
            (false, true) => Window::Micro,
            _ => Window::Shown,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Window::Shown => "shown",
            Window::Minimized => "minimized",
            Window::Micro => "micro",
        }
    }
}

fn lane_id(g: Gpu) -> &'static str {
    match g {
        Gpu::Auto => "auto",
        Gpu::PowerSaving => "powerSaving",
        Gpu::HighPerformance => "highPerformance",
    }
}

/// What a cost window is filed under; the universe is never part of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketKey {
    pub fps: FpsBucket,
    pub lane: Gpu,
    pub window: Window,
}

impl BucketKey {
    pub fn id(&self) -> String {
        format!("{}/{}/{}", self.fps.id(), lane_id(self.lane), self.window.id())
    }

    fn parse(id: &str) -> Option<BucketKey> {
        let mut parts = id.split('/');
        let (fps, lane, window) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() {
            return None;
        }
        Some(BucketKey {
            fps: FpsBucket::ALL.into_iter().find(|f| f.id() == fps)?,
            lane: [Gpu::Auto, Gpu::PowerSaving, Gpu::HighPerformance].into_iter().find(|&g| lane_id(g) == lane)?,
            window: Window::ALL.into_iter().find(|w| w.id() == window)?,
        })
    }

    fn matches(id: &str, fps: FpsBucket, window: Window) -> bool {
        let mut parts = id.split('/');
        parts.next() == Some(fps.id()) && parts.nth(1) == Some(window.id())
    }
}

/// The lane a window counts under: the request only when the client really got that card; None leaves the window out.
pub fn lane(asked: Option<Gpu>, got: Option<&str>, pair: Option<&[crate::model::GpuAdapter; 2]>) -> Option<Gpu> {
    match asked.unwrap_or_default() {
        Gpu::Auto => Some(Gpu::Auto),
        want => {
            let name = &pair?.iter().find(|a| a.kind == want)?.name;
            (got? == name).then_some(want)
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub cores: f64,
    pub commit_mb: f64,
    pub gpu: BTreeMap<String, f64>,
    pub at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Bucket {
    pub windows: VecDeque<Sample>,
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cost {
    pub cores: f64,
    pub commit_mb: f64,
    pub gpu: BTreeMap<String, f64>,
    pub n: usize,
    pub confidence: Confidence,
}

pub fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    let half = v.len() / 2;
    Some(*v.select_nth_unstable_by(half, f64::total_cmp).1)
}

impl Bucket {
    fn add(&mut self, s: Sample) {
        self.at = self.at.max(s.at);
        self.windows.push_back(s);
        while self.windows.len() > KEPT_WINDOWS {
            self.windows.pop_front();
        }
    }

    fn cost(&self, now_ms: i64) -> Option<Cost> {
        let w = &self.windows;
        let mut adapters: Vec<&String> = w.iter().flat_map(|s| s.gpu.keys()).collect();
        adapters.sort();
        adapters.dedup();
        let gpu = adapters.into_iter().filter_map(|a| Some((a.clone(), median(w.iter().filter_map(|s| s.gpu.get(a).copied()).collect())?))).collect();
        let n = w.iter().filter(|s| now_ms - s.at < FRESH_MS).count();
        Some(Cost {
            cores: median(w.iter().map(|s| s.cores).collect())?,
            commit_mb: median(w.iter().map(|s| s.commit_mb).collect())?,
            gpu,
            n,
            confidence: if n >= MEASURED_FROM { Confidence::Measured } else { Confidence::Estimated },
        })
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Smooth {
    pub minutes: f64,
    pub episodes: u32,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedUsual {
    pub avg_ms: f64,
    pub tail_ms: f64,
    pub main_account: i64,
    pub at: i64,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedRamp {
    pub n: u32,
    pub limit: RoomLimit,
    pub main_account: i64,
    pub at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PowerModel {
    pub usual: Option<SavedUsual>,
    pub buckets: BTreeMap<String, Bucket>,
    pub smooth: BTreeMap<u32, Smooth>,
    pub ramp: Option<SavedRamp>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Fingerprint {
    pub threads: u32,
    pub ram_mb: f64,
    pub gpus: Vec<String>,
}

impl Fingerprint {
    fn same(&self, o: &Fingerprint) -> bool {
        self.threads == o.threads && (self.ram_mb - o.ram_mb).abs() <= SAME_RAM * self.ram_mb.max(o.ram_mb) && self.gpus == o.gpus
    }
}

/// Launch knobs the user chose for new alts in one game.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedPick {
    pub fps_cap: Option<u16>,
    pub gpu: Option<Gpu>,
    pub place_id: Option<i64>,
    pub at: i64,
}

/// A measured bucket lighter than the one new alts launch into now: `saving` of the limiting resource per alt, `more` the room with its cost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lighter {
    pub key: BucketKey,
    pub saving: f64,
    pub more: u32,
}

/// What the Tuner learned on this PC: MAIN's usual frame times, per-alt cost buckets and the smooth curve, apart per power source; plus the launch picks per game and the suggestions hidden until a time.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Model {
    pub fp: Option<Fingerprint>,
    pub power: BTreeMap<Power, PowerModel>,
    pub launch: BTreeMap<i64, SavedPick>,
    pub hidden: BTreeMap<String, i64>,
}

impl Model {
    /// The model for this PC; true when it was learned on other hardware and is dropped.
    pub fn for_pc(self, fp: Fingerprint) -> (Model, bool) {
        match &self.fp {
            Some(was) if !was.same(&fp) => (Model { fp: Some(fp), ..Model::default() }, true),
            _ => (Model { fp: Some(fp), ..self }, false),
        }
    }

    fn of(&self, p: Power) -> Option<&PowerModel> {
        self.power.get(&p)
    }

    pub fn add(&mut self, p: Power, key: &BucketKey, s: Sample) {
        let buckets = &mut self.power.entry(p).or_default().buckets;
        buckets.entry(key.id()).or_default().add(s);
        while buckets.len() > KEPT_BUCKETS {
            let Some(oldest) = buckets.iter().min_by_key(|(_, b)| b.at).map(|(k, _)| k.clone()) else { break };
            buckets.remove(&oldest);
        }
    }

    pub fn cost(&self, p: Power, key: &BucketKey, now_ms: i64) -> Option<Cost> {
        self.of(p)?.buckets.get(&key.id())?.cost(now_ms)
    }

    /// The cost to plan with when `key` has no windows: the busiest bucket on this power source, only ever an estimate.
    pub fn nearest(&self, p: Power, key: &BucketKey, now_ms: i64) -> Option<Cost> {
        if let Some(c) = self.cost(p, key, now_ms) {
            return Some(c);
        }
        let buckets = &self.of(p)?.buckets;
        let near = |fps: Option<FpsBucket>, window: Option<Window>| {
            buckets
                .iter()
                .filter(|(id, _)| fps.zip(window).is_none_or(|(f, w)| BucketKey::matches(id, f, w)))
                .max_by_key(|(_, b)| (b.windows.len(), b.at))
                .and_then(|(_, b)| b.cost(now_ms))
        };
        let c = near(Some(key.fps), Some(key.window)).or_else(|| near(None, None))?;
        Some(Cost { confidence: Confidence::Estimated, ..c })
    }

    /// Measured cost per alt (commit MB, cores) for a preset's cap and window, on any lane; None until measured.
    pub fn preset_cost(&self, p: Power, fps: FpsBucket, window: Window, now_ms: i64) -> Option<(f64, f64)> {
        self.of(p)?
            .buckets
            .iter()
            .filter(|(id, _)| BucketKey::matches(id, fps, window))
            .filter_map(|(_, b)| b.cost(now_ms))
            .filter(|c| c.confidence == Confidence::Measured && c.commit_mb > 0.0 && c.cores > 0.0)
            .max_by_key(|c| c.n)
            .map(|c| (c.commit_mb, c.cores))
    }

    pub fn observe(&mut self, p: Power, n: u32, minutes: f64, episode: bool) {
        let s = self.power.entry(p).or_default().smooth.entry(n).or_default();
        s.minutes += minutes;
        s.episodes += u32::from(episode);
    }

    /// One fewer than the fewest alts seen running for 10 min or more with over one squeeze episode per 10 min; None while no count is known to be too many.
    pub fn smooth_most(&self, p: Power) -> Option<u32> {
        let too_many = self.of(p)?.smooth.iter().find(|(_, s)| s.minutes >= SMOOTH_MINUTES && f64::from(s.episodes) * SMOOTH_MINUTES / s.minutes > SMOOTH_EPISODES)?;
        Some(too_many.0.saturating_sub(1))
    }

    /// The most alts MAIN stayed smooth with: the smooth curve, capped by a fresh Find my limit that ended on smoothness for this MAIN.
    pub fn smooth_limit(&self, p: Power, main_account: Option<i64>, now_ms: i64) -> Option<u32> {
        let ramp = self.of(p)?.ramp.filter(|r| r.limit == RoomLimit::Smooth && Some(r.main_account) == main_account && now_ms - r.at < FRESH_MS).map(|r| r.n);
        match (self.smooth_most(p), ramp) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    pub fn keep_ramp(&mut self, p: Power, r: SavedRamp) {
        self.power.entry(p).or_default().ramp = Some(r);
    }

    pub fn usual(&self, p: Power, main_account: i64, now_ms: i64) -> Option<SavedUsual> {
        self.of(p)?.usual.filter(|u| u.main_account == main_account && now_ms - u.at < FRESH_MS)
    }

    pub fn keep_usual(&mut self, p: Power, u: SavedUsual) {
        self.power.entry(p).or_default().usual = Some(u);
    }

    /// The lightest measured bucket in `now`'s window that differs only in knobs the user left free (`free_fps`, `free_lane`) and either saves 20% or more of `limit` per alt or fits at least one more than `more_now`; `more` is the room with a bucket's cost.
    #[allow(clippy::too_many_arguments)]
    pub fn lighter(&self, p: Power, now: &BucketKey, free_fps: bool, free_lane: bool, limit: RoomLimit, more_now: u32, more: impl Fn(&BucketKey, &Cost) -> Option<u32>, now_ms: i64) -> Option<Lighter> {
        let measured = |k: &BucketKey| self.cost(p, k, now_ms).filter(|c| c.confidence == Confidence::Measured);
        let used = |c: &Cost| match limit {
            RoomLimit::Ram => c.commit_mb,
            RoomLimit::Gpu => c.gpu.values().copied().fold(0.0, f64::max),
            RoomLimit::Cpu | RoomLimit::Smooth => c.cores,
        };
        let before = used(&measured(now)?);
        self.of(p)?
            .buckets
            .keys()
            .filter_map(|id| BucketKey::parse(id))
            .filter(|k| k != now && k.window == now.window)
            .filter(|k| (k.fps == now.fps || free_fps) && (k.lane == now.lane || (free_lane && k.lane != Gpu::Auto)))
            .filter_map(|k| {
                let c = measured(&k)?;
                let saving = if before > 0.0 { 1.0 - used(&c) / before } else { 0.0 };
                let more = more(&k, &c).unwrap_or(0);
                (saving >= SAVING || more >= more_now + ROOM_GAIN).then_some(Lighter { key: k, saving, more })
            })
            .max_by(|a, b| a.more.cmp(&b.more).then(a.saving.total_cmp(&b.saving)))
    }

    pub fn hide(&mut self, id: &str, now_ms: i64) {
        self.hidden.retain(|_, until| *until > now_ms);
        self.hidden.insert(id.to_owned(), now_ms + HIDE_MS);
    }

    pub fn hidden(&self, id: &str, now_ms: i64) -> bool {
        self.hidden.get(id).is_some_and(|&until| until > now_ms)
    }
}

pub struct RoomIn {
    pub threads: u32,
    pub other_cores: f64,
    pub main_cores: f64,
    pub alt_cores: f64,
    pub commit_mb: f64,
    pub limit_mb: f64,
    pub avail_mb: f64,
    pub gpu_used: Option<f64>,
    pub gpu_cost: Option<f64>,
    pub smooth_most: Option<u32>,
    pub n: u32,
}

fn fits(spare: f64, per: f64) -> Option<i64> {
    (per > 0.0).then(|| (spare / per).floor().max(0.0) as i64)
}

pub fn room(r: &RoomIn, c: &Cost) -> Option<Room> {
    let cpu = fits(CPU_ROOM * f64::from(r.threads) - r.other_cores - r.main_cores - r.alt_cores, c.cores);
    let commit = fits(COMMIT_ROOM * r.limit_mb - r.commit_mb - COMMIT_SPARE_MB, c.commit_mb);
    let avail = fits(r.avail_mb - AVAIL_SPARE_MB, c.commit_mb);
    let ram = commit.max(avail).filter(|_| r.limit_mb > 0.0);
    let gpu = r.gpu_used.zip(r.gpu_cost.filter(|&g| g >= GPU_COUNTS_FROM)).and_then(|(used, per)| fits(GPU_ROOM - used, per));
    let smooth = r.smooth_most.map(|m| (i64::from(m) - i64::from(r.n)).max(0));
    [(cpu, RoomLimit::Cpu), (ram, RoomLimit::Ram), (gpu, RoomLimit::Gpu), (smooth, RoomLimit::Smooth)]
        .into_iter()
        .filter_map(|(n, limit)| Some((n?, limit)))
        .min_by_key(|(n, _)| *n)
        .map(|(n, limit)| Room { more: n.clamp(0, i64::from(u32::MAX)) as u32, limit, confidence: c.confidence })
}

struct Open {
    since: Instant,
    t0: u64,
    ticks: u64,
    key: BucketKey,
    level: u8,
}

/// Steady 30 s windows per alt: no loading, no batch, no Tuner run, a quiet RoALT and the same key and level (0 or 1) throughout.
#[derive(Default)]
pub struct Steady {
    open: HashMap<String, Open>,
}

impl Steady {
    /// Feeds one CPU reading, `key` None while the alt is not steady; the alt's mean cores when a full steady window just closed.
    pub fn feed(&mut self, id: &str, t0: u64, ticks: u64, key: Option<BucketKey>, level: u8, now: Instant) -> Option<f64> {
        let Some(key) = key.filter(|_| level <= 1) else {
            self.open.remove(id);
            return None;
        };
        let fresh = Open { since: now, t0, ticks, key, level };
        let Some(w) = self.open.get_mut(id).filter(|w| (w.t0, w.key, w.level) == (t0, key, level) && ticks >= w.ticks) else {
            self.open.insert(id.to_owned(), fresh);
            return None;
        };
        let secs = now.saturating_duration_since(w.since).as_secs_f64();
        if now.saturating_duration_since(w.since) < STEADY_FOR {
            return None;
        }
        let cores = (ticks - w.ticks) as f64 / CORE_TICKS / secs;
        *w = fresh;
        Some(cores)
    }

    pub fn keep(&mut self, running: impl Fn(&str) -> bool) {
        self.open.retain(|id, _| running(id));
    }

    pub fn clear(&mut self) {
        self.open.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::GpuAdapter;

    fn key(fps: Option<u32>, lane: Gpu, window: Window) -> BucketKey {
        BucketKey { fps: FpsBucket::of(fps), lane, window }
    }

    fn sample(cores: f64, mb: f64, at: i64) -> Sample {
        Sample { cores, commit_mb: mb, gpu: BTreeMap::from([("RTX 4060".to_owned(), cores * 10.0)]), at }
    }

    fn fp() -> Fingerprint {
        Fingerprint { threads: 16, ram_mb: 16_000.0, gpus: vec!["Radeon 680M".into(), "RTX 4060".into()] }
    }

    #[test]
    fn keys_split_by_cap_lane_and_window() {
        assert_eq!([None, Some(0), Some(8), Some(10), Some(15), Some(30), Some(45), Some(60), Some(144)].map(FpsBucket::of), [
            FpsBucket::Free,
            FpsBucket::Free,
            FpsBucket::To10,
            FpsBucket::To10,
            FpsBucket::To20,
            FpsBucket::To30,
            FpsBucket::To60,
            FpsBucket::To60,
            FpsBucket::Free
        ]);
        assert_eq!(key(Some(30), Gpu::PowerSaving, Window::of(false, true)).id(), "30/powerSaving/micro");
        assert_eq!(Window::of(true, true), Window::Minimized);
        let pair = [GpuAdapter { name: "Radeon 680M".into(), kind: Gpu::PowerSaving, luid: 1 }, GpuAdapter { name: "RTX 4060".into(), kind: Gpu::HighPerformance, luid: 2 }];
        assert_eq!(lane(None, None, None), Some(Gpu::Auto));
        assert_eq!(lane(Some(Gpu::PowerSaving), Some("Radeon 680M"), Some(&pair)), Some(Gpu::PowerSaving));
        assert_eq!(lane(Some(Gpu::PowerSaving), Some("RTX 4060"), Some(&pair)), None, "Roblox picked the other card: unconfirmed");
        assert_eq!(lane(Some(Gpu::HighPerformance), None, Some(&pair)), None, "not read from the log yet");
    }

    #[test]
    fn a_bucket_is_the_median_of_its_last_20_windows_and_the_least_recent_bucket_goes_first() {
        let mut m = Model::default();
        let k = key(Some(30), Gpu::Auto, Window::Shown);
        for i in 0..4 {
            m.add(Power::Ac, &k, sample(0.2 + f64::from(i) * 0.1, 800.0, 1_000 + i64::from(i)));
        }
        let c = m.cost(Power::Ac, &k, 2_000).unwrap();
        assert_eq!((c.n, c.confidence), (4, Confidence::Estimated));
        m.add(Power::Ac, &k, sample(5.0, 800.0, 1_010));
        let c = m.cost(Power::Ac, &k, 2_000).unwrap();
        assert_eq!((c.cores, c.n, c.confidence), (0.4, 5, Confidence::Measured), "one outlier never moves the median far");
        assert_eq!(c.gpu["RTX 4060"], 4.0);
        for i in 0..30 {
            m.add(Power::Ac, &k, sample(1.0, 900.0, 2_000 + i));
        }
        let b = &m.power[&Power::Ac].buckets[&k.id()];
        assert_eq!(b.windows.len(), 20);
        assert_eq!(m.cost(Power::Ac, &k, 3_000).unwrap().cores, 1.0, "older windows dropped");
        assert!(m.cost(Power::Battery, &k, 3_000).is_none(), "battery apart");
        assert_eq!(m.cost(Power::Ac, &k, 2_000 + FRESH_MS + 100).unwrap().confidence, Confidence::Estimated, "over 30 days: only a warm start");

        let mut m = Model::default();
        for i in 0..KEPT_BUCKETS as i64 {
            m.power.entry(Power::Ac).or_default().buckets.insert(format!("{i}"), Bucket { windows: VecDeque::from([sample(0.1, 1.0, i)]), at: i });
        }
        m.add(Power::Ac, &key(Some(60), Gpu::Auto, Window::Shown), sample(0.3, 900.0, 10_000));
        let buckets = &m.power[&Power::Ac].buckets;
        assert_eq!(buckets.len(), KEPT_BUCKETS);
        assert!(!buckets.contains_key("0") && buckets.contains_key("1") && buckets.contains_key("60/auto/shown"));
    }

    #[test]
    fn other_hardware_drops_what_was_learned() {
        let mut m = Model::default();
        m.add(Power::Ac, &key(None, Gpu::Auto, Window::Shown), sample(0.3, 900.0, 1));
        let (m, reset) = m.for_pc(fp());
        assert!(!reset && m.power.contains_key(&Power::Ac));
        let (same, reset) = m.clone().for_pc(Fingerprint { ram_mb: 15_900.0, ..fp() });
        assert!(!reset && same.power.contains_key(&Power::Ac), "RAM read 1 % lower is the same PC");
        for other in [Fingerprint { threads: 8, ..fp() }, Fingerprint { ram_mb: 32_000.0, ..fp() }, Fingerprint { gpus: vec!["RTX 4060".into()], ..fp() }] {
            let (m, reset) = m.clone().for_pc(other.clone());
            assert!(reset && m.power.is_empty() && m.fp == Some(other));
        }
    }

    fn base() -> RoomIn {
        RoomIn {
            threads: 16,
            other_cores: 2.0,
            main_cores: 3.0,
            alt_cores: 1.6,
            commit_mb: 20_000.0,
            limit_mb: 40_000.0,
            avail_mb: 6_000.0,
            gpu_used: Some(40.0),
            gpu_cost: Some(5.0),
            smooth_most: None,
            n: 4,
        }
    }

    fn cost(cores: f64, mb: f64) -> Cost {
        Cost { cores, commit_mb: mb, gpu: BTreeMap::new(), n: 6, confidence: Confidence::Measured }
    }

    #[test]
    fn room_is_the_tightest_resource() {
        let c = cost(0.4, 1_000.0);
        assert_eq!(room(&base(), &c), Some(Room { more: 9, limit: RoomLimit::Gpu, confidence: Confidence::Measured }), "gpu (85-40)/5 = 9");
        assert_eq!(room(&RoomIn { gpu_cost: Some(0.2), ..base() }, &c).unwrap().limit, RoomLimit::Ram, "a tiny GPU cost never limits; ram (36000-20000-1024)/1000 = 14");
        assert_eq!(room(&RoomIn { gpu_used: None, avail_mb: 30_000.0, limit_mb: 80_000.0, ..base() }, &c), Some(Room { more: 17, limit: RoomLimit::Cpu, confidence: Confidence::Measured }), "cpu (13.6-6.6)/0.4 = 17");
        let tight = RoomIn { commit_mb: 34_000.0, avail_mb: 2_600.0, ..base() };
        assert_eq!(room(&tight, &c), Some(Room { more: 1, limit: RoomLimit::Ram, confidence: Confidence::Measured }), "commit (36000-34000-1024)/1000 = 0, avail (2600-1536)/1000 = 1: the larger, as room_for_one");
        let neither = RoomIn { commit_mb: 36_000.0, avail_mb: 1_000.0, ..base() };
        assert_eq!(room(&neither, &c).unwrap().more, 0);
        let smooth = RoomIn { smooth_most: Some(6), ..base() };
        assert_eq!(room(&smooth, &c), Some(Room { more: 2, limit: RoomLimit::Smooth, confidence: Confidence::Measured }));
        assert_eq!(room(&RoomIn { smooth_most: Some(2), ..base() }, &c).unwrap().more, 0, "never below zero");
        assert_eq!(room(&base(), &Cost { confidence: Confidence::Estimated, ..c.clone() }).unwrap().confidence, Confidence::Estimated);
        assert!(room(&RoomIn { gpu_used: None, ..base() }, &cost(0.0, 0.0)).is_none(), "nothing to divide by");
    }

    #[test]
    fn the_smooth_curve_limits_only_below_a_count_seen_to_squeeze_more_than_once_per_10_minutes() {
        let mut m = Model::default();
        for _ in 0..1200 {
            m.observe(Power::Ac, 4, 1.0 / 60.0, false);
        }
        assert_eq!(m.smooth_most(Power::Ac), None, "only ever ran 4, all smooth: not limited by smoothness");
        let mut m = Model::default();
        for _ in 0..610 {
            m.observe(Power::Ac, 3, 1.0 / 60.0, false);
        }
        m.observe(Power::Ac, 3, 0.0, true);
        for _ in 0..300 {
            m.observe(Power::Ac, 5, 1.0 / 60.0, false);
        }
        for _ in 0..1200 {
            m.observe(Power::Ac, 4, 1.0 / 60.0, false);
        }
        for _ in 0..3 {
            m.observe(Power::Ac, 4, 0.0, true);
        }
        assert_eq!(m.smooth_most(Power::Ac), Some(3), "4 had 1.5 episodes per 10 min; 5 only 5 min");
        assert_eq!(m.smooth_most(Power::Battery), None);
    }

    #[test]
    fn a_steady_window_closes_after_30_s_and_restarts_on_any_change() {
        let mut s = Steady::default();
        let t = Instant::now();
        let at = |secs: u64| t + Duration::from_secs(secs);
        let k = key(Some(30), Gpu::Auto, Window::Shown);
        assert_eq!(s.feed("a", 1, 0, Some(k), 0, at(0)), None);
        assert_eq!(s.feed("a", 1, 100_000_000, Some(k), 0, at(20)), None);
        assert_eq!(s.feed("a", 1, 150_000_000, Some(k), 0, at(30)), Some(0.5));
        assert_eq!(s.feed("a", 1, 150_000_000, Some(k), 1, at(40)), None, "a level change restarts it");
        assert_eq!(s.feed("a", 1, 180_000_000, Some(k), 1, at(70)), Some(0.1));
        assert_eq!(s.feed("a", 1, 180_000_000, Some(k), 2, at(80)), None, "L2 is never steady");
        assert_eq!(s.feed("a", 1, 180_000_000, None, 0, at(90)), None);
        assert_eq!(s.feed("a", 1, 210_000_000, Some(k), 0, at(100)), None, "a batch or loading broke it");
        assert_eq!(s.feed("a", 1, 210_000_000, Some(key(None, Gpu::Auto, Window::Minimized)), 0, at(110)), None, "minimized: a new key");
        assert_eq!(s.feed("a", 2, 0, Some(key(None, Gpu::Auto, Window::Minimized)), 0, at(141)), None, "a new process");
        assert_eq!(s.feed("a", 1, 0, None, 0, at(150)), None);
        assert!(s.open.is_empty(), "an unconfirmed lane is never stored");
    }

    #[test]
    fn presets_take_only_measured_buckets_for_their_cap_and_window() {
        let mut m = Model::default();
        for i in 0..5 {
            m.add(Power::Ac, &key(Some(30), Gpu::HighPerformance, Window::Shown), sample(0.3, 900.0, i));
            m.add(Power::Ac, &key(Some(10), Gpu::Auto, Window::Micro), sample(0.1, 600.0, i));
        }
        for i in 0..3 {
            m.add(Power::Ac, &key(None, Gpu::Auto, Window::Shown), sample(0.9, 1_400.0, i));
        }
        assert_eq!(m.preset_cost(Power::Ac, FpsBucket::To30, Window::Shown, 10), Some((900.0, 0.3)));
        assert_eq!(m.preset_cost(Power::Ac, FpsBucket::To10, Window::Micro, 10), Some((600.0, 0.1)));
        assert_eq!(m.preset_cost(Power::Ac, FpsBucket::Free, Window::Shown, 10), None, "3 windows: estimate only");
        assert_eq!(m.preset_cost(Power::Battery, FpsBucket::To30, Window::Shown, 10), None);
        let near = m.nearest(Power::Ac, &key(Some(30), Gpu::Auto, Window::Shown), 10).unwrap();
        assert_eq!((near.cores, near.confidence), (0.3, Confidence::Estimated), "same cap and window, other lane: an estimate");
    }

    #[test]
    fn the_model_survives_a_json_round_trip_and_reads_an_empty_one() {
        let mut m = Model { fp: Some(fp()), ..Model::default() };
        m.add(Power::Battery, &key(Some(20), Gpu::Auto, Window::Minimized), sample(0.2, 700.0, 5));
        m.observe(Power::Battery, 2, 1.5, true);
        m.keep_usual(Power::Battery, SavedUsual { avg_ms: 16.7, tail_ms: 21.0, main_account: 3, at: 9 });
        let raw = serde_json::to_string(&m).unwrap();
        assert!(raw.contains("\"battery\"") && raw.contains("\"20/auto/minimized\""));
        assert_eq!(serde_json::from_str::<Model>(&raw).unwrap(), m);
        assert_eq!(serde_json::from_str::<Model>("{}").unwrap(), Model::default());
        assert_eq!(m.usual(Power::Battery, 3, 10).map(|u| u.tail_ms), Some(21.0));
        assert!(m.usual(Power::Battery, 4, 10).is_none(), "another MAIN");
        assert!(m.usual(Power::Battery, 3, 9 + FRESH_MS).is_none(), "too old");
    }

    fn measured(m: &mut Model, k: BucketKey, cores: f64, mb: f64) {
        for i in 0..5 {
            m.add(Power::Ac, &k, Sample { cores, commit_mb: mb, gpu: BTreeMap::new(), at: i });
        }
    }

    #[test]
    fn a_suggestion_needs_a_20_percent_saving_or_one_more_alt_and_only_moves_free_knobs() {
        let now = key(None, Gpu::Auto, Window::Shown);
        let none = |_: &BucketKey, _: &Cost| Some(3);
        let mut m = Model::default();
        measured(&mut m, now, 1.0, 1_000.0);
        measured(&mut m, key(Some(30), Gpu::Auto, Window::Shown), 0.81, 990.0);
        assert_eq!(m.lighter(Power::Ac, &now, true, true, RoomLimit::Cpu, 3, none, 10), None, "19% less CPU and no more room");
        measured(&mut m, key(Some(20), Gpu::Auto, Window::Shown), 0.79, 990.0);
        let got = m.lighter(Power::Ac, &now, true, true, RoomLimit::Cpu, 3, none, 10).unwrap();
        assert_eq!(got.key, key(Some(20), Gpu::Auto, Window::Shown));
        assert!((got.saving - 0.21).abs() < 1e-9);
        assert_eq!(m.lighter(Power::Ac, &now, true, true, RoomLimit::Ram, 3, none, 10), None, "the saving counts on the limiting resource");
        let one_more = |k: &BucketKey, _: &Cost| Some(if k.fps == FpsBucket::To30 { 4 } else { 3 });
        assert_eq!(m.lighter(Power::Ac, &now, true, true, RoomLimit::Ram, 3, one_more, 10).map(|l| (l.key.fps, l.more)), Some((FpsBucket::To30, 4)), "+1 room is enough");
        assert_eq!(m.lighter(Power::Ac, &now, false, true, RoomLimit::Cpu, 3, none, 10), None, "the user set an FPS cap");
        measured(&mut m, key(None, Gpu::PowerSaving, Window::Shown), 0.5, 1_000.0);
        assert_eq!(m.lighter(Power::Ac, &now, false, true, RoomLimit::Cpu, 3, none, 10).map(|l| l.key.lane), Some(Gpu::PowerSaving));
        assert_eq!(m.lighter(Power::Ac, &now, false, false, RoomLimit::Cpu, 3, none, 10), None, "the user chose a graphics card");
        measured(&mut m, key(Some(10), Gpu::Auto, Window::Minimized), 0.1, 500.0);
        assert_eq!(m.lighter(Power::Ac, &key(Some(10), Gpu::Auto, Window::Shown), true, true, RoomLimit::Cpu, 3, none, 10), None, "another window, and no measured base");
        let mut thin = Model::default();
        measured(&mut thin, now, 1.0, 1_000.0);
        thin.add(Power::Ac, &key(Some(10), Gpu::Auto, Window::Shown), sample(0.1, 500.0, 1));
        assert_eq!(thin.lighter(Power::Ac, &now, true, true, RoomLimit::Cpu, 3, none, 10), None, "an estimate never suggests");
    }

    #[test]
    fn a_dismissed_suggestion_stays_hidden_for_24_hours_and_picks_survive_json() {
        let mut m = Model::default();
        m.hide("1818/20/auto/shown", 1_000);
        assert!(m.hidden("1818/20/auto/shown", 1_000 + HIDE_MS - 1));
        assert!(!m.hidden("1818/20/auto/shown", 1_000 + HIDE_MS));
        assert!(!m.hidden("other", 1_000));
        m.hide("next", 1_000 + HIDE_MS);
        assert_eq!(m.hidden.len(), 1, "expired ones are dropped");
        m.launch.insert(77, SavedPick { fps_cap: Some(20), gpu: Some(Gpu::PowerSaving), place_id: Some(1818), at: 5 });
        let raw = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<Model>(&raw).unwrap(), m);
        assert_eq!(BucketKey::parse("20/powerSaving/micro"), Some(key(Some(20), Gpu::PowerSaving, Window::Micro)));
        assert_eq!(BucketKey::parse("20/powerSaving/micro/x"), None);
        assert_eq!(BucketKey::parse("7"), None);
    }
}
