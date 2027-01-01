// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! What follows a connect that failed: the server is marked as failed, and when TunRay chose it, the next one is tried.

use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;

use anyhow::Result;
use tokio::task::JoinHandle;
use vpn_core::Profile;
use vpn_core::tester::{self, CancellationToken, Outcome, TestOptions};

use super::{ConnPhase, Daemon, FAILOVER_RACERS, LastResult, RESULTS, Tries, cause_of, last_tests, now_ms, plain_error, shaping, udp};
use crate::diagnose::Diagnosis;

/// Most servers tried past a filter in one round. Each takes one try per way.
const PAST_FILTER_MAX: usize = 8;

impl Daemon {
    /// Connects to a server TunRay chose, so another may take its place when it doesn't answer.
    pub async fn connect_auto(self: &Arc<Self>, id: String) -> Result<()> {
        self.note_auto(None, &id);
        self.connect(id, false).await?;
        self.auto_pick.store(self.conn_gen.load(SeqCst), SeqCst);
        Ok(())
    }

    /// Whether TunRay chose the server of this connect itself.
    pub(super) fn picked_itself(&self, generation: u64) -> bool {
        self.auto_pick.load(SeqCst) == generation
    }

    /// `check` is the failure's own direct check of the network. It decides whether the server is to blame.
    pub(super) fn after_failed_connect(self: &Arc<Self>, server: &Profile, why: &str, check: Option<JoinHandle<Diagnosis>>, auto: bool) {
        let (me, server, why) = (self.clone(), server.clone(), plain_error(why));
        let asked = self.conn_gen.load(SeqCst);
        tokio::spawn(async move {
            let network = match check {
                Some(c) => c.await.unwrap_or(Diagnosis::Offline),
                None if cause_of(&why) == Some("insecure_link") => Diagnosis::Server,
                None => return,
            };
            me.settle_failed_connect(&server, why, network, auto, asked).await;
        });
    }

    pub(super) async fn settle_failed_connect(self: &Arc<Self>, server: &Profile, why: String, network: Diagnosis, auto: bool, asked: u64) {
        if matches!(network, Diagnosis::Server | Diagnosis::NameBlocked) {
            let mut inner = self.inner.lock().await;
            if inner.profiles.iter().any(|p| p.id == server.id) {
                let e = inner.results.entry(server.id.clone()).or_default();
                e.real = Some(LastResult::Failed { reason: why });
                e.tested_at = Some(now_ms());
                inner.learned(&server.id, super::udp::Seen::Failed);
                self.persist_later(&inner, &[RESULTS]);
            }
            drop(inner);
            self.broadcast_state().await;
        }
        // On a filtered network another server may still get through, also when the check's own two addresses don't.
        // Without a network none does.
        if auto && (network != Diagnosis::Offline || !self.line_is_down()) {
            self.try_next_server(server, asked).await;
        }
    }

    /// Tests the likely stand-ins once and connects to the best, unless the user did something else meanwhile.
    async fn try_next_server(self: &Arc<Self>, failed: &Profile, asked: u64) {
        let idle = async || {
            let inner = self.inner.lock().await;
            inner.phase == ConnPhase::Off && inner.queued.is_none() && self.conn_gen.load(SeqCst) == asked && !self.blocked.load(SeqCst)
        };
        let (tests, opts, judge) = {
            let inner = self.inner.lock().await;
            // A failed WARP server starts a search for a way that works, which ends in a connect of its own.
            if !inner.settings.auto_switch || (inner.settings.warp_scout && vpn_core::warp::Options::of(failed).is_some()) {
                return;
            }
            let judge = self.judge(&inner, Some(failed));
            let allowed = self.allowed(&inner, &judge, &failed.id).0;
            let needs = |p: &Profile| udp::needs_udp(&inner.ready(p));
            let udp = crate::resilience::Udp { needs: &needs, gone: inner.udp_gone() };
            let mut likely = crate::resilience::failover_candidates(failed, &allowed, &last_tests(&inner.results), usize::MAX);
            if needs(failed) && likely.iter().all(needs) {
                likely.extend(crate::resilience::over_tcp_elsewhere(failed, &allowed, &udp));
            }
            let tests: Vec<Profile> = crate::resilience::first_of(likely, &udp, FAILOVER_RACERS).iter().map(|p| inner.ready(p)).collect();
            let opts = TestOptions {
                concurrency: 16,
                timeout: crate::resilience::TRY_TIMEOUT,
                probe_url: inner.settings.probe_url.clone(),
                interface: None,
                hold: None,
                shaping: shaping(&inner.settings),
                lookups: inner.settings.vpn_mode,
                flow: None,
                country: self.country_url(&inner),
                eager: false,
                shared: None,
                heard: None,
            };
            (tests, opts, judge)
        };
        let Ok((_, bin)) = self.cores.active_binary() else { return };
        if tests.is_empty() {
            return self.connect_over_dns(failed, asked).await;
        }
        if !idle().await {
            return;
        }
        self.push_log("info", "app", format!("{} didn't answer, so TunRay is testing {} other server(s)", failed.name, tests.len()));
        let mut results = tester::real_delay_all(&bin, &tests, &opts, &CancellationToken::new(), |_| {}).await.unwrap_or_default();
        // None of them as they are, so the likeliest are tried past a filter too.
        if !results.iter().any(|r| matches!(r.outcome, Outcome::Ok { .. })) && idle().await {
            results = self.past_filter(&tests, &opts, &bin).await;
        }
        for r in &results {
            self.learn_tested(r).await;
        }
        let answers: Vec<(Profile, u32)> = results
            .iter()
            .filter_map(|r| match r.outcome {
                Outcome::Ok { ms } => Some((tests.iter().find(|p| p.id == r.id && judge.passes(p, r.country.as_deref()))?.clone(), ms)),
                _ => None,
            })
            .collect();
        let Some((next, _)) = crate::resilience::best_answer(failed, &answers) else {
            self.push_log("warning", "app", "No other server that fits the switching rules answered".into());
            return self.connect_over_dns(failed, asked).await;
        };
        if !idle().await {
            return;
        }
        let _ = self.events.send(vpn_ipc::Event::Notice {
            level: "info".into(),
            title: format!("Connecting to {}", next.name),
            detail: Some(format!("{} didn't answer", failed.name)),
            kind: Some("trying_next".into()),
            server: Some(next.name.clone()),
            kept: Some(failed.name.clone()),
            diagnosis: None,
            amount: None,
            cause: None,
            other_vpn: None,
            tried_ways: false,
        });
        self.note_auto(Some(failed), &next.id);
        let _ = self.connect(next.id.clone(), false).await;
    }

    /// The first few of `tests` that a way past a filter could help, with what each way gave. A way that works is kept.
    async fn past_filter(self: &Arc<Self>, tests: &[Profile], opts: &TestOptions, bin: &std::path::Path) -> Vec<tester::TestResult> {
        let list: Vec<Profile> = {
            let inner = self.inner.lock().await;
            let changes = |p: &&Profile| !inner.steps(p, &opts.shaping).is_empty();
            tests.iter().filter_map(|t| inner.profiles.iter().find(|p| p.id == t.id)).filter(changes).take(PAST_FILTER_MAX).cloned().collect()
        };
        if list.is_empty() {
            return Vec::new();
        }
        self.push_log("info", "app", format!("None answered, so TunRay is trying ways past a filter on {} of them", list.len()));
        let runs = self.ladder_runs(&list, opts, bin, &CancellationToken::new(), Tries::Steps).await;
        let mut results = Vec::new();
        for p in &list {
            let worked = runs.iter().find_map(|(step, got)| got.iter().find(|r| r.id == p.id && matches!(r.outcome, Outcome::Ok { .. })).map(|r| (*step, r.clone())));
            if let Some((step, r)) = worked {
                self.set_split(p, step).await;
                results.push(r);
            }
        }
        results
    }
}
