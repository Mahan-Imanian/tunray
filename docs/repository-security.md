# Repository security and monitoring

Notes for the maintainer on protecting the repository and spotting misuse of
TunRay's code. To report a vulnerability in TunRay, see
[SECURITY.md](../SECURITY.md) instead.

## Current state

Checked through the GitHub API on 4 December 2026:

| Setting | State |
|---|---|
| Visibility | Public |
| Branch protection or rulesets on `main` | None |
| Secret scanning | Off |
| Push protection | Off |
| Dependabot security updates | Off |
| Dependabot alerts | Off |
| `.github/dependabot.yml` | Not present |
| `CODEOWNERS` | Not present |

## Recommended settings

All of these are in **Settings** on the repository page and are free for
public repositories.

1. **Turn on secret scanning and push protection** (Settings → Code security).
   This blocks pushes that contain tokens or keys, such as the updater signing
   key, before they become public.
2. **Turn on Dependabot alerts and security updates** (same page). They flag
   vulnerable Rust crates and npm packages and can open fix pull requests.
3. **Add a ruleset for `main`** (Settings → Rules → Rulesets): block force
   pushes and deletion, and require the CI checks to pass. Add yourself to the
   bypass list so releases aren't blocked.
4. **Protect release tags** with a tag ruleset on `v*` that blocks updates and
   deletion, so a published release can't be moved.
5. **Turn on "Automatically delete head branches"** (Settings → General) to
   keep `main` as the only branch.
6. **Keep two-factor authentication on** for your account and use a passkey or
   hardware key where you can.
7. **Limit Actions permissions** (Settings → Actions → General): set the
   default workflow token to read-only and grant write only in the workflows
   that need it.
8. **Use private vulnerability reporting** (Settings → Code security). The
   link in SECURITY.md depends on it.

Public repositories can always be forked on GitHub. A fork is allowed under the
licence as long as it isn't used for a competing product.

## Watching for misuse

The licence is what protects the code. These steps help you notice when it
may have been broken.

- **Forks.** Check the fork list now and then at
  <https://github.com/Mahan-Imanian/tunray/forks>, or run
  `gh api repos/Mahan-Imanian/tunray/forks --jq '.[].full_name'`. Look at
  forks that are renamed, published as releases or advertised as a separate
  app.
- **Code search.** Search GitHub for names that only TunRay uses, outside your
  own repository, for example:
  - `"tunrayd" -repo:Mahan-Imanian/tunray`
  - `"tunray-svc" -repo:Mahan-Imanian/tunray`
  - `"tunray-diagnostics-" -repo:Mahan-Imanian/tunray`
  - the licence header line `"LicenseRef-PolyForm-Shield-1.0.0" "Mahan Imanian"`
- **Web alerts.** A search alert for "TunRay" (for example in Google Alerts)
  catches mentions in stores, forums and download sites.
- **Releases of look-alike apps.** If a competing client suddenly gains a
  feature that matches TunRay's code closely, compare the code, not just the
  feature. Similar features alone aren't a licence breach.

## If you find a breach

1. Save evidence: links, screenshots, the commit or release, and the date.
2. Send a written notice to the project. Under the licence, a first-time
   violator has 32 days after written notice to comply and fix past
   violations. If they don't, their licence ends.
3. If the copy is on GitHub and isn't fixed, GitHub's
   [DMCA takedown policy](https://docs.github.com/en/site-policy/content-removal-policies/dmca-takedown-policy)
   describes how to file a takedown notice.
4. For anything beyond that, talk to a lawyer. These notes are not legal
   advice.
