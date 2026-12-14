//! A bounded cache of validated immutable stream epochs. SQLite owns the data.
//! Lookups use the database's never-reused stream id, never PID or display label.
use super::*;
use astral_sentinel::validate::Index;
use std::collections::VecDeque;

pub(super) struct Epoch {
    pub catalog: Catalog,
    pub index: Index,
    pub stale: BTreeMap<String, u64>,
    bytes: usize,
}

impl Epoch {
    pub fn new(catalog: Catalog, bytes: usize) -> Result<Self> {
        let index = catalog.validate()?;
        let stale = catalog
            .metrics
            .iter()
            .map(|m| (m.id.clone(), m.cadence.stale_us))
            .collect();
        Ok(Self {
            catalog,
            index,
            stale,
            bytes,
        })
    }
}
#[derive(Default)]
pub(super) struct Epochs(VecDeque<(i64, Epoch)>);
impl Epochs {
    pub fn get(&mut self, conn: &Connection, id: i64) -> Result<&Epoch> {
        let item = if let Some(i) = self.0.iter().position(|(key, _)| *key == id) {
            self.0.remove(i).ok_or(Fault::Invalid)?
        } else {
            let payload: Vec<u8> = conn
                .query_row("SELECT catalog FROM streams WHERE id=?", [id], |r| r.get(0))
                .optional()
                .map_err(db)?
                .ok_or(Fault::Unavailable)?;
            let epoch = Epoch::new(decode(&payload)?, raw_size(&payload)?)?;
            while self.0.len() >= 12
                || self.0.iter().map(|(_, v)| v.bytes).sum::<usize>() + epoch.bytes > 16 << 20
            {
                self.0.pop_back().ok_or(Fault::Exhausted)?;
            }
            (id, epoch)
        };
        self.0.push_front(item);
        Ok(&self.0.front().ok_or(Fault::Invalid)?.1)
    }
}
