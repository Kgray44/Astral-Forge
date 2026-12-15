use super::*;

// Decode only the standard health log (02h). Keep the raw warning bit set,
// controller units and all 128 bits even where Sentinel counters stop at 64.
pub(crate) fn health(s: &mut Snapshot, device: &str, page: &[u8]) -> Result<(), Fault> {
    if page.len() != 512 || page.iter().all(|&x| x == 0) || page.iter().all(|&x| x == 255) {
        return Err(Fault::Invalid);
    }
    for (offset, name, unit) in [
        (0, "CriticalWarning", "bitmask"),
        (3, "AvailableSpare", "%"),
        (4, "AvailableSpareThreshold", "%"),
        (5, "PercentageUsed", "%"),
    ] {
        let v = page[offset];
        let value = if matches!(offset, 3 | 4) && v > 100 {
            Err(Quality::Invalid)
        } else {
            Ok(Value::Gauge(v.into()))
        };
        s.add(
            device,
            name,
            name,
            unit,
            "storage.nvme.health",
            "NVMe log 02h, controller reported raw field",
            if offset == 5 {
                Class::FirmwareEstimate
            } else {
                Class::DriverReport
            },
            Kind::Gauge,
            value,
        )?;
    }
    for i in 0..=8 {
        let offset = if i == 0 { 1 } else { 198 + 2 * i };
        let k = u16::from_le_bytes([page[offset], page[offset + 1]]);
        let name = if i == 0 {
            "Temperature".into()
        } else {
            format!("TemperatureSensor{i}")
        };
        let value = match k {
            0 => Err(Quality::Unsupported),
            65535 => Err(Quality::Invalid),
            _ => Ok(Value::Gauge(k as f64)),
        };
        s.add(
            device,
            &name,
            &name,
            "K",
            "storage.nvme.temperature",
            if i == 0 {
                "NVMe composite temperature"
            } else {
                "NVMe sensor, location unspecified"
            },
            Class::DriverReport,
            Kind::Gauge,
            value,
        )?;
    }
    for (i, (name, unit)) in [
        ("DataUnitRead", "1000 × 512 B"),
        ("DataUnitWritten", "1000 × 512 B"),
        ("HostReadCommands", "commands"),
        ("HostWrittenCommands", "commands"),
        ("ControllerBusyTime", "min"),
        ("PowerCycle", "cycles"),
        ("PowerOnHours", "h"),
        ("UnsafeShutdowns", "events"),
        ("MediaErrors", "errors"),
        ("ErrorInfoLogEntryCount", "entries"),
    ]
    .iter()
    .enumerate()
    {
        let p = 32 + i * 16;
        let raw = u128::from_le_bytes(page[p..p + 16].try_into().unwrap());
        let value = if raw == 0 && i < 2 {
            Err(Quality::Unavailable)
        } else {
            u64::try_from(raw)
                .map(|x| Value::Count(x.to_string()))
                .map_err(|_| Quality::Invalid)
        };
        s.add(
            device,
            name,
            name,
            unit,
            "storage.nvme.counter",
            "NVMe lifetime counter, no wrap assumed",
            Class::DriverReport,
            Kind::Cumulative {
                bits: 64,
                wraps: false,
            },
            value,
        )?;
        s.add(
            device,
            &format!("{name}.raw128"),
            name,
            unit,
            "storage.nvme.raw",
            "Raw unsigned 128-bit decimal field, no rate calculation",
            Class::DriverReport,
            Kind::Enumeration,
            Ok(Value::Enumeration(raw.to_string())),
        )?;
    }
    for (p, name, unit) in [
        (192, "WarningCompositeTemperatureTime", "min"),
        (196, "CriticalCompositeTemperatureTime", "min"),
        (
            216,
            "ThermalManagementTemperature1TransitionCount",
            "transitions",
        ),
        (
            220,
            "ThermalManagementTemperature2TransitionCount",
            "transitions",
        ),
        (224, "TotalTimeForThermalManagementTemperature1", "s"),
        (228, "TotalTimeForThermalManagementTemperature2", "s"),
    ] {
        let n = u32::from_le_bytes(page[p..p + 4].try_into().unwrap());
        s.add(
            device,
            name,
            name,
            unit,
            "storage.nvme.thermal",
            "Raw NVMe thermal counter, zero does not establish threshold support",
            Class::DriverReport,
            Kind::Cumulative {
                bits: 32,
                wraps: false,
            },
            Ok(Value::Count(n.to_string())),
        )?;
    }
    Ok(())
}

/// Import just the attribute table from a user-supplied smartctl -jv report.
/// The caller must supply a pre-resolved opaque drive anchor. No process launch.
pub fn ata_recording(input: &[u8], anchor: &str, stamp: Stamp) -> Result<(Catalog, Batch), Fault> {
    if input.len() > MAX_FRAME {
        return Err(Fault::Exhausted);
    }
    if !valid(anchor)
        || !valid(&stamp.boot)
        || !valid(&stamp.run)
        || stamp.mono_us.max(stamp.utc_us) > MAX_SAFE_INTEGER
    {
        return Err(Fault::Invalid);
    }
    let json: serde_json::Value = serde_json::from_slice(input).map_err(|_| Fault::Invalid)?;
    let rows = json["ata_smart_attributes"]["table"]
        .as_array()
        .ok_or(Fault::Unsupported)?;
    let mut s = Snapshot::new(
        Source::Storage,
        &stamp.boot,
        "smartctl-json",
        "smartctl.recorded",
    );
    s.catalog.provider = "recorded.smartctl".into();
    s.device(anchor, "Recorded ATA", DeviceKind::Storage)?;
    for row in rows {
        let id = row["id"]
            .as_u64()
            .filter(|n| (1..=255).contains(n))
            .ok_or(Fault::Invalid)?;
        let name = row["name"].as_str().ok_or(Fault::Invalid)?;
        for (key, v) in [
            ("raw", &row["raw"]["value"]),
            ("string", &row["raw"]["string"]),
            ("value", &row["value"]),
            ("worst", &row["worst"]),
            ("thresh", &row["thresh"]),
        ] {
            if v.is_null() {
                continue;
            }
            let text = if let Some(n) = v.as_u64() {
                n.to_string()
            } else {
                v.as_str()
                    .filter(|x| valid(x))
                    .ok_or(Fault::Invalid)?
                    .into()
            };
            s.add(
                anchor,
                &format!("ata.{id}.{key}"),
                name,
                "vendor",
                "storage.ata.raw",
                "Recorded vendor attribute, scaling unknown",
                Class::Unspecified,
                Kind::Enumeration,
                Ok(Value::Enumeration(text)),
            )?;
        }
    }
    for m in &mut s.catalog.metrics {
        m.verification = Verification::Recorded;
    }
    s.finish()?;
    let samples = s
        .data
        .into_iter()
        .map(|(id, v)| Sample {
            id,
            value: v.ok(),
            quality: Quality::Good,
            age_us: 0,
            interval_us: 0,
            uncertainty: None,
        })
        .collect();
    let b = Batch {
        provider: s.catalog.provider.clone(),
        provider_version: s.catalog.provider_version.clone(),
        generation: 1,
        sequence: 1,
        stamp,
        gap: true,
        samples,
    };
    Ok((s.catalog, b))
}
