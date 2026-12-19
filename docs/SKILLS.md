# Skills, plugins and tools

Every skill, plugin and developer tool collected for Tenfoot, what each is for, and how to get it back on a
new PC. **Add a line here whenever one is added.** Licences and exact sources of the copied skills are in
`.claude/skills/SOURCES.md`; the research behind the tools is in `docs/research/2026-12-18-tools-and-skills.md`.

## Where they live

- **In the repository** (`.claude/skills/`): they come with `git clone`, nothing to install.
- **Per machine** (`~/.claude/skills/`, plugins, cargo tools): reinstall with the commands below.
- **Typed by the owner only**: some skills can't be started by an agent. They are marked *(owner types)*.

## In the repository: design and interface reviews

| Skill | What it does |
|---|---|
| `impeccable` | Owns the visual system: design, critique, audit and polish of a screen. |
| `better-interface` | One ranked review across accessibility, layout, writing, type, colour, polish and motion. |
| `better-accessibility` | Focus, text size, contrast, screen-reader names. Its findings block a screen. |
| `better-layout` | Grouping, alignment, reading order, room for long or translated text. |
| `better-writing` | Labels, errors, empty states, confirmations, in the product's voice. |
| `better-typography` | Type scale, spacing, wrapping, truncation. |
| `better-colors` | Palettes, colour tokens, contrast. |
| `better-ui` | Corner radius, optical alignment, shadows, icon states. |
| `better-motion` | What should move, with exact durations, curves and distances. |
| `interface-review` *(owner types)* | Reviews a change (branch or uncommitted work) for interface problems it added. |
| `explain-interface` *(owner types)* | Explains how a site or effect was built from a URL or screenshot. |
| `unslop` | Turns a generic-looking screen into one with its own character. |
| `build-design` | Builds UI that matches a Figma file or design picture. |
| `learn-taste` | Turns the owner's design corrections into written rules. |
| `apple-design` | Apple's approach to motion, depth and type. |
| `emil-design-eng` | Emil Kowalski's polish details for components and interactions. |

## In the repository: motion

| Skill | What it does |
|---|---|
| `animate` | Builds one animation, deciding whether it should move at all first. |
| `review-animations` *(owner types)* | Strict review of motion code. |
| `improve-animations` | Audits all motion and writes a fix plan. |
| `remove-animations` | Finds motion that isn't needed and removes it. |
| `find-animation-opportunities` | Finds places that should move (read-only). |
| `choreograph` | Several things moving together: order, overlap, what stays still. |
| `animation-performance`, `animation-vocabulary`, `gestures`, `fix-layout-shift` | Web-focused helpers; rarely useful for Slint. |

## In the repository: code quality and testing

| Skill | What it does |
|---|---|
| `thermo-nuclear-code-quality-review` *(owner types)* | Very strict maintainability review; end of each phase. |
| `deslop` | Removes AI-style clutter from code. |
| `rust-best-practices` | Idiomatic Rust; Clippy still has the last word. |
| `systematic-debugging` | Root cause before any bug fix. |
| `test-driven-development` | A failing test first for bug fixes. |
| `verification-before-completion` | Evidence before saying something works. |
| `create-verification-skill` | Writes a project skill that drives the app like a user. |
| `desktop-a11y-testing-coach` *(owner types)* | Plans Narrator and NVDA checks. |
| `state-machine` *(owner types)*, `break`, `break-ui`, `prototype`, `variant` | Render every state of a part, try worst-case data, build options side by side (web-oriented). |
| `afk`, `upskill` | Work through the project while the owner is away; propose new skills and automations. |
| `ask-emil`, `ask-sonner`, `pick-ui-library`, `mobile-native`, `animate-expo`, `write-swift` | Came with the set; not useful for Tenfoot (web, React Native or Swift). |

## Per machine: skills

| Skill | What it does | Install |
|---|---|---|
| `slint` | Slint's own guide for `.slint` code. Comes with the Slint plugin below. | with the plugin |
| `property-based-testing` | Proptest suites (Trail of Bits). | `npx skills add trailofbits/skills --skill property-based-testing` |
| `tastemaker` | UI taste and anti-generic checks. | already in `~/.claude/skills` |
| `frontend-design` | Visual direction for new UI. | already in `~/.claude/skills` |
| `agent-reach` | Read-only reading of GitHub, YouTube, Reddit and other sites. | already in `~/.claude/skills` |
| `usage-budget` | Spends the rest of the week's allowance on current work. | already in `~/.claude/skills` |

## Per machine: plugins

| Plugin | What it does | Install |
|---|---|---|
| `slint@slint` 1.19.1 | Slint skill, slint-lsp errors for `.slint` files, Slint docs search, one-screen preview without a build. | `claude plugin marketplace add slint-ui/ai-plugins`, then `claude plugin install slint@slint` |
| `rust-analyzer-lsp` | Rust code intelligence. | `claude plugin install rust-analyzer-lsp@claude-plugins-official` |

## Per machine: developer tools

| Tool | What it does | Install |
|---|---|---|
| `slint-lsp` 1.19.1 | The Slint error checker the plugin uses. | `cargo install --locked slint-lsp --version 1.19.1` |
| `cargo-deny` | Licences, security advisories, sources; part of `npm run check`. | `cargo install --locked cargo-deny` |
| `cargo-about` | Third-party notices (`npm run notices`). | `cargo install --locked cargo-about --features cli` |
| `cargo-nextest` | Alternative test runner; installed, not used yet. | `cargo install --locked cargo-nextest` |
| Pillow (Python) | Screenshot compare (`npm run shots:compare`). | `python -m pip install pillow` |
