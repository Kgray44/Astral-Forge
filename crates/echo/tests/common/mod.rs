use astral_echo::{store::*, v1::*};
use astral_sentinel::sdk::{reading, Synthetic};

pub fn fixture(unit: &str, values: &[f64]) -> (Catalog, Vec<Batch>) {
    let mut c = Synthetic::new(1).unwrap().catalog;
    let d = &mut c.metrics[0];
    d.unit = unit.into();
    d.original_unit = unit.into();
    let rows = values
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let sequence = i as u64 + 1;
            Batch {
                provider: c.provider.clone(),
                provider_version: c.provider_version.clone(),
                generation: c.generation,
                sequence,
                stamp: Stamp {
                    boot: "fixture.boot".into(),
                    run: "fixture.run".into(),
                    mono_us: sequence * SECOND,
                    utc_us: DAY + sequence * SECOND,
                },
                gap: i == 0,
                samples: vec![reading("test.0", Value::Gauge(v))],
            }
        })
        .collect();
    (c, rows)
}
pub fn window() -> Window {
    Window {
        run: "fixture.run".into(),
        from_us: 0,
        through_us: 100 * SECOND,
        limit: 64,
        provider: None,
        after: 0,
    }
}
pub fn store() -> Store {
    Store::memory(Policy::default()).unwrap()
}
