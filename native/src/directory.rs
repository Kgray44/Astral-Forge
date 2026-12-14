//! Read-only presentation adapter. Only the owner of the existing Sentinel host
//! can publish catalogs and supply a selected-series reader. No sampling loop.
use astral_sentinel::{v1::*, validate::Index};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
};

const PROVIDERS: usize = 256;
const SERIES: usize = 131_072;
const BYTES: usize = 128 * 1024 * 1024;

#[derive(Serialize, Clone)]
pub struct Source {
    pub provider: String,
    pub generation: u64,
    pub revision: u64,
    pub count: usize,
    pub bytes: usize,
}

type Read = dyn Fn(&str) -> Result<Option<Batch>, Fault> + Send + Sync;
struct Entry {
    source: Source,
    catalog: Catalog,
    index: Index,
    available: BTreeSet<String>,
    read: Box<Read>,
}
#[derive(Default)]
struct State {
    revision: u64,
    entries: BTreeMap<String, Arc<Entry>>,
}
#[derive(Default, Clone)]
pub struct Directory(Arc<Mutex<State>>);

impl Directory {
    /// T10 supplies a bounded, nonblocking view of its existing subscription.
    /// Re-registration after removal gets a new revision even on a generation reset.
    pub fn register(
        &self,
        catalog: Catalog,
        read: impl Fn(&str) -> Result<Option<Batch>, Fault> + Send + Sync + 'static,
    ) -> Result<(), Fault> {
        let index = catalog.validate()?;
        let bytes = encode(&catalog)?.len();
        let devices: BTreeSet<_> = catalog
            .devices
            .iter()
            .filter(|d| d.state == Capability::Available)
            .map(|d| d.local_id.as_str())
            .collect();
        let available = catalog
            .metrics
            .iter()
            .filter(|m| m.state == Capability::Available && devices.contains(m.device.as_str()))
            .map(|m| m.id.clone())
            .collect();
        let mut state = self.0.lock().map_err(|_| Fault::Failed)?;
        let provider = catalog.provider.clone();
        if let Some(old) = state.entries.get(&provider) {
            if old.catalog == catalog {
                return Ok(());
            }
            if old.source.generation >= catalog.generation {
                return Err(Fault::Incompatible);
            }
        } else if state.entries.len() == PROVIDERS {
            return Err(Fault::Exhausted);
        }
        let count = catalog.metrics.len();
        let mut total = (count, bytes);
        for slot in state
            .entries
            .values()
            .filter(|s| s.source.provider != provider)
        {
            total.0 += slot.source.count;
            total.1 += slot.source.bytes;
        }
        if total.0 > SERIES || total.1 > BYTES || state.revision == MAX_SAFE_INTEGER {
            return Err(Fault::Exhausted);
        }
        state.revision += 1;
        let source = Source {
            provider: provider.clone(),
            generation: catalog.generation,
            revision: state.revision,
            count,
            bytes,
        };
        state.entries.insert(
            provider,
            Arc::new(Entry {
                source,
                catalog,
                index,
                available,
                read: Box::new(read),
            }),
        );
        Ok(())
    }

    pub fn remove(&self, provider: &str) -> Result<(), Fault> {
        self.0
            .lock()
            .map_err(|_| Fault::Failed)?
            .entries
            .remove(provider);
        Ok(())
    }

    pub fn manifest(&self) -> Result<Vec<Source>, Fault> {
        Ok(self
            .0
            .lock()
            .map_err(|_| Fault::Failed)?
            .entries
            .values()
            .map(|s| s.source.clone())
            .collect())
    }

    fn get(&self, provider: &str, revision: u64) -> Result<Arc<Entry>, Fault> {
        self.0
            .lock()
            .map_err(|_| Fault::Failed)?
            .entries
            .get(provider)
            .filter(|s| s.source.revision == revision)
            .cloned()
            .ok_or(Fault::Disconnected)
    }

    pub fn catalog(&self, provider: &str, revision: u64) -> Result<Vec<u8>, Fault> {
        encode(&self.get(provider, revision)?.catalog)
    }

    pub fn latest(
        &self,
        provider: &str,
        revision: u64,
        id: &str,
    ) -> Result<Option<Envelope<Batch>>, Fault> {
        let slot = self.get(provider, revision)?;
        if !slot.available.contains(id) {
            return Err(Fault::Unsupported);
        }
        let Some(batch) = (slot.read)(id)? else {
            return Ok(None);
        };
        if batch.samples.len() != 1 || batch.samples[0].id != id {
            return Err(Fault::Invalid);
        }
        slot.index.check(&slot.catalog, &batch)?;
        self.get(provider, revision)?;
        Ok(Some(Envelope::new(batch)))
    }
}

fn encode(catalog: &Catalog) -> Result<Vec<u8>, Fault> {
    let bytes = serde_json::to_vec(&Envelope::new(catalog)).map_err(|_| Fault::Invalid)?;
    if bytes.len() > MAX_FRAME {
        return Err(Fault::Exhausted);
    }
    Ok(bytes)
}

#[cfg(any(test, feature = "smoke"))]
pub mod fixture;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selective_generation_safe_reads() {
        let d = Directory::default();
        let c = fixture::catalog(0, 4, 1);
        d.register(c.clone(), |_| Ok(None)).unwrap();
        let revision = d.manifest().unwrap()[0].revision;
        d.register(c.clone(), |_| panic!("unchanged registration"))
            .unwrap();
        assert_eq!(d.manifest().unwrap()[0].revision, revision);
        assert!(d
            .latest(&c.provider, revision, &c.metrics[0].id)
            .unwrap()
            .is_none());
        assert_eq!(
            d.latest(&c.provider, revision, "absent").unwrap_err(),
            Fault::Unsupported
        );
        let mut wrong = c.clone();
        wrong.metrics[0].name = "changed".into();
        assert_eq!(d.register(wrong, |_| Ok(None)), Err(Fault::Incompatible));
        d.register(fixture::catalog(0, 3, 2), |_| Ok(None)).unwrap();
        assert!(matches!(
            d.catalog(&c.provider, revision),
            Err(Fault::Disconnected)
        ));
        d.remove(&c.provider).unwrap();
        assert!(d.manifest().unwrap().is_empty());
        d.register(c.clone(), |_| Ok(None)).unwrap();
        assert!(d.latest(&c.provider, revision, &c.metrics[0].id).is_err());
    }
}
