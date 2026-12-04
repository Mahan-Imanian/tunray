# Code use policy for people and AI tools

TunRay is source available, not open source. Its code is public so you can read
it, build it, check what it does and help improve it. Being able to see the
code doesn't give anyone the right to do whatever they like with it. What you
may do is set by the [PolyForm Shield License 1.0.0](LICENSE).

This page explains that licence in plain words and adds a few project
guidelines. It doesn't change the licence. If this page and the licence ever
disagree, the licence wins. This is not legal advice.

## Who this applies to

The same licence applies to everyone who gets TunRay's code, whatever tool they
use to work with it:

- individual developers
- companies and other organisations
- AI assistants and coding agents
- automated tools and code generators
- contributors, forks and projects built on TunRay's code

A licence binds the people and organisations who use the code. An AI tool
doesn't change that. If you use an AI tool to copy, adapt or rewrite TunRay's
code, the result is treated the same as if you had done it by hand, and you are
responsible for it.

## Part 1: What the licence says

These are the actual legal terms, summarised. Read [LICENSE](LICENSE) for the
full text.

### You may

For any purpose that isn't competing with TunRay (a "permitted purpose"), the
licence lets you:

- use TunRay, at home or at work
- read and study the code, including with AI tools
- build it and change it
- make new works based on it
- share copies, changed or not, as long as you pass on the licence terms and
  the `Required Notice:` line (see [Keep the notices](#keep-the-notices))

You also keep any fair use rights the law gives you. The licence says it
doesn't limit them.

### You may not

- **Offer a competing product.** You may not use TunRay's code to provide any
  product that competes with TunRay, or with any product the licensor provides
  using TunRay. This includes free products. A renamed copy of TunRay, or
  another proxy or VPN client built on its code, competes.
- **Use the code to improve a competing product.** Copying or adapting
  TunRay's code, in any language, into a product that competes with it is not
  a permitted purpose. This covers taking parts of TunRay, such as its engine,
  testing, switching or rules code, to improve another client.
- **Use AI to do the same thing.** Asking an AI tool to clone, port, translate
  or rewrite TunRay's code for a competing product is the same as doing it
  yourself.
- **Sublicense.** You can't grant anyone else a licence to TunRay or transfer
  yours. Everyone who gets the code gets it under the same terms, directly from
  the licensor.
- **Strip the notices.** Copies you share must carry the licence terms (or
  their URL) and the `Required Notice:` line. Removing them, or presenting
  TunRay's code under another licence, breaks the terms.

The licence explains what "compete" means. Products compete even when they work
on a different platform, use a different interface or language, or are free.
If you market something as a practical substitute for TunRay, it competes.

### Keep the notices

Anyone who gets any part of TunRay from you must also get:

1. the licence terms, or the link
   <https://polyformproject.org/licenses/shield/1.0.0>
2. this line from the end of [LICENSE](LICENSE):
   `Required Notice: Copyright 2026 Mahan Imanian (https://github.com/Mahan-Imanian/tunray)`

Source files carry a short header pointing to the licence. Leave those headers
in place.

### If someone breaks the terms

The licence gives 32 days after a first written notice to come into full
compliance and fix past violations. Otherwise all licences under it end at
once.

### What the licence doesn't cover

To keep this page honest, here is what the licence does not do:

- **Ideas and features.** Copyright protects code, not ideas. Writing your own
  app with similar features, without using TunRay's code, isn't something this
  licence controls.
- **Interoperability and research.** Reading the code to understand how TunRay
  works, to make something work with it, or for security research is allowed
  as long as you don't use the code to compete.
- **Older versions.** Versions up to and including 0.2.4 were released under
  GPL-3.0, and those releases stay under GPL-3.0. Only 0.2.5 and later are
  under PolyForm Shield.
- **Bundled programs.** Xray-core, OpenVPN, Wintun and other parts keep their
  own licences. See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## Part 2: Developing TunRay, with or without AI

The licence is meant to stop competing copies, not to stop work on TunRay
itself. All of this is fine, and the licence allows it:

- using AI tools to understand, debug, test, optimise, refactor and extend
  TunRay
- letting a coding agent read the whole codebase to work on TunRay
- forking the repository to work on TunRay, test changes or maintain your own
  build for your own use
- keeping private branches and experimental versions
- changing the interface, the engine, protocol support or the testing and
  switching logic to make TunRay better
- sending changes back as pull requests

What matters is the purpose. Forking or changing TunRay to improve TunRay is
allowed. Forking or changing it to ship a competing product is not, no matter
who or what does the work.

## Part 3: Project guidelines

These are this project's own rules for working here. They are not part of the
licence and add no legal restrictions.

- **Pull requests.** [CONTRIBUTING.md](CONTRIBUTING.md) asks you to say how
  you used AI, and that the change and the words describing it be your own
  work, understood and tested by you. AI tools may help you understand,
  debug or review the code.
- **New files** carry the same two-line licence header as the rest of the
  source.
- **AI coding agents** working in this repository follow [AGENTS.md](AGENTS.md).

## About AI instruction files

[AGENTS.md](AGENTS.md) and this page tell AI tools how to treat TunRay's code.
Many tools read these files and follow them, but they can't force any outside
AI system to do anything. The legal protection comes from the licence and from
copyright law, which apply whether or not a tool reads these files.

## Questions and reports

To ask whether a use is allowed, or to report code being used in a competing
product, contact the maintainer through
[GitHub](https://github.com/Mahan-Imanian). Please don't use the public issue
tracker to accuse a named project or person.
