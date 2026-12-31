// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The ways past a filter, tried on the server of a connect that failed before another server gets its turn.

use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

use futures::StreamExt;
use futures::future::BoxFuture;
use tokio_util::sync::CancellationToken;
use vpn_core::Profile;
use vpn_core::antifilter::Step;
use vpn_core::tester::{self, Heard, Instead, Outcome, TestOptions, TestResult};
use vpn_ipc::{LastResult, StartStage, now_ms};

use super::{Daemon, RESULTS, known_reason, local_failure, shaping};

/// How long each way gets. They run side by side, so this is about what a server that can't be reached adds.
const WAY_TIMEOUT: Duration = Duration::from_secs(6);
/// How long the server's port gets to open. No way helps when it doesn't.
const PORT_TIMEOUT: Duration = Duration::from_millis(2500);
/// A milder way gets this long to answer too after a stronger one did.
const MILDER: Duration = Duration::from_millis(400);
/// The same after the entry server answered, as any direct way comes before it.
const DIRECT: Duration = Duration::from_millis(2500);

/// What a connect's tries of the ways found, for the notice if it fails anyway.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Past {
    generation: u64,
    pub tried: bool,
    /// What answered in the server's place when it was dialled as it is.
    pub heard: Option<Instead>,
}

impl Daemon {
    /// What the ways found for the connect that runs or just failed.
    pub(super) fn past(&self) -> Past {
        let p = *self.past.lock().unwrap_or_else(|e| e.into_inner());
        if p.generation == self.conn_gen.load(SeqCst) { p } else { Past::default() }
    }

    fn stage_past_filter(&self, on: bool) {
        *self.start_stage.lock().unwrap_or_else(|e| e.into_inner()) = on.then_some(StartStage::PastFilter);
    }

    /// Tries the server of connect `generation`, which failed with `why`, once more and each way past a filter, all at
    /// once. The mildest that works is kept for it on this network, and the server is returned the way to dial it. Once
    /// per connect, and never while TunRay recovers, which has its own order of tries.
    pub(super) async fn way_past(self: &Arc<Self>, id: &str, generation: u64, why: &str) -> Option<Profile> {
        let current = || self.conn_gen.load(SeqCst) == generation;
        if !current() || local_failure(why) || self.rescuing.load(SeqCst) || self.line_is_down() {
            return None;
        }
        let blocked = self.blocked.load(SeqCst);
        let (p, entered, ways, vpn, mut opts) = {
            let inner = self.inner.lock().await;
            let p = inner.profiles.iter().find(|p| p.id == id).filter(|p| known_reason(&inner.with_entry(p)).is_none())?.clone();
            let shaping = shaping(&inner.settings);
            let pinned = self.pinned(&p);
            let entered = inner.with_entry(&pinned);
            let no_decoy = inner.decoy_barred() || cfg!(windows) && blocked;
            let steps: Vec<Step> = inner.steps(&pinned, &shaping).into_iter().filter(|s| *s != Step::Decoy || !no_decoy).collect();
            // A recovery only looks for whether the server needs its entry now.
            if steps.is_empty() || self.recovering.load(SeqCst) && !steps.contains(&Step::Entry) {
                return None;
            }
            let ways: Vec<(Option<Step>, Profile)> = std::iter::once((None, entered.clone()))
                .chain(steps.into_iter().map(|s| (Some(s), inner.by(s, &pinned))))
                .map(|(s, p)| match vpn_core::chain::entry_of(&p) {
                    Some(e) => (s, vpn_core::chain::attach(&p, &self.pinned(&e))),
                    None => (s, p),
                })
                // Under the block this process can't look a name up, and on Windows its relay can't get out.
                .filter(|(_, p)| !blocked || vpn_core::chain::dialled(p).address.parse::<std::net::IpAddr>().is_ok())
                .collect();
            if ways.is_empty() {
                return None;
            }
            let opts = TestOptions {
                concurrency: 1,
                timeout: WAY_TIMEOUT,
                probe_url: inner.settings.probe_url.clone(),
                shaping,
                lookups: inner.settings.vpn_mode && inner.vpn_service != "missing",
                ..TestOptions::default()
            };
            (p, entered, ways, inner.vpn.is_some(), opts)
        };
        {
            let mut past = self.past.lock().unwrap_or_else(|e| e.into_inner());
            if past.generation == generation {
                return None;
            }
            *past = Past { generation, tried: true, heard: None };
        }
        let (_, bin) = self.cores.active_binary().ok()?;
        self.stage_past_filter(true);
        self.broadcast_state().await;
        self.push_log("info", "app", format!("{} didn't answer, so TunRay is trying ways past a filter", p.name));
        if vpn {
            opts.interface = self.outside_adapter().await;
        }
        let heard = Heard::default();
        opts.heard = Some(heard.clone());
        let found = first_way(&bin, &entered, &ways, &opts, !blocked && !vpn).await;
        if current() {
            let mut past = self.past.lock().unwrap_or_else(|e| e.into_inner());
            *past = match found {
                // If the connect still fails, that isn't the filter's doing.
                Some(_) => Past { generation, ..Past::default() },
                None => Past { generation, tried: true, heard: *heard.lock().unwrap_or_else(|e| e.into_inner()) },
            };
        }
        self.stage_past_filter(false);
        self.broadcast_state().await;
        let (step, r) = found.filter(|_| current())?;
        self.learn_tested(&r).await;
        self.set_split(&p, step).await;
        let mut inner = self.inner.lock().await;
        if let Outcome::Ok { ms } = r.outcome {
            let e = inner.results.entry(p.id.clone()).or_default();
            e.real = Some(LastResult::Ok { ms });
            e.tested_at = Some(now_ms());
        }
        self.persist_later(&inner, &[RESULTS]);
        inner.profiles.iter().find(|x| x.id == p.id).map(|p| inner.ready(p))
    }
}

/// The mildest of `ways` that answers, first in the list being mildest. `knock` ends the tries early when the server's
/// port doesn't open, which no way changes unless a decoy or an entry server reaches it at another address.
async fn first_way(bin: &std::path::Path, server: &Profile, ways: &[(Option<Step>, Profile)], opts: &TestOptions, knock: bool) -> Option<(Option<Step>, TestResult)> {
    let cancel = CancellationToken::new();
    let _stop = cancel.clone().drop_guard();
    let mut tries: futures::stream::FuturesUnordered<BoxFuture<(usize, Option<TestResult>)>> = futures::stream::FuturesUnordered::new();
    for (n, (step, p)) in ways.iter().enumerate() {
        let cancel = &cancel;
        // Only the try without a way shows what the network does to the server's name.
        let opts = TestOptions { heard: opts.heard.clone().filter(|_| step.is_none()), ..opts.clone() };
        tries.push(Box::pin(async move {
            let got = tester::real_delay_all(bin, std::slice::from_ref(p), &opts, cancel, |_| {}).await;
            if let Err(e) = &got {
                tracing::info!("trying {step:?} could not run: {e:#}");
            }
            (n, got.ok().and_then(|r| r.into_iter().next()).filter(|r| matches!(r.outcome, Outcome::Ok { .. })))
        }));
    }
    let decoy = ways.iter().any(|(s, _)| *s == Some(Step::Decoy));
    let shut = async {
        let (_, closed) = tester::knock(vec![server.clone()], PORT_TIMEOUT, 1, &cancel).await;
        !closed.is_empty() && !(decoy && vpn_core::decoy::goes_past(server).await)
    };
    let mut shut = std::pin::pin!(shut);
    let mut knocking = knock;
    let mut best: Option<(usize, TestResult)> = None;
    let mut last_call: Option<tokio::time::Instant> = None;
    let entry = |n: usize| ways[n].0 == Some(Step::Entry);
    let mut closed_port = false;
    loop {
        tokio::select! {
            r = tries.next() => match r {
                None => break,
                Some((n, Some(r))) if best.as_ref().is_none_or(|(b, _)| n < *b) => {
                    best = Some((n, r));
                    let until = tokio::time::Instant::now() + if entry(n) { DIRECT } else { MILDER };
                    last_call = Some(last_call.map_or(until, |t| t.min(until)));
                    if n == 0 || closed_port && entry(n) {
                        break;
                    }
                }
                Some(_) => {}
            },
            closed = &mut shut, if knocking => {
                knocking = false;
                closed_port = closed;
                // Only the entry is worth waiting for now.
                if closed && best.as_ref().map_or(!ways.iter().any(|(s, _)| *s == Some(Step::Entry)), |(n, _)| entry(*n)) {
                    break;
                }
            }
            () = tokio::time::sleep_until(last_call.unwrap_or_else(tokio::time::Instant::now)), if last_call.is_some() => break,
        }
    }
    best.map(|(n, r)| (ways[n].0, r))
}
