//! Opt-in Sentinel diagnostics. No automatic startup, file logger or GPU session.
use astral_sentinel::v1::*;
use serde::Serialize;
use std::collections::VecDeque;

mod decode;
mod provider;
mod timeline;
pub use provider::*;
pub use timeline::{correlate, Coincidence, Summary};
#[cfg(windows)]
mod windows;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Profile {
    Lifecycle,
    Disk,
    File,
    Network,
    Memory,
    Scheduling,
    Interrupts,
    Faults,
    FrameContext,
    MemoryInfo,
    DiskRequests,
}

pub const PROFILES: [Profile; 11] = [
    Profile::Lifecycle,
    Profile::Disk,
    Profile::File,
    Profile::Network,
    Profile::Memory,
    Profile::Scheduling,
    Profile::Interrupts,
    Profile::Faults,
    Profile::FrameContext,
    Profile::MemoryInfo,
    Profile::DiskRequests,
];

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Config {
    pub profile: Profile,
    pub duration_ms: u32,
    pub buffer_kib: u32,
    pub buffers: u32,
    pub capacity: usize,
    /// Keep the last records until a retransmission or slow disk/DPC/ISR event.
    /// Reserve one quarter of the ring for evidence following that event.
    pub rolling_threshold_us: Option<u32>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            profile: Profile::Lifecycle,
            duration_ms: 2000,
            buffer_kib: 64,
            buffers: 64,
            capacity: 4096,
            rolling_threshold_us: None,
        }
    }
}

impl Config {
    /// One shared ETW acquisition lease. The host must supply its own
    /// Conditions and advance/revoke the lease. Event times are not polled.
    pub fn budget(&self) -> Result<astral_sentinel::admission::Budget, Fault> {
        use astral_sentinel::admission::{Activity, Budget};
        self.validate()?;
        Ok(Budget {
            activities: [Activity::Etw, Activity::HighFrequency].into(),
            duration_us: u64::from(self.duration_ms) * 1000 + 5_000_000,
            period_us: 100,
            series: 1,
            write_bytes: [0, 0],
            exclusive: vec!["AstralForge.Sentinel.T5".into()],
        })
    }

    pub fn validate(&self) -> Result<(), Fault> {
        let max_ms = match self.profile {
            Profile::Lifecycle | Profile::MemoryInfo => 15000,
            Profile::Disk | Profile::Network | Profile::Memory => 5000,
            _ => 2000,
        };
        if !(100..=max_ms).contains(&self.duration_ms)
            || !matches!(self.buffer_kib, 32 | 64 | 128)
            || !(8..=128).contains(&self.buffers)
            || self.buffer_kib * self.buffers > 8192
            || !(64..=16384).contains(&self.capacity)
            || self
                .rolling_threshold_us
                .is_some_and(|n| !(1..=1_000_000).contains(&n))
        {
            return Err(Fault::Invalid);
        }
        Ok(())
    }
}

impl Profile {
    pub fn system(self) -> bool {
        matches!(
            self,
            Self::Scheduling
                | Self::Interrupts
                | Self::Faults
                | Self::FrameContext
                | Self::DiskRequests
        )
    }
    fn sources(self) -> &'static [Source] {
        use Source::*;
        match self {
            Self::Lifecycle => &[Process],
            Self::Disk => &[Disk],
            Self::File => &[File],
            Self::Network => &[Network],
            Self::Memory => &[Memory],
            Self::Scheduling => &[Process, Thread],
            Self::Interrupts => &[Perf, Image],
            Self::Faults => &[Process, Fault],
            Self::MemoryInfo => &[Info],
            Self::DiskRequests => &[Process, DiskIo],
            Self::FrameContext => &[Process, Thread, DiskIo, Perf],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Process,
    Disk,
    File,
    Network,
    Memory,
    Thread,
    Perf,
    Fault,
    Image,
    Info,
    DiskIo,
}

impl Source {
    fn guid(self) -> u128 {
        match self {
            Self::Process => 0x22fb2cd6_0e7b_422b_a0c7_2fad1fd0e716,
            Self::Disk => 0xc7bde69a_e1e0_4177_b6ef_283ad1525271,
            Self::File => 0xedd08927_9cc4_4e65_b970_c2560fb5c289,
            Self::Network => 0x7dd42a49_5329_4832_8dfd_43d979153a88,
            Self::DiskIo => 0x3d6fa8d4_fe05_11d0_9dda_00c04fd7ba7c,
            Self::Memory | Self::Info => 0xd1d93ef7_e1f2_4f45_9943_03d245fe6c00,
            Self::Thread => 0x3d6fa8d1_fe05_11d0_9dda_00c04fd7ba7c,
            Self::Perf => 0xce1dbfb4_137e_4da6_87b0_3f59aa102cbc,
            Self::Fault => 0x3d6fa8d3_fe05_11d0_9dda_00c04fd7ba7c,
            Self::Image => 0x2cb15d1d_5fc1_11d2_abe1_00a0c911f518,
        }
    }

    // Manifest keyword mask and event-ID allowlist. Classic sources use
    // system logger flags with a second opcode filter at the consumer.
    fn filter(self) -> (u64, &'static [u16]) {
        match self {
            Self::Process => (0x30, &[1, 2, 3, 4]),
            Self::Disk => (0, &[10, 11]),
            Self::File => (0x340, &[15, 16, 24]),
            Self::Network => (
                0x30,
                &[
                    10, 11, 12, 13, 14, 15, 16, 26, 27, 28, 29, 30, 31, 32, 42, 43, 58, 59,
                ],
            ),
            Self::Info => (0x20, &[1]),
            Self::DiskIo => (0, &[10, 11, 12, 13]),
            Self::Memory => (0x2a0, &[1, 4, 5, 6, 7, 10, 11, 14, 15]),
            Self::Thread => (0, &[36, 50]),
            Self::Perf => (0, &[66, 67, 68, 69]),
            Self::Fault => (0, &[10, 11, 12, 13, 14, 15, 32, 98, 99]),
            Self::Image => (0, &[2, 3, 10]),
        }
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    fn classic(self) -> bool {
        matches!(
            self,
            Self::Thread | Self::Perf | Self::Fault | Self::Image | Self::DiskIo
        )
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Loss {
    pub events: u32,
    pub realtime_buffers: u32,
    pub log_buffers: u32,
    pub rejected: u32,
    pub dropped: u32,
    pub rotated: u32,
    pub clock_step: bool,
}
impl Loss {
    pub fn incomplete(&self) -> bool {
        self.events | self.realtime_buffers | self.log_buffers | self.rejected | self.dropped != 0
            || self.clock_step
    }
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
#[derive(Clone, Copy, Debug)]
struct Clock {
    qpc: u64,
    hz: u64,
    uncertainty_us: u64,
}
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
impl Clock {
    fn micros(self, ticks: u64) -> Option<u64> {
        (u128::from(ticks) * 1_000_000)
            .checked_div(u128::from(self.hz))?
            .try_into()
            .ok()
    }
    fn offset(self, t: u64) -> Option<u64> {
        self.micros(t.checked_sub(self.qpc)?)
    }
}

#[cfg(any(windows, test))]
struct Ring {
    data: VecDeque<decode::Event>,
    config: Config,
    loss: Loss,
    seen: u32,
    after: Option<usize>,
}
#[cfg(any(windows, test))]
impl Ring {
    fn new(config: Config) -> Self {
        Self {
            data: VecDeque::with_capacity(config.capacity),
            config,
            loss: Loss::default(),
            seen: 0,
            after: None,
        }
    }
    fn full(&self) -> bool {
        self.seen >= 131072
            || self.after == Some(0)
            || (self.config.rolling_threshold_us.is_none()
                && self.data.len() == self.config.capacity)
    }
    fn push(&mut self, event: decode::Event, clock: Clock) {
        if self.full() {
            self.loss.dropped = self.loss.dropped.saturating_add(1);
            return;
        }
        let n = self.config.capacity;
        if let Some(threshold) = self.config.rolling_threshold_us {
            if let Some(left) = &mut self.after {
                *left -= 1;
            } else {
                if self.data.len() >= n - n / 4 {
                    self.data.pop_front();
                    self.loss.rotated += 1;
                }
                if event.anomaly(clock, threshold) {
                    self.after = Some(n / 4);
                }
            }
        }
        self.data.push_back(event);
    }
}
