//! Only numeric facts cross this boundary. Never queue an EVENT_RECORD or
//! its payload. Kernel addresses and IRPs are transient correlation keys.
#![cfg_attr(not(any(windows, test)), allow(dead_code))]
use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Event {
    pub qpc: u64,
    pub cpu: u16,
    pub source: Source,
    pub id: u16,
    pub opcode: u8,
    pub version: u8,
    pub pid: u32,
    pub tid: u32,
    pub data: Data,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Data {
    Process {
        created: u64,
    },
    Thread,
    Switch {
        old: u32,
    },
    Ready,
    DiskStart {
        key: u64,
    },
    DiskDone {
        key: u64,
        disk: u32,
        bytes: u32,
        ticks: u64,
    },
    Disk {
        disk: u32,
        bytes: u32,
        ticks: u64,
    },
    File {
        key: u64,
        bytes: u32,
    },
    End {
        key: u64,
        status: u32,
    },
    Net {
        size: u32,
        send: Option<(u32, u32)>,
    },
    Interrupt {
        entry: u64,
        routine: u64,
    },
    Module {
        base: u64,
        len: u64,
        name: [u8; 48],
    },
    Pages {
        free: u64,
        zero: u64,
        commit: u64,
    },
    Swap,
    Allocation {
        requested: u64,
        duration: u64,
        allocated: Option<u64>,
    },
    Free {
        bytes: u64,
    },
    Virtual {
        bytes: u64,
    },
    Page,
    Hard {
        entry: u64,
        bytes: u32,
    },
}
impl Event {
    pub fn anomaly(&self, clock: Clock, threshold: u32) -> bool {
        let ticks = match self.data {
            Data::Net { .. } => return matches!(self.id, 14 | 30),
            Data::Interrupt { entry, .. } | Data::Hard { entry, .. } => self.qpc.checked_sub(entry),
            Data::Disk { ticks, .. } | Data::DiskDone { ticks, .. } => Some(ticks),
            Data::Allocation { duration, .. } => return duration >= u64::from(threshold),
            _ => None,
        };
        ticks
            .and_then(|n| clock.micros(n))
            .is_some_and(|n| n >= u64::from(threshold))
    }
}

// For manifest events use EventDescriptor.Id. For classic events use Opcode.
pub(crate) struct Header {
    pub source: Source,
    pub id: u16,
    pub opcode: u8,
    pub version: u8,
    pub qpc: u64,
    pub cpu: u16,
    pub pid: u32,
    pub tid: u32,
    pub width: usize,
}
impl Header {
    pub fn decode(self, p: &[u8]) -> Option<Event> {
        let u32_at = |i: usize| Some(u32::from_le_bytes(p.get(i..i + 4)?.try_into().ok()?));
        let u64_at = |i: usize| Some(u64::from_le_bytes(p.get(i..i + 8)?.try_into().ok()?));
        let w = self.width;
        let ptr = |i| match w {
            4 => u32_at(i).map(u64::from),
            8 => u64_at(i),
            _ => None,
        };
        let (mut pid, mut tid) = (0, 0);
        let (id, v) = (self.id, self.version);
        let data = match (self.source, id, v) {
            (Source::Process, 1, 0..=4) | (Source::Process, 2, 0..=2) => {
                pid = u32_at(0)?;
                let seq = (id == 1 && v >= 3) || (id == 2 && v >= 2);
                let created = u64_at(if seq { 12 } else { 4 })?;
                if created == 0 {
                    return None;
                }
                Data::Process { created }
            }
            (Source::Process, 3 | 4, 0..=1) => {
                pid = u32_at(0)?;
                tid = u32_at(4)?;
                Data::Thread
            }
            // The v5 record retains the two leading DWORDs. PerfView
            // validates at least 24 bytes for versions after v2.
            (Source::Thread, 36, 5) if p.len() < 24 => return None,
            (Source::Thread, 36, 2..=5) => {
                tid = u32_at(0)?;
                Data::Switch { old: u32_at(4)? }
            }
            (Source::Thread, 50, 2..=3) => {
                tid = u32_at(0)?;
                Data::Ready
            }
            // Completion context is not necessarily the issuing task.
            (Source::DiskIo, 12 | 13, 2..=3) => {
                if v == 3 {
                    tid = u32_at(w)?;
                }
                Data::DiskStart { key: ptr(0)? }
            }
            (Source::DiskIo, 10 | 11, 2..=3) => {
                if v == 3 {
                    tid = u32_at(32 + 2 * w)?;
                }
                Data::DiskDone {
                    key: ptr(24 + w)?,
                    disk: u32_at(0)?,
                    bytes: u32_at(8)?,
                    ticks: u64_at(24 + 2 * w)?,
                }
            }
            (Source::Disk, 10 | 11, 0) => Data::Disk {
                disk: u32_at(0)?,
                bytes: u32_at(8)?,
                ticks: u64_at(24 + 2 * w)?,
            },
            (Source::File, 15 | 16, 0..=1) => {
                let offset = if v == 0 { 8 + w } else { 8 + 3 * w };
                tid = u32_at(offset)?;
                if tid == self.tid {
                    pid = self.pid;
                }
                Data::File {
                    key: ptr(8)?,
                    bytes: u32_at(if v == 0 { 8 + 4 * w } else { offset + 4 })?,
                }
            }
            (Source::File, 24, 0) => Data::End {
                key: ptr(0)?,
                status: u32_at(2 * w)?,
            },
            (Source::Network, 10..=16 | 26..=32 | 42 | 43 | 58 | 59, 0) => {
                pid = u32_at(0)?;
                let send = if matches!(id, 10 | 26) {
                    let i = if id == 10 { 20 } else { 44 };
                    Some((u32_at(i)?, u32_at(i + 4)?))
                } else {
                    None
                };
                Data::Net {
                    size: u32_at(4)?,
                    send,
                }
            }
            (Source::Perf, 66..=69, 1..=3) => Data::Interrupt {
                entry: u64_at(0)?,
                routine: ptr(8)?,
            },
            (Source::Image, 2 | 3 | 10, 2..=3) => {
                let base = ptr(0)?;
                let len = ptr(w)?;
                // Keep only a restricted ASCII driver basename. Never retain a path.
                let mut name = [0u8; 48];
                if id != 2 && matches!(u32_at(2 * w)?, 0 | 4) {
                    let mut i = 0;
                    for pair in p.get(3 * w + 32..)?.as_chunks::<2>().0 {
                        let ch = u16::from_le_bytes([pair[0], pair[1]]);
                        if ch == 0 {
                            break;
                        }
                        if matches!(ch, 92 | 47) {
                            i = 0;
                            name.fill(0);
                            continue;
                        }
                        if i >= name.len()
                            || ch > 127
                            || !((ch as u8).is_ascii_alphanumeric() || b"._-".contains(&(ch as u8)))
                        {
                            i = name.len() + 1;
                            continue;
                        }
                        name[i] = ch as u8;
                        i += 1;
                    }
                    if i > name.len() || i < 5 || !name[i - 4..i].eq_ignore_ascii_case(b".sys") {
                        name.fill(0)
                    }
                }
                Data::Module { base, len, name }
            }
            (Source::Memory | Source::Info, 1, 1) => {
                let levels = usize::from(*p.first()?);
                Data::Pages {
                    zero: ptr(1)?,
                    free: ptr(1 + w)?,
                    commit: ptr(1 + (9 + 2 * levels) * w)?,
                }
            }
            (Source::Memory, 4..=7, 0..=1) => {
                pid = u32_at(0)?;
                Data::Swap
            }
            (Source::Memory, 10 | 11, 0..=1) => {
                pid = self.pid;
                tid = self.tid;
                Data::Allocation {
                    requested: u64_at(8)?,
                    duration: u64_at(0)?,
                    allocated: if id == 10 && v == 1 {
                        Some(u64_at(48 + w)?)
                    } else {
                        None
                    },
                }
            }
            (Source::Memory, 14 | 15, 0) => {
                pid = self.pid;
                tid = self.tid;
                Data::Free {
                    bytes: if id == 14 { ptr(w)? } else { u64_at(w)? },
                }
            }
            (Source::Fault, 10..=15, 2..=3) => {
                ptr(w)?;
                pid = self.pid;
                tid = self.tid;
                Data::Page
            }
            (Source::Fault, 32, 2..=3) => {
                tid = u32_at(16 + 2 * w)?;
                Data::Hard {
                    entry: u64_at(0)?,
                    bytes: u32_at(20 + 2 * w)?,
                }
            }
            (Source::Fault, 98 | 99, 2..=3) => {
                pid = u32_at(2 * w)?;
                Data::Virtual { bytes: ptr(w)? }
            }
            _ => return None,
        };
        if pid == u32::MAX {
            pid = 0
        }
        if tid == u32::MAX {
            tid = 0
        }
        Some(Event {
            qpc: self.qpc,
            cpu: self.cpu,
            source: self.source,
            id,
            opcode: self.opcode,
            version: v,
            pid,
            tid,
            data,
        })
    }
}
