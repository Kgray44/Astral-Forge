//! Provider-scoped System log summaries. Never render message, user or payload.
use super::*;
use windows_sys::Win32::System::EventLog::*;
const FILTERS: &[(&str, &str, &str)] = &[
    ("whea", "Microsoft-Windows-WHEA-Logger", ""),
    (
        "power_loss",
        "Microsoft-Windows-Kernel-Power",
        " and EventID=41",
    ),
    ("unexpected_shutdown", "EventLog", " and EventID=6008"),
    ("display_recovery", "Display", " and EventID=4101"),
    ("nvme_reset", "stornvme", " and EventID=129"),
    ("sata_reset", "storahci", " and EventID=129"),
    ("disk_retry", "disk", " and EventID=153"),
    (
        "driver_load",
        "Microsoft-Windows-Kernel-PnP",
        " and EventID=219",
    ),
    (
        "bugcheck",
        "Microsoft-Windows-WER-SystemErrorReporting",
        " and EventID=1001",
    ),
];
struct Event(EVT_HANDLE);
impl Event {
    fn open(h: EVT_HANDLE) -> Result<Self, Quality> {
        if h == 0 {
            Err(last_error())
        } else {
            Ok(Self(h))
        }
    }
}
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            EvtClose(self.0);
        }
    }
}
fn render(ctx: &Event, event: &Event, provider: &str) -> Reading {
    let (mut bytes, mut n) = (0, 0);
    let mut data = vec![EVT_VARIANT::default(); 1024];
    let ok = unsafe {
        EvtRender(
            ctx.0,
            event.0,
            EvtRenderEventValues,
            std::mem::size_of_val(data.as_slice()) as u32,
            data.as_mut_ptr().cast(),
            &mut bytes,
            &mut n,
        )
    };
    if ok == 0 {
        return Err(last_error());
    }
    let property = |index: i32, kind: i32| {
        data.get(index as usize)
            .filter(|p| index < n as i32 && p.Type == kind as u32)
            .map(|p| p.Anonymous)
            .ok_or(Quality::Invalid)
    };
    let (id, record, level, time) = unsafe {
        (
            property(EvtSystemEventID, EvtVarTypeUInt16)?.UInt16Val,
            property(EvtSystemEventRecordId, EvtVarTypeUInt64)?.UInt64Val,
            property(EvtSystemLevel, EvtVarTypeByte)?.ByteVal,
            property(EvtSystemTimeCreated, EvtVarTypeFileTime)?.FileTimeVal,
        )
    };
    Ok(Value::Event(BTreeMap::from([
        ("provider".into(), provider.into()),
        ("event_id".into(), id.to_string()),
        ("level".into(), level.to_string()),
        ("record_id".into(), record.to_string()),
        ("created_filetime".into(), time.to_string()),
    ])))
}
fn recent(
    ctx: &Event,
    filter: &str,
    provider: &str,
    c: &Cancellation,
) -> Result<(u32, Reading), Quality> {
    let query = Event::open(unsafe {
        EvtQuery(
            0,
            windows_sys::w!("System"),
            wide(filter).as_ptr(),
            EvtQueryChannelPath | EvtQueryReverseDirection,
        )
    })?;
    let mut latest = Err(Quality::Missing);
    for i in 0..64 {
        if c.check().is_err() {
            return Err(Quality::Unavailable);
        }
        let (mut h, mut n) = (0, 0);
        if unsafe { EvtNext(query.0, 1, &mut h, 250, 0, &mut n) } == 0 {
            let code = unsafe { GetLastError() };
            return if code == 259 {
                Ok((i, latest))
            } else {
                Err(win_error(code))
            };
        }
        let evt = Event::open(h)?;
        if i == 0 {
            latest = render(ctx, &evt, provider)
        }
    }
    Ok((64, latest))
}
pub fn read(f: &mut Frame) -> Result<(), Fault> {
    let ctx =
        Event::open(unsafe { EvtCreateRenderContext(0, std::ptr::null(), EvtRenderContextSystem) })
            .map_err(fault)?;
    f.source(
        "EvtQuery/System (past 24 h, newest first, cap 64)",
        Class::OperatingSystem,
    );
    for (name, provider, condition) in FILTERS {
        f.cancel.check()?;
        let xpath=format!("*[System[Provider[@Name='{provider}']{condition} and TimeCreated[timediff(@SystemTime)<=86400000]]]");
        let (count, event) = match recent(&ctx, &xpath, provider, f.cancel) {
            Ok((n, e)) => {
                if n == 64 {
                    f.note("event_limit")
                }
                (gauge(n as f64), e)
            }
            Err(q) => (Err(q), Err(q)),
        };
        f.put(name, &xpath, "records (capped)", Kind::Gauge, count);
        // A lookback can predate this run. Keep its latest record inspectable
        // without placing it on the live timeline at the time of polling.
        let snapshot = match &event {
            Ok(Value::Event(fields)) => en(format!(
                "{}/{}/{}/{}/{}",
                fields["provider"],
                fields["event_id"],
                fields["level"],
                fields["record_id"],
                fields["created_filetime"]
            )),
            Ok(_) => Err(Quality::Invalid),
            Err(q) => Err(*q),
        };
        f.put(
            &format!("{name}_latest"),
            &xpath,
            "provider/id/level/record/FILETIME",
            Kind::Enumeration,
            snapshot,
        );
        f.put(
            &format!("{name}_event"),
            &xpath,
            "newest occurrence in interval",
            Kind::Event,
            event,
        );
    }
    Ok(())
}

/// T0 correlates by stamp minus age. Never backfill events across a gap or
/// report the previous interval's newest event twice.
pub(super) fn occurrence_age(
    fields: &BTreeMap<String, String>,
    stamp: &Stamp,
    interval: u64,
) -> Result<u64, Quality> {
    let ticks = fields
        .get("created_filetime")
        .and_then(|v| v.parse::<u64>().ok())
        .ok_or(Quality::Invalid)?;
    let created = (ticks / 10)
        .checked_sub(11_644_473_600_000_000)
        .ok_or(Quality::Invalid)?;
    let age = stamp
        .utc_us
        .checked_sub(created)
        .ok_or(Quality::Unavailable)?;
    if age >= interval || age > stamp.mono_us {
        return Err(Quality::Missing);
    }
    Ok(age)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn do_not_retimestamp_history() {
        let mut fields = BTreeMap::from([("created_filetime".into(), "116444736000007000".into())]);
        let mut s = Stamp {
            mono_us: 500,
            utc_us: 1000,
            boot: "boot".into(),
            run: "run".into(),
        };
        assert_eq!(occurrence_age(&fields, &s, 500), Ok(300));
        assert_eq!(occurrence_age(&fields, &s, 300), Err(Quality::Missing));
        assert_eq!(occurrence_age(&fields, &s, 0), Err(Quality::Missing));
        s.mono_us = 100;
        assert_eq!(occurrence_age(&fields, &s, 500), Err(Quality::Missing));
        s.utc_us = 600;
        assert_eq!(occurrence_age(&fields, &s, 500), Err(Quality::Unavailable));
        fields.clear();
        assert_eq!(occurrence_age(&fields, &s, 500), Err(Quality::Invalid));
    }
}
