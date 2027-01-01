// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Entry servers of single servers: a server that carries another one's connection, always or only when it doesn't
//! connect directly. Which of the two a network needs is kept with the ways past a filter, as `Step::Entry`.

use std::collections::HashSet;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use vpn_core::Profile;
use vpn_core::antifilter::{Shaping, Step};
use vpn_core::chain;
use vpn_core::model::Protocol;
use vpn_ipc::{ConnPhase, EntryView};

use super::{Daemon, Inner};

/// Ends the id of a server's copy that is tested the other way, beside the server itself.
const OTHER_WAY: &str = "@other-way";

/// A server that a removed entry left without one.
#[derive(Debug, Default)]
pub(super) struct Bereft {
    pub servers: usize,
    /// How many of them never connect without an entry.
    pub always: usize,
}

impl Inner {
    /// `p` with its entry server in front, ready for a core. Never saved. One that always goes through an entry gets a
    /// dead end in its place when the entry is gone, never a direct connection.
    pub(super) fn with_entry(&self, p: &Profile) -> Profile {
        match chain::own(p) {
            Some(o) if o.always => {
                let through = self.through(p, &o.id);
                if chain::entry_of(&through).is_some() { through } else { chain::attach(p, &chain::dead_end()) }
            }
            Some(_) => self.through_country(p),
            None => match self.subs.iter().find(|s| s.name == p.group).and_then(|s| s.entry.as_deref()) {
                Some(id) => self.through(p, id),
                None => self.through_country(p),
            },
        }
    }

    fn through(&self, p: &Profile, entry: &str) -> Profile {
        self.profiles.iter().find(|x| x.id == entry).map_or_else(|| p.clone(), |e| chain::attach(p, e))
    }

    /// The entry `p` may go through when it doesn't connect directly. WARP in a picked country already has a server in front.
    fn spare_entry(&self, p: &Profile) -> Option<String> {
        if self.warp_country().is_some() && vpn_core::warp::Options::of(p).is_some() {
            return None;
        }
        chain::own(p).filter(|o| !o.always && self.profiles.iter().any(|x| x.id == o.id && chain::can_carry(x, p))).map(|o| o.id)
    }

    /// The ways to try when `p` fails as it is, mildest first, its entry server last.
    pub(super) fn steps(&self, p: &Profile, s: &Shaping) -> Vec<Step> {
        let mut steps = if self.settings.try_splits { Step::ladder(&self.with_entry(p), s) } else { Vec::new() };
        steps.extend(self.spare_entry(p).map(|_| Step::Entry));
        steps
    }

    /// `p` dialled the way of `step`.
    pub(super) fn by(&self, step: Step, p: &Profile) -> Profile {
        match self.spare_entry(p).filter(|_| step == Step::Entry) {
            Some(id) => self.through(p, &id),
            None => self.with_entry(&step.apply(p)),
        }
    }

    /// A copy of `p` that goes through its entry when `p` goes directly now, and the other way round. Both can be
    /// tested at once, as the copy has an id of its own.
    pub(super) fn other_way(&self, p: &Profile) -> Option<Profile> {
        let saved = self.profiles.iter().find(|x| x.id == p.id)?;
        let entry = self.spare_entry(saved)?;
        // Taken from `p`, whose address may be one looked up earlier. It may have connected before it got its entry.
        let mut bare = p.clone();
        bare.extra.remove(chain::VIA);
        let mut other = if chain::entry_of(p).is_some() { bare } else { self.through(&bare, &entry) };
        other.id.push_str(OTHER_WAY);
        Some(other)
    }

    pub(super) fn entry_view(&self, p: &Profile) -> Option<EntryView> {
        chain::own(p).map(|o| EntryView { gone: !self.profiles.iter().any(|x| x.id == o.id), id: o.id, always: o.always })
    }

    /// Whether `p` goes through its own entry on this network.
    pub(super) fn through_entry(&self, p: &Profile) -> bool {
        chain::own(p).is_some() && chain::entry_of(&self.ready(p)).is_some_and(|e| !chain::is_dead_end(&e))
    }

    pub(super) fn is_entry(&self, id: &str) -> bool {
        self.subs.iter().any(|s| s.entry.as_deref() == Some(id)) || self.profiles.iter().any(|p| chain::own(p).is_some_and(|o| o.id == id))
    }

    /// Points entries at a server's new id, or clears them when it's gone. A server that always uses one keeps it, so
    /// it doesn't connect directly all of a sudden.
    pub(super) fn entry_moved(&mut self, old: &str, new: Option<&str>) -> Bereft {
        for s in self.subs.iter_mut().filter(|s| s.entry.as_deref() == Some(old)) {
            s.entry = new.map(str::to_string);
        }
        let mut bereft = Bereft::default();
        for p in &mut self.profiles {
            let Some(o) = chain::own(p).filter(|o| o.id == old) else { continue };
            match new {
                Some(id) => chain::set_own(p, Some(&chain::Own { id: id.into(), ..o })),
                None => {
                    bereft.servers += 1;
                    if o.always {
                        bereft.always += 1;
                    } else {
                        chain::set_own(p, None);
                    }
                }
            }
        }
        bereft
    }

    /// Clears entries whose server is gone, after a subscription update replaced its servers.
    pub(super) fn prune_entries(&mut self, before: &HashSet<String>) -> Bereft {
        let ids: HashSet<&str> = self.profiles.iter().map(|p| p.id.as_str()).collect();
        let used = self.subs.iter().filter_map(|s| s.entry.clone()).chain(self.profiles.iter().filter_map(chain::own).map(|o| o.id));
        let gone: HashSet<String> = used.filter(|e| !ids.contains(e.as_str())).collect();
        let mut all = Bereft::default();
        for id in gone {
            let b = self.entry_moved(&id, None);
            // One that was gone before was said then.
            if before.contains(&id) {
                all.servers += b.servers;
                all.always += b.always;
            }
        }
        all
    }
}

/// The server a test of the other way belongs to.
pub(super) fn tested_other_way(id: &str) -> Option<&str> {
    id.strip_suffix(OTHER_WAY)
}

/// The way that `tested`, a copy that answered, went.
pub(super) fn way_of(tested: &Profile) -> Option<Step> {
    chain::entry_of(tested).map(|_| Step::Entry)
}

impl Daemon {
    /// Gives servers an entry server, or none with an empty `entry`.
    pub async fn set_entry(self: &Arc<Self>, ids: Vec<String>, entry: String, always: bool) -> Result<()> {
        let entry = entry.trim().to_string();
        let ids: HashSet<String> = ids.into_iter().collect();
        let again = {
            let mut inner = self.inner.lock().await;
            if !entry.is_empty() {
                let e = inner.profiles.iter().find(|p| p.id == entry).context("That entry server is no longer in your list")?;
                if matches!(e.protocol, Protocol::OpenVpn { .. }) {
                    bail!("An OpenVPN server can't be an entry for other servers");
                }
                if chain::own(e).is_some() || inner.subs.iter().any(|s| s.name == e.group && s.entry.is_some()) {
                    bail!("That server has an entry server of its own. Pick one without.");
                }
            }
            if inner.phase == ConnPhase::Connecting && inner.target.as_ref().is_some_and(|t| ids.contains(t)) {
                bail!("Wait until TunRay is connected, then try again");
            }
            let carries = inner.session.as_ref().map(|s| &s.profile).or_else(|| inner.vpn.as_ref().map(|(p, _)| p)).and_then(chain::entry_of).map(|e| e.id);
            for p in inner.profiles.iter().filter(|p| ids.contains(&p.id)) {
                if inner.subs.iter().any(|s| s.name == p.group) {
                    bail!("This server comes from a subscription. Set the entry server in the subscription's options.");
                }
                if entry.is_empty() {
                    continue;
                }
                if p.id == entry {
                    bail!("A server can't be its own entry");
                }
                if matches!(p.protocol, Protocol::OpenVpn { .. }) {
                    bail!("OpenVPN servers can't use an entry server");
                }
                if inner.is_entry(&p.id) || carries.as_ref() == Some(&p.id) {
                    bail!("This server is an entry server itself, so it can't have one");
                }
            }
            let own = (!entry.is_empty()).then_some(chain::Own { id: entry, always });
            let mut changed = HashSet::new();
            for p in inner.profiles.iter_mut().filter(|p| ids.contains(&p.id) && chain::own(p) != own) {
                chain::set_own(p, own.as_ref());
                changed.insert(p.id.clone());
            }
            // What was measured went another way.
            for (_, r) in inner.results.iter_mut().filter(|(id, _)| changed.contains(*id)) {
                (r.ping, r.real, r.speed) = (None, None, None);
                r.split.take_if(|s| *s == Step::Entry);
            }
            {
                let mut nr = self.net_results.lock().unwrap_or_else(|e| e.into_inner());
                nr.forget_entries(&changed);
                self.save_net_results(&nr);
            }
            self.persist(&inner);
            // A live connection goes on the new way at once, so "always" holds from now on.
            let live = inner.session.as_ref().map(|s| &s.profile).or_else(|| inner.vpn.as_ref().map(|(p, _)| p));
            live.filter(|l| changed.contains(&l.id))
                .and_then(|l| inner.profiles.iter().find(|p| p.id == l.id).map(|p| (chain::entry_of(&inner.ready(p)).map(|e| e.id), chain::entry_of(l).map(|e| e.id), l.id.clone())))
                .and_then(|(next, now, id)| (next != now).then_some(id))
        };
        self.broadcast_state().await;
        if let Some(id) = again {
            self.connect(id, true).await?;
        }
        Ok(())
    }

    /// Says that a removed server was the entry of others.
    pub(super) fn tell_bereft(&self, entry: Option<String>, lost: &Bereft) {
        if lost.servers == 0 {
            return;
        }
        let title = match &entry {
            Some(name) => format!("The entry server {name} is gone"),
            None => "An entry server is gone".into(),
        };
        let detail = match lost.always {
            0 => "The servers that used it connect directly from now on.",
            _ => "Servers that always use it don't connect until you pick another entry server or none.",
        };
        self.push_log("warning", "app", format!("{title}: {} server(s) used it, {} of them always", lost.servers, lost.always));
        let _ = self.events.send(vpn_ipc::Event::Notice {
            level: "warning".into(),
            title,
            detail: Some(detail.into()),
            kind: Some("entry_gone".into()),
            server: entry,
            kept: None,
            diagnosis: None,
            amount: Some(lost.servers as u64),
            cause: (lost.always > 0).then(|| "entry_gone".into()),
            other_vpn: None,
            tried_ways: false,
        });
    }
}
