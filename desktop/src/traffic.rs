use chrono::{DateTime, Utc};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        mpsc::{self, Sender},
    },
    time::{Duration, Instant},
};

pub const DAY: i64 = 86_400_000;
pub const PRESETS: [(i64, &str); 11] = [
    (60, "1 分钟"),
    (300, "5 分钟"),
    (900, "15 分钟"),
    (1800, "30 分钟"),
    (3600, "1 小时"),
    (10800, "3 小时"),
    (21600, "6 小时"),
    (43200, "12 小时"),
    (86400, "24 小时"),
    (604800, "7 天"),
    (2592000, "30 天"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Filter {
    Recent(usize),
    Fixed(i64, i64),
}

impl Default for Filter {
    fn default() -> Self {
        Self::Recent(4)
    }
}

impl Filter {
    pub fn bounds(self, now: i64) -> (i64, i64) {
        match self {
            Self::Recent(i) => (now - PRESETS[i].0 * 1000, now),
            Self::Fixed(start, end) => (start, end),
        }
    }
}

#[derive(Clone)]
pub struct Sample {
    pub at: Instant,
    pub session: String,
    pub bytes: [u64; 2],
}

impl Sample {
    pub fn read(session: String, received: &str, sent: &str) -> Option<Self> {
        Some(Self {
            at: Instant::now(),
            session,
            bytes: [received.parse().ok()?, sent.parse().ok()?],
        })
    }
}

// One valid interval. Persist deltas only. Never store the process, interface or account.
#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub time: i64,
    delta: [u64; 2],
    millis: u32,
    pub gap: bool,
}

impl Record {
    pub fn rates(self) -> [f64; 2] {
        self.delta.map(|n| n as f64 * 1000. / self.millis as f64)
    }

    fn parse(line: &str) -> Option<Self> {
        let mut f = line.split('\t');
        let time = f.next()?.parse().ok()?;
        let millis = f.next()?.parse().ok()?;
        let delta = [f.next()?.parse().ok()?, f.next()?.parse().ok()?];
        let gap = match f.next()? {
            "0" => false,
            "1" => true,
            _ => return None,
        };
        (f.next().is_none() && (1000..=15000).contains(&millis)).then_some(Self {
            time,
            millis,
            delta,
            gap,
        })
    }
}

#[derive(Default)]
struct Counter {
    last: Option<(Sample, i64)>,
    current: Option<[f64; 2]>,
}

impl Counter {
    fn sample(&mut self, next: Option<Sample>, time: i64) -> Option<Record> {
        let Some(next) = next else {
            *self = Self::default();
            return None;
        };
        let mut record = None;
        if let Some((prev, previous_time)) = &self.last {
            let elapsed = next.at.saturating_duration_since(prev.at);
            let wall = time - previous_time;
            if next.session == prev.session
                && elapsed <= Duration::from_secs(15)
                && next.bytes[0] >= prev.bytes[0]
                && next.bytes[1] >= prev.bytes[1]
                && (0..=15000).contains(&wall)
                && (wall - elapsed.as_millis() as i64).abs() < 1000
            {
                if elapsed < Duration::from_secs(1) {
                    return None;
                }
                record = Some(Record {
                    time,
                    millis: elapsed.as_millis() as u32,
                    delta: [0, 1].map(|i| next.bytes[i] - prev.bytes[i]),
                    gap: self.current.is_none(),
                });
            }
        }
        self.current = record.map(Record::rates);
        self.last = Some((next, time));
        record
    }
}

// UTC daily files make a custom date range independent of time-zone changes.
// Only days needed for the selected period and today's live data stay in memory.
#[derive(Default)]
struct Archive {
    dir: PathBuf,
    days: BTreeMap<i64, Vec<Record>>,
    read_error: bool,
    write_error: bool,
}

impl Archive {
    fn path(&self, day: i64) -> PathBuf {
        let date = DateTime::from_timestamp_millis(day * DAY)
            .unwrap()
            .date_naive();
        self.dir.join(format!("{date}.tsv"))
    }

    fn load(&mut self, day: i64) {
        if self.days.contains_key(&day) {
            return;
        }
        let mut rows = Vec::new();
        match fs::read(self.path(day)) {
            Ok(data) => {
                let mut gap = false;
                for line in data.split(|b| *b == b'\n').filter(|s| !s.is_empty()) {
                    let row = std::str::from_utf8(line).ok().and_then(Record::parse);
                    if let Some(mut row) = row.filter(|r| r.time.div_euclid(DAY) == day) {
                        row.gap |= gap;
                        rows.push(row);
                        gap = false;
                    } else {
                        self.read_error = true;
                        gap = true;
                    }
                }
                rows.sort_by_key(|r| r.time);
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => self.read_error = true,
        }
        self.days.insert(day, rows);
    }

    fn append(&mut self, row: Record) {
        let day = row.time.div_euclid(DAY);
        self.load(day);
        let rows = self.days.get_mut(&day).unwrap();
        let index = rows.partition_point(|r| r.time <= row.time);
        rows.insert(index, row);
        if self.save(day, row).is_err() {
            self.write_error = true;
        }
    }

    fn save(&self, day: i64, row: Record) -> io::Result<()> {
        let mut dir = fs::DirBuilder::new();
        let mut file = OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
            dir.mode(0o700);
            file.mode(0o600);
        }
        dir.recursive(true).create(&self.dir)?;
        let mut out = file.create(true).append(true).open(self.path(day))?;
        let [down, up] = row.delta;
        // Separate a new session from a potentially truncated final line.
        let separator = if row.gap { "\n" } else { "" };
        let line = format!(
            "{separator}{}\t{}\t{down}\t{up}\t{}\n",
            row.time,
            row.millis,
            u8::from(row.gap)
        );
        out.write_all(line.as_bytes())
    }

    fn query(&mut self, filter: Filter, now: i64) -> Chart {
        let (start, end) = filter.bounds(now);
        let from = start.div_euclid(DAY);
        let to = end.min(now).div_euclid(DAY);
        self.days
            .retain(|day, _| (from..=to).contains(day) || *day == now.div_euclid(DAY));
        let mut chart = Chart {
            start,
            end,
            ..Chart::default()
        };
        for day in from..=to {
            self.load(day);
            let rows = &self.days[&day];
            let a = rows.partition_point(|r| r.time < start);
            let b = rows.partition_point(|r| r.time <= end.min(now));
            chart.add(&rows[a..b]);
        }
        chart
    }
}

#[derive(Default)]
pub struct Chart {
    pub start: i64,
    pub end: i64,
    pub peak: [f64; 2],
    pub total: [u64; 2],
    pub points: Vec<Record>,
    pub observed_ms: u64,
}

impl Chart {
    fn add(&mut self, rows: &[Record]) {
        // Preserve endpoints and independent extrema in each time bin. Always
        // begin a new line after a reset, missing sample or application restart.
        let bin = |r: &Record| (r.time - self.start) * 160 / (self.end - self.start);
        for group in rows.chunk_by(|a, b| !b.gap && b.time - a.time <= 15000 && bin(a) == bin(b)) {
            let mut keep = [0, 0, 0, 0, 0, group.len() - 1];
            for (j, r) in group.iter().enumerate() {
                let rates = r.rates();
                self.observed_ms += r.millis as u64;
                for i in 0..2 {
                    self.total[i] = self.total[i].saturating_add(r.delta[i]);
                    self.peak[i] = self.peak[i].max(rates[i]);
                    if rates[i] < group[keep[2 * i]].rates()[i] {
                        keep[2 * i] = j;
                    }
                    if rates[i] > group[keep[2 * i + 1]].rates()[i] {
                        keep[2 * i + 1] = j;
                    }
                }
            }
            keep.sort_unstable();
            let mut previous = None;
            for j in keep {
                if previous == Some(j) {
                    continue;
                }
                let mut row = group[j];
                if j == 0
                    && self
                        .points
                        .last()
                        .is_some_and(|r| row.time - r.time > 15000)
                {
                    row.gap = true;
                }
                self.points.push(row);
                previous = Some(j);
            }
        }
    }
}

#[derive(Default)]
pub struct View {
    pub chart: Chart,
    pub current: Option<[f64; 2]>,
    pub counters: Option<[u64; 2]>,
    pub error: Option<&'static str>,
    pub filter: Filter,
}

pub enum Request {
    Sample(Option<Sample>, i64),
    Select(Filter),
}

pub type Latest = Arc<Mutex<Option<View>>>;

pub fn start(ctx: eframe::egui::Context, path: PathBuf) -> (Sender<Request>, Latest) {
    let (tx, requests) = mpsc::channel();
    let latest = Latest::default();
    let results = latest.clone();
    std::thread::spawn(move || {
        let mut archive = Archive {
            dir: path,
            ..Default::default()
        };
        let mut counter = Counter::default();
        let mut filter = Filter::default();
        while let Ok(request) = requests.recv() {
            let now = match request {
                Request::Sample(sample, time) => {
                    if let Some(row) = counter.sample(sample, time) {
                        archive.append(row);
                    }
                    time
                }
                Request::Select(selected) => {
                    filter = selected;
                    Utc::now().timestamp_millis()
                }
            };
            let chart = archive.query(filter, now);
            let view = View {
                chart,
                filter,
                current: counter.current,
                counters: counter.last.as_ref().map(|(s, _)| s.bytes),
                error: if archive.write_error {
                    Some("部分流量未保存，请检查磁盘和权限")
                } else if archive.read_error {
                    Some("部分历史记录无法读取")
                } else {
                    None
                },
            };
            *results.lock().unwrap() = Some(view);
            ctx.request_repaint();
        }
    });
    (tx, latest)
}

pub fn amount(mut value: f64) -> String {
    for unit in ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"] {
        if value < 1024. || unit == "EiB" {
            let precision = if unit == "B" || value >= 100. {
                0
            } else if value >= 10. {
                1
            } else {
                2
            };
            return format!("{value:.precision$} {unit}");
        }
        value /= 1024.;
    }
    unreachable!()
}

pub fn speed(value: f64) -> String {
    format!("{}/s", amount(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(time: i64, down: u64, up: u64) -> Record {
        Record {
            time,
            delta: [down, up],
            millis: 4000,
            gap: false,
        }
    }

    #[test]
    fn reconnect_midnight_and_restart_preserve_deltas_only() {
        let temp = tempfile::tempdir().unwrap();
        let open = || Archive {
            dir: temp.path().join("traffic-v1"),
            ..Default::default()
        };
        let mut store = open();
        let mut counter = Counter::default();
        let start = Instant::now();
        let t = 20000 * DAY - 6000;
        let sample = |ms, bytes| {
            Some(Sample {
                at: start + Duration::from_millis(ms),
                session: "secret-name".into(),
                bytes,
            })
        };
        assert!(counter.sample(sample(0, [5_000_000_000, 10]), t).is_none());
        assert!(
            counter
                .sample(sample(50, [5_000_000_001, 11]), t + 50)
                .is_none()
        );
        store.append(
            counter
                .sample(sample(2500, [5_000_002_560, 15]), t + 2500)
                .unwrap(),
        );
        assert_eq!(counter.current, Some([1024., 2.]));
        counter.sample(None, t + 3000);
        assert!(counter.current.is_none());
        assert!(counter.sample(sample(4000, [125, 200]), t + 4000).is_none());
        store.append(counter.sample(sample(8000, [225, 220]), t + 8000).unwrap());
        store.append(
            counter
                .sample(sample(12000, [225, 220]), t + 12000)
                .unwrap(),
        );
        assert_eq!(counter.current, Some([0., 0.]));
        assert!(!store.write_error);
        let first_day = store.path(19999);
        let saved = fs::read_to_string(&first_day).unwrap();
        assert!(!saved.contains("secret") && !saved.contains("5000002560"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                first_day.metadata().unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        drop(store);
        let mut reopened = open();
        let chart = reopened.query(Filter::Recent(9), t + 20000);
        assert_eq!(chart.total, [2660, 25]);
        assert_eq!(chart.peak, [1024., 5.]);
        assert_eq!(chart.observed_ms, 10500);
        assert_eq!(
            chart.points.iter().map(|r| r.gap).collect::<Vec<_>>(),
            [true, true, false]
        );
        assert_eq!(
            reopened
                .query(Filter::Fixed(t + 7000, t + 9999), t + 20000)
                .total,
            [100, 20]
        );
        assert!(
            reopened
                .query(Filter::Recent(10), t + 50 * DAY)
                .points
                .is_empty()
        );
        assert_eq!(
            reopened
                .query(Filter::Fixed(t, t + 12000), t + 50 * DAY)
                .total,
            [2660, 25]
        );
    }

    #[test]
    fn reset_or_sleep_never_creates_spikes() {
        let mut counter = Counter::default();
        let start = Instant::now();
        for (ms, session, n) in [
            (0, "a", 4),
            (4000, "b", 12345),
            (8000, "b", 0),
            (30000, "b", 99999),
        ] {
            let sample = Sample {
                at: start + Duration::from_millis(ms),
                session: session.into(),
                bytes: [n, 0],
            };
            assert!(counter.sample(Some(sample), ms as i64).is_none());
            assert!(counter.current.is_none());
        }
        assert!(Sample::read("a".into(), "-", "1").is_none());
        assert_eq!(speed(0.), "0 B/s");
        assert_eq!(speed(1536.), "1.50 KiB/s");
        assert_eq!(amount(5. * 1024_f64.powi(3)), "5.00 GiB");
    }

    #[test]
    fn periods_filter_by_timestamp_even_when_disconnected() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Archive {
            dir: temp.path().into(),
            ..Default::default()
        };
        let now = 20000 * DAY;
        for age in [0, 7 * DAY, 7 * DAY + 1, 30 * DAY, 30 * DAY + 1] {
            store.append(row(now - age, 4, 8));
        }
        assert_eq!(store.query(Filter::Recent(9), now).total, [8, 16]);
        let chart = store.query(Filter::Recent(10), now);
        assert_eq!(chart.total, [16, 32]);
        assert!(chart.points[1].gap);
        assert_eq!(
            store
                .query(Filter::Fixed(now - 7 * DAY, now - 1), now)
                .total,
            [4, 8]
        );
        assert!(store.days.len() <= 8);
    }

    #[test]
    fn compressed_month_keeps_independent_peaks_and_totals() {
        let mut chart = Chart {
            start: 0,
            end: 30 * DAY,
            ..Default::default()
        };
        for day in 0..30 {
            let mut rows = (1..=21600)
                .map(|i| row(day * DAY + i * 4000, 4, 8))
                .collect::<Vec<_>>();
            if day == 14 {
                rows[801].delta[0] = 4000;
                rows[805].delta[1] = 8000;
            }
            chart.add(&rows);
        }
        assert_eq!(chart.peak, [1000., 2000.]);
        assert_eq!(chart.total, [4 * 648000 + 3996, 8 * 648000 + 7992]);
        assert!(chart.points.len() < 1200);
        assert!(chart.points.iter().any(|r| r.delta[0] == 4000));
        assert!(chart.points.iter().any(|r| r.delta[1] == 8000));
        assert!(!chart.points.iter().any(|r| r.gap));
        assert!(chart.points.windows(2).all(|p| p[0].time < p[1].time));
    }

    #[test]
    fn corrupt_rows_are_skipped_and_unwritable_storage_keeps_the_chart() {
        let tmp = tempfile::tempdir().unwrap();
        let mut store = Archive {
            dir: tmp.path().into(),
            ..Default::default()
        };
        let path = store.path(0);
        fs::write(
            &path,
            b"4000\t4000\t4\t8\t1\ninvalid\n8000\t4000\t5\t1\t0\n",
        )
        .unwrap();
        let chart = store.query(Filter::Fixed(1, 9000), 9000);
        assert!(store.read_error);
        assert_eq!(chart.total, [9, 9]);
        assert!(chart.points[1].gap);
        let mut blocked = Archive {
            dir: path,
            ..Default::default()
        };
        blocked.append(row(4000, 42, 43));
        assert!(blocked.write_error);
        assert_eq!(blocked.query(Filter::Fixed(1, 8000), 8000).total, [42, 43]);
    }
}
