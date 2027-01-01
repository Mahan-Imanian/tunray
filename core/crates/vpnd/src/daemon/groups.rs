// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Groups the user makes by hand, and what a test run does for each group.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Result, bail};
use vpn_core::Profile;
use vpn_ipc::GroupTestView;

use super::{Daemon, GROUPS, Inner, PROFILES, SETTINGS, Testing};

/// Where servers without a group show.
const NO_GROUP: &str = "Imported";
const MAX_NAME: usize = 80;

pub(super) fn group_of(p: &Profile) -> &str {
    if p.group.is_empty() { NO_GROUP } else { &p.group }
}

fn check_name(raw: &str) -> Result<String> {
    let name = vpn_core::parse::clean_name(raw).trim().to_string();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        bail!("Give the group a name of up to {MAX_NAME} characters");
    }
    Ok(name)
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl Inner {
    fn is_sub(&self, name: &str) -> bool {
        self.subs.iter().any(|s| same(&s.name, name))
    }

    /// Whether the user made this group. A subscription can't take its name, since an update would drop its servers.
    pub(super) fn made_group(&self, name: &str) -> bool {
        self.groups.iter().any(|g| same(g, name))
    }

    fn own_group(&self, name: &str) -> bool {
        self.made_group(name) || self.profiles.iter().any(|p| same(group_of(p), name)) && !self.is_sub(name)
    }

    /// The group servers may be put in by hand: one that is there, in its own spelling, or a new one.
    pub(super) fn group_for(&mut self, raw: &str) -> Result<String> {
        let name = check_name(raw)?;
        if self.is_sub(&name) {
            bail!("{name} is a subscription, and its next update would drop servers added by hand. Pick another group.");
        }
        if let Some(g) = self.groups.iter().find(|g| same(g, &name)) {
            return Ok(g.clone());
        }
        let name = self.profiles.iter().map(group_of).find(|g| same(g, &name)).map_or(name, String::from);
        self.groups.push(name.clone());
        Ok(name)
    }
}

impl Daemon {
    pub async fn create_group(self: &Arc<Self>, name: String) -> Result<String> {
        let name = {
            let mut inner = self.inner.lock().await;
            let name = check_name(&name)?;
            if inner.is_sub(&name) || inner.own_group(&name) {
                bail!("There is already a group with that name");
            }
            inner.groups.push(name.clone());
            self.persist_in(&inner, &[GROUPS]);
            name
        };
        self.broadcast_state().await;
        Ok(name)
    }

    pub async fn rename_group(self: &Arc<Self>, name: String, to: String) -> Result<()> {
        {
            let mut inner = self.inner.lock().await;
            let to = check_name(&to)?;
            if inner.is_sub(&name) {
                bail!("Rename a subscription in its own options");
            }
            if !inner.own_group(&name) {
                bail!("That group no longer exists");
            }
            if !same(&name, &to) && (inner.is_sub(&to) || inner.own_group(&to)) {
                bail!("There is already a group with that name");
            }
            inner.profiles.iter_mut().filter(|p| group_of(p) == name).for_each(|p| p.group = to.clone());
            match inner.groups.iter_mut().find(|g| **g == name) {
                Some(g) => *g = to.clone(),
                None => inner.groups.push(to.clone()),
            }
            inner.settings.switching.rename_group(&name, &to);
            self.persist_in(&inner, &[GROUPS, PROFILES, SETTINGS]);
        }
        self.broadcast_state().await;
        Ok(())
    }

    /// Removes a group made by hand with its servers.
    pub async fn remove_group(self: &Arc<Self>, name: String) -> Result<()> {
        let ids: Vec<String> = {
            let mut inner = self.inner.lock().await;
            if inner.is_sub(&name) {
                bail!("Remove a subscription in its own options");
            }
            inner.groups.retain(|g| *g != name);
            self.persist_in(&inner, &[GROUPS]);
            inner.profiles.iter().filter(|p| group_of(p) == name).map(|p| p.id.clone()).collect()
        };
        if ids.is_empty() {
            self.broadcast_state().await;
            return Ok(());
        }
        self.remove(ids).await
    }

    /// Moves servers to a group made by hand. One moved out of a subscription stays when that updates.
    pub async fn move_servers(self: &Arc<Self>, ids: Vec<String>, group: String) -> Result<String> {
        let group = {
            let mut inner = self.inner.lock().await;
            let group = inner.group_for(&group)?;
            let ids: HashSet<String> = ids.into_iter().collect();
            inner.profiles.iter_mut().filter(|p| ids.contains(&p.id)).for_each(|p| p.group = group.clone());
            self.persist_in(&inner, &[GROUPS, PROFILES]);
            group
        };
        self.broadcast_state().await;
        Ok(group)
    }

    /// Stops the test of one group, and lets the other groups' tests go on.
    pub async fn cancel_group_test(self: &Arc<Self>, group: &str) {
        {
            let mut inner = self.inner.lock().await;
            let Inner { testing, profiles, .. } = &mut *inner;
            if let Some(t) = testing.as_mut() {
                t.stop_group(profiles, group);
            }
        }
        self.broadcast_state().await;
    }
}

impl Testing {
    fn stop_group(&mut self, profiles: &[Profile], group: &str) {
        let ours: HashSet<&str> = profiles.iter().filter(|p| group_of(p) == group).map(|p| p.id.as_str()).collect();
        for n in &mut self.next {
            let mut ids = n.ids.take().unwrap_or_else(|| profiles.iter().map(|p| p.id.clone()).collect());
            ids.retain(|id| !ours.contains(id.as_str()));
            n.ids = Some(ids);
        }
        self.next.retain(|n| n.ids.as_ref().is_none_or(|ids| !ids.is_empty()));
        if self.planned.iter().all(|id| ours.contains(id.as_str())) {
            self.paused = false;
            self.cancel.cancel();
            return;
        }
        let gone: Vec<String> = self.waiting.iter().filter(|id| ours.contains(id.as_str())).cloned().collect();
        for id in &gone {
            self.waiting.remove(id);
            self.total -= 1;
            // Of a server waiting for its second try, only that try is taken back.
            if !self.rechecked.remove(id) {
                self.planned.remove(id);
            }
        }
        // A stopped test removes no servers.
        self.failed.retain(|id| !ours.contains(id.as_str()));
        for (list, _) in &mut self.queue {
            list.retain(|p| self.waiting.contains(&p.id));
        }
        self.queue.retain(|(list, _)| !list.is_empty());
        // One Xray tests the servers of a batch, so its other groups' servers go on in a new one.
        let (hit, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.batches).into_iter().partition(|b| b.ids.iter().any(|id| gone.contains(id)));
        self.batches = kept;
        for b in hit {
            b.cancel.cancel();
            let rest: Vec<Profile> = profiles.iter().filter(|p| b.ids.contains(&p.id) && self.waiting.contains(&p.id)).cloned().collect();
            if !rest.is_empty() {
                self.queue.push((rest, b.concurrency));
            }
        }
        self.joined.notify_one();
    }

    /// How far each group is, for the groups that still have servers to test.
    pub(super) fn by_group(&self, profiles: &[Profile]) -> Vec<GroupTestView> {
        let mut out = Vec::new();
        let mut running: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        for p in profiles.iter().filter(|p| self.planned.contains(&p.id)) {
            let (waiting, total) = running.entry(group_of(p)).or_default();
            *waiting += usize::from(self.waiting.contains(&p.id));
            *total += 1 + usize::from(self.rechecked.contains(&p.id));
        }
        for (group, (waiting, total)) in running {
            if waiting > 0 {
                out.push(GroupTestView { group: group.into(), kind: self.kind.clone(), done: total - waiting, total });
            }
        }
        for n in &self.next {
            let mut lined: HashMap<&str, usize> = HashMap::new();
            for p in profiles.iter().filter(|p| n.ids.as_ref().is_none_or(|ids| ids.contains(&p.id))) {
                *lined.entry(group_of(p)).or_default() += 1;
            }
            out.extend(lined.into_iter().map(|(group, total)| GroupTestView { group: group.into(), kind: n.kind.clone(), done: 0, total }));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::{NextTest, Subscription, TestKind, Testing};
    use super::*;
    use vpn_ipc::ImportSource;

    fn daemon(tag: &str) -> (std::path::PathBuf, Arc<Daemon>) {
        let d = std::env::temp_dir().join(format!("tunray-groups-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        (d.clone(), Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores"))))
    }

    fn server(n: u8, group: &str) -> Profile {
        let mut p = vpn_core::parse::parse_link(&format!("trojan://pw@203.0.113.{n}:443?sni=a.example#{n}")).unwrap();
        p.group = group.into();
        p
    }

    #[tokio::test]
    async fn links_go_to_the_group_the_user_picked_and_stay_there() {
        let (d, daemon) = daemon("import");
        {
            let mut inner = daemon.inner.lock().await;
            inner.subs.push(Subscription::new("s1".into(), "Provider".into(), "https://p.example/sub".into()));
            inner.profiles.extend([server(1, "Provider"), server(9, "")]);
        }
        assert_eq!(daemon.create_group(" Mine ".into()).await.unwrap(), "Mine");
        assert!(daemon.create_group("mine".into()).await.is_err());
        assert!(daemon.create_group("provider".into()).await.is_err());
        let text = "trojan://pw@203.0.113.1:443?sni=a.example#1\ntrojan://pw@203.0.113.2:443?sni=a.example#2";
        let r = daemon.import(ImportSource::Text { text: text.into() }, Some("mine".into())).await.unwrap();
        assert_eq!((r.added, r.group.as_deref()), (1, Some("Mine")));
        assert!(daemon.import(ImportSource::Text { text: text.into() }, Some("Provider".into())).await.is_err());
        let groups = async || daemon.inner.lock().await.profiles.iter().map(|p| group_of(p).to_string()).collect::<Vec<_>>();
        assert_eq!(groups().await, ["Mine", "Imported", "Mine"]);
        // The provider still lists server 1, and it stays where the user put it.
        crate::subs::merge(&mut daemon.inner.lock().await.profiles, "Provider", vec![server(1, ""), server(3, "")], None);
        assert_eq!(groups().await, ["Mine", "Imported", "Mine", "Provider"]);

        daemon.rename_group("Mine".into(), "Work".into()).await.unwrap();
        assert!(daemon.rename_group("Provider".into(), "X".into()).await.is_err());
        let nine = server(9, "").id;
        assert_eq!(daemon.move_servers(vec![nine], "Home".into()).await.unwrap(), "Home");
        assert_eq!(groups().await, ["Work", "Home", "Work", "Provider"]);
        daemon.remove_group("Work".into()).await.unwrap();
        assert_eq!(groups().await, ["Home", "Provider"]);
        assert_eq!(daemon.snapshot().await.groups, ["Home"]);
        drop(daemon);
        let again = Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores")));
        assert_eq!(again.snapshot().await.groups, ["Home"], "groups are kept on disk");
        drop(again);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn stopping_one_group_leaves_the_others_running() {
        let list = [server(1, "A"), server(2, "A"), server(3, "B"), server(4, "B"), server(5, "")];
        let ids: Vec<String> = list.iter().map(|p| p.id.clone()).collect();
        let mut t = Testing::new(TestKind::Real, ids.clone(), 1);
        let first = t.start_batch(&mut list.to_vec(), Some(4));
        t.next.push(NextTest { ids: None, kind: TestKind::Speed, concurrency: None });
        assert!(t.count(&ids[0]) && !t.count(&ids[0]));
        let see = |t: &Testing| t.by_group(&list).iter().filter(|g| g.kind == TestKind::Real).map(|g| (g.group.clone(), g.done, g.total)).collect::<Vec<_>>();
        assert_eq!(see(&t), [("A".to_string(), 1, 2), ("B".to_string(), 0, 2), ("Imported".to_string(), 0, 1)]);

        t.stop_group(&list, "A");
        assert!(first.is_cancelled() && !t.cancel.is_cancelled());
        assert_eq!(see(&t), [("B".to_string(), 0, 2), ("Imported".to_string(), 0, 1)]);
        assert_eq!((t.done, t.total), (1, 4));
        assert_eq!(t.queue.len(), 1);
        assert_eq!(t.queue[0].0.iter().map(|p| &p.id).collect::<Vec<_>>(), [&ids[2], &ids[3], &ids[4]], "the others go on in a new part");
        assert!(!t.next[0].ids.as_ref().unwrap().contains(&ids[0]));
        // A late answer of the stopped test counts for nothing.
        assert!(!t.count(&ids[1]));

        let (mut rest, c) = t.queue.remove(0);
        let second = t.start_batch(&mut rest, c);
        t.stop_group(&list, "B");
        t.stop_group(&list, "Imported");
        assert!(second.is_cancelled() && t.queue.is_empty() && t.next.is_empty());
        assert!(t.waiting.is_empty());

        let mut only = Testing::new(TestKind::Real, ids[..2].iter().cloned(), 1);
        only.stop_group(&list, "A");
        assert!(only.cancel.is_cancelled(), "a run with only this group ends as a stopped one");
    }
}
