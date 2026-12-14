//! Optional host evidence for connections that cannot be inferred from labels.
use crate::{hub::Hub, v1::*, validate::text};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endpoint {
    pub provider: String,
    pub generation: u64,
    pub device: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Relation {
    PartOf,
    Observes,
    MountedOn,
    DrivesDisplay,
    RunsIn,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub from: Endpoint,
    pub to: Endpoint,
    pub relation: Relation,
    pub source: String,
    pub verification: Verification,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub evidence: Link,
}
impl Hub {
    pub fn resolve(&self, ep: &Endpoint) -> Result<String, Fault> {
        let c = self.discover(&ep.provider)?;
        if ep.generation != c.generation {
            return Err(Fault::Incompatible);
        }
        let d = c
            .devices
            .iter()
            .find(|d| d.local_id == ep.device)
            .ok_or(Fault::Unavailable)?;
        if d.state != Capability::Available
            || self.health(&ep.provider)?.state != Capability::Available
        {
            return Err(Fault::Unavailable);
        }
        d.canonical()
    }
    /// Resolve a bounded relation snapshot against this exact catalog epoch.
    /// Opaque identities come from the host resolver. Edges never unify nodes.
    pub fn topology(&self, links: Envelope<Vec<Link>>) -> Result<Envelope<Vec<Edge>>, Fault> {
        let links = links.open()?;
        if links.len() > MAX_SERIES {
            return Err(Fault::Exhausted);
        }
        let mut out = Vec::with_capacity(links.len());
        let mut seen = BTreeSet::new();
        for link in links {
            if !text(&link.source) {
                return Err(Fault::Invalid);
            }
            let from = self.resolve(&link.from)?;
            let to = self.resolve(&link.to)?;
            if from == to
                || !seen.insert((
                    from.clone(),
                    to.clone(),
                    link.relation as u8,
                    link.source.clone(),
                ))
            {
                return Err(Fault::Conflict);
            }
            out.push(Edge {
                from,
                to,
                evidence: link,
            })
        }
        let e = Envelope::new(out);
        crate::hub::size(&e)?;
        Ok(e)
    }
}
