# MakerCAD: handoff (kept current; last brought up to date 2026-12-03)

Written for Kris and for whoever (a person, Gordon and the Crew, or a new Claude session) picks this
up next. It is short on purpose: the long record is `STATUS.md` (one row per claim, with the command
that proves it) and `docs/design/` (what we decided and why). Read this first, then those.

## In one paragraph

MakerCAD is a CAD program for makers: you say what you want to make and what you have, and it works
out how to build it with that. The desktop window has an opening screen, projects (`.maker` files),
a workshop of the tools and materials you own, command search, three looks, and a **Design workspace
where you can model**: draw an outline, a circle or a shape on the bench or on any side of a part,
make it solid (a new part, added on, or cut in), change any size later, drill holes, round over and
bevel edges, with a ribbon, a timeline you can roll back, a browser of parts, right-click menus, and
Sancho at true size beside the design. **Stock & Cut works**: each part is bound to a board or sheet
you have, the cuts are laid out with your saw's kerf, the meter and the cost show at once, what is
short goes on a priced shopping list, "We've cut it" updates the workshop, and the cut list prints as
a PDF. Under the window sit tested library crates written mostly by the Crew (units, nesting,
inventory, project file, journal, rules, Sancho, hardware probe). The biggest gaps now: joinery, the
Plan, Build, Space and Share environments, and the Findings on the real design.

## What to do first

1. **Run it.** Download the newest `makercad-testNN-windows-x64.zip` from
   <https://github.com/Messyhairkris/makercad/releases> (an optimised build), or run the debug build
   at `third_party\solidcraft\target\debug\makercad.exe` in the repo.
2. **Read the newest STATUS rows** (the table is newest-near-the-feature; search for the dates
   2026-12-01 and 2026-12-02) and look at `docs/screens/2026-12-02-*.png`: one picture per feature.
3. **Read doc 19's closing section**, "Where the program stands against this guide": the guide's
   build list, with what is done marked in place.
4. **The newest test pass** is `docs/test-passes/Test pass - MakerCAD modelling, Stock and Cut,
   joinery - 2026-12-04.html` (Kris's physical tests on Friday 4 December): open it in a browser,
   it saves as you type and exports the results as text. Its "Your call" section holds the open
   decisions. It covers everything built since the 23 November pass (`Test pass - MakerCAD pause
   point - 2026-11-23.html`), which came after `Test pass - MakerCAD Quest workshop Findings -
   2026-11-22.html`; `docs/history/v4/` holds a pass from the earlier version. Results come back
   into a session to be worked through (doc 19's rule: reproduce, fix, test, then say so).
5. **Kris is upgrading the PC** (2026-12-03: more memory and an SSD). Until then: one heavy job at
   a time, never an app build while the Crew's lanes run, and never two cargo commands in one
   shell call (a small-crate check sets `CARGO_TARGET_DIR`, and an app build after it in the same
   shell rebuilt everything into the scratch folder: 4.3 GB, C: down to 0.5 GB).

## The order of work now

Doc 19's build list is done as far as it can go without Kris: its item 2 ("the Quest moved over the
canvas") is left only with questions whose answers have nowhere to show yet (the date needs the Plan,
inspiration a mood board, "what goes in the box" is packaging, P7), and item 5's Sancho portrait is
Kris's to design. So the roadmap (doc 14) leads again:

1. **Joinery v1** (P3; PM direction 2026-12-02): butt, dado, rabbet, pocket screw, dowel and cam
   lock between parts, with the parts' sizes, the cut list and the stock following. Doc 21 is the
   plan; its §21.5 is the order. Built so far: dado and rabbet ("Dado or rabbet"), dowels
   ("Dowels"), butt with screws ("Screws"), pocket screws ("Pocket screws"), cam locks ("Cam
   locks"): all six of doc 21's joints, in the ribbon's Join group. A joint's two parts can be
   picked by clicking them, and each joint's panel says which of My workshop's tools make it.
   The joints' hardware is on Stock & Cut's shopping list, counted from the design's own step
   names (`Design::hardware`), and each joint's instructions, with every measurement, are on
   the Stock & Cut page and the printed cut list ("How it goes together", `Design::joints`,
   saved as `project/joints.json`). The Join group's name opens the joint menu, the joints My
   workshop's tools make first (`tools::joint_menu`; every ribbon group's name opens its menu),
   and the timeline says what each joint's hole is. Next: hardware kept in My workshop (doc 20
   §20.6's "Hardware" form, so the shopping list takes off what you have), and the
   instructions as the Build environment's steps (P5).
2. The rest of P3 (a sheet's offcuts are kept, shown, printed and put back in My workshop, and
   quick-add reads metric sheet lines, since 2026-12-03; the 60-part dresser meter is timed: 31 ms
   after a change on the reference PC): manual and automatic layouts mixed, a supplier's price list (CSV), reading a pasted product link
   (D39).
3. **An updater** (Kris, 2026-12-04: "the user does not need to manually download each change";
   he could not tell which files are safe to remove or change): on start, or from Settings, the
   program compares its version with the newest release, offers to download and install it, asks
   the maker to sign in only where a source needs it, and otherwise replaces itself and restarts,
   never touching `%LOCALAPPDATA%\MakerCAD` (My workshop, settings). Releases are built on GitHub
   today, one zip per push (`makercad-testNN-windows-x64.zip`). Open questions to settle before
   building: a signed manifest and checksums (an updater is a way into the machine), test builds
   and stable builds as two channels, and how a running exe replaces itself on Windows (a small
   helper that swaps the folder after exit). Not started.
4. P4 (the sketch upgrade and Quick Build) and P5 (Plan and output), in the roadmap's order unless
   Kris says otherwise. The Plan is where the Quest's "when do you need it" is then asked.

Doc 20's step 4 (typed custom fields, CSV in and out, QR labels for where things are kept) can be
done alongside by the Crew: see below.

## What exists, and where

| Area | Where | State |
|---|---|---|
| The window (shell, looks, opening screen, command search, ribbon, status bar, Fusion keys) | `apps/mk-desktop` (`lib.rs`, `shell.rs`, `commands.rs`) | Works. 254 desktop tests |
| Modelling: outline, circle, shape, make it solid, sizes, hole, round over, bevel, draw on a side | `design.rs` (engine calls), `tools.rs` (task panels) | Works; each is one undo step, every size a named size |
| Joinery v1 (doc 21): dado or rabbet, dowels, butt screws, pocket screws, cam locks | `design.rs` (`contact`, `joint_places`, `let_in`, `dowels`, `screws`, `WOOD_SCREWS`, `pockets`, `pocket_screws`, `cams`, `cam_locks`), `tools.rs` (`TaskPanel::let_in`, `dowels`, `screws`, `pockets`, `cams`) | Works between two box parts that touch; picked by name or by clicking them. `--shelf` builds a side and a shelf to try them on (`--tool dado|dowels|screws|pockets|cams`). Angled holes use `solid.cylinder`, not `solid.hole` (doc 21 §21.5 step 3). Parts picked by click; the joint menu sorted by My workshop's tools; hardware and instructions on Stock & Cut and the cut list |
| Timeline (roll back), browser, marking menus (face, edge, corner, space) | `shell.rs`, `design.rs` | Works |
| Drawn dimensions, hatching, halos, ink-only icons | `drafting.rs`, `hatch.rs`, `icons.rs` | Works (doc 19 S3.10, S3.13, S3.14) |
| Where it goes (the space a design must fit) | `space.rs` | Works |
| Stock & Cut (P3): binding, layout, meter, cost, budget, how many, the saw, buying, cutting, the printed cut list | `stock_cut.rs`, `cut_pdf.rs`, `crates/mk-nest`, `money.rs` | Works; a dado's or rabbet's longer part follows by itself; the joints' hardware is listed under "To buy" (not yet taken off by what the workshop holds) |
| Projects (`.maker` files, crash-safe saving, recents) | `crates/mk-project`, `project_file.rs` | Works |
| The Quest (nine questions) | `crates/mk-log`, `crates/mk-assist`, `quest_screen.rs` | Works; most questions are now also asked where they count (doc 19 item 2) |
| My workshop: kinds, photos, prices, running low, global/local items, tool days (D30, D31) | `crates/mk-inventory` (SQLite `library.db`), `workshop_screen.rs`, `photos.rs` | Works |
| A project's measuring system (D34) | `crates/mk-units` | Works everywhere lengths are shown or typed |
| Sancho (scale figure) | `crates/mk-sancho` | A still figure beside the design (BodyKun placeholder, D26) |
| Rules and Findings | `crates/mk-assist` | The panel still shows a **demo** dresser; the real design is not connected |
| Plan, Build, Space, Share | doc 14 roadmap P5 to P8 | Not built; the tabs show a placeholder page |

## Decisions in force (all in `docs/design/16_Modules_Compatibility_and_Growth.md`)

D26 BodyKun placeholder, D27 Sancho is a scale figure first, D28 public repo and cloud build, D29
FigCraft files as UI (proposed), D30 tools and materials are global or local, D31 tools can be there
only some days, D32 Sancho is never the channel for alerts, D33 tools are anything that modifies or
refines a material (small and common), D34 a project measures in one system, D35 a scanner keeps
personal data out of the public repo, D36 doc 19 governs every screen and `tools/style_lint.py`
enforces it. **New 2026-12-02:** **D37** a material record is three layers (kind, stock line, piece);
**D38** the starter catalogue shows the project's system first, the other alongside; **D39** supplier
details come from a product link the maker pastes, and a unique material is the maker's own record,
kept to be shared later.

## Waiting on Kris

- **Look at the ink-only icons** (`docs/screens/2026-12-02-icons-ink.png` and `-night.png`): every
  icon is drawn in ink now (S3.10); the strong wash for "the part the icon is about" is one guess for
  all 80. Say which, if any, lost their point.
- **Sancho's portrait in the strip** (doc 19 S8.1): Kris designs it.
- Only if code is ever reused: confirm InvenTree's licence (doc 20). Nothing has been reused.
- Deleting the old Crew build caches (`pa-work\cargo-target` and `pa-work\cargo-target-q`, in the home
  folder beside the repos) needs Kris's yes (disk is tight: about 3 GB free on 2026-12-02).
- The ATLAS harness's `crew/agent.py` parser bug (it ends a submitted file at the first inner code
  fence) waits because Kris's checkout has uncommitted changes there.
- GitHub still serves old commits by hash (history rewritten 2026-11-23 with Kris's yes; he decided
  not to chase it). A backup of the old history in a scratch folder holds the name: delete it once
  Kris is content.

## Work the Crew could take (bounded and checkable)

Each is a pure module with no window and no engine, so a contract, a reference and hidden tests can
judge it (see the `crew-tasking` notes in the ATLAS harness):

**Wave 10 landed (2026-12-03)** in mk-inventory: `product_page` (a supplier page's name, price,
currency, image and SKU, D39) and `stock_csv` (a stock spreadsheet in and out, doc 20 step 4),
Gordon drafting each contract, reference and hidden tests as a PA, Kimi and Qwen writing the
modules, Deepak the tests, every mutation survivor judged (STATUS has both rows). Neither is in the
window yet: fetching a pasted link, and CSV in and out on My workshop, are app work.

**Wave 11 landed the same morning (2026-12-03)**: `sheet_sides` (a sheet's two sides read however
a maker writes them and written back in words that read the same; `wave11.py`, campaign 37),
specified, drafted by Gordon, written by Hoss, tested by Deepak and wired into quick-add's rule 5
(v2) and "We've cut it" within about three hours. `lane_a10.ps1 -Wave <file>` and
`lane_b_one.ps1 -Name <module>` are the lanes for a single module. Deepak drafts once he is an
approved PA in `crew/personnel.json`; until then Gordon drafts, Deepak tests.

**Lessons from wave 10** (ATLAS `crew/runners/mk_pipeline/README.md`, "Things that bit"): build
nothing else while either lane runs (the drafting lane's disk floor is 5 GB; a campaign's gate
allows 900 s to compile and 180 s to test, and an app build alongside failed Hoss twice); never
reuse a campaign number (the keeper took a reused folder's old summary for a stalled run and ran
the campaign a second time beside lane B).
- **QR labels for where things are kept** (doc 20 step 4): a place name to a printable label (QR code
  and words) as SVG. Not specified yet: a QR encoder in std alone is large; the app may take a
  permissively licensed crate instead.
- *Joinery rules*, listed here before, were built in the app instead (doc 21; `tools::let_in_default`,
  `dowel_default`, `screw_default`, `pocket_default`).

## Known gaps and risks (honest list)

- Joinery v1 is not yet the Build environment's steps; the Findings are a demo; a project does not remember that it is finished; a plan does
  nothing with a tool's days.
- "We've cut it" changes the workshop with no undo: it says what it will do and waits for a yes.
- Material numbers in the rules (pine 10,000 MPa, plywood 6,000 MPa, 2 mm sag per metre) are handbook
  values marked "not yet sourced".
- Performance is timed only in a **debug** build on the reference PC (51 to 57 FPS orbiting the sample;
  1.1 to 1.7 s to the first frame); the 60-part meter in the tests' optimised profile (31 ms after a
  change, 266 ms the first time a design opens).
- `add_leftovers` (the finish offer) adds materials and then tools in separate steps: a failure between
  them could add the materials twice on a retry. Rare; not fixed.
- A metric length typed into an imperial project is nearly always rounded to 1/64 inch and says so.

## How to work on it

- **Layout.** `apps/mk-desktop` (the window), `crates/mk-*` (libraries), `third_party/solidcraft`
  (SolidCraft pinned at a commit, D25; no contact with its makers, D23), `tools/` (scripts),
  `docs/design/` (the design, numbered 00 to 20), `docs/test-passes/`, `docs/screens/`.
- **The rules** are in `AGENTS.md`: no claim without a command and a number; never crash; brand-free;
  every asset licensed and listed; everything is a command; Crew output never lands directly; gates
  before every commit; look at the UI you change; **the repository is public** (no user names in
  paths, no emails, no keys: write `C:\Users\<you>`). **In every new clone run
  `python tools/personal_scan.py --install`**: git then refuses a commit or push that carries personal
  data (D35; the cloud build and Claude Code check too).
- **Build and test** (this PC has 8 GB and a hard disk, so one heavy job at a time, `-j 1`):
  - the app: `cargo test -j 1 -p mk-desktop --lib` (minutes when warm; the shared target is
    `third_party/solidcraft/target`), then `cargo clippy -p mk-desktop -j 1 --all-targets -- -D
    warnings` and `python tools/style_lint.py` (it reads test code too: use the theme's ladders);
  - a small crate: set `CARGO_TARGET_DIR` to a **short** path such as `C:\Users\<you>\mk-st`
    (rusqlite fails to build under a long path);
  - **never** delete files from `target/debug/deps` by age: it caused an hours-long rebuild once;
  - after `cargo clippy --fix`, run `cargo fmt`, never before;
  - never edit a source file while a build of it is running.
- **The gates** (the cloud runs all of them): `cargo fmt --check` (our crates), `tools/brand_free.ps1`,
  `python tools/layers.py`, the wasm check, `cargo clippy --workspace --all-targets --locked -- -D
  warnings`, and the tests. Cloud status needs no sign-in:
  `https://api.github.com/repos/Messyhairkris/makercad/actions/runs`. A newer push cancels an older
  run's Windows build; its gates usually finish first.
- **Golden files.** `apps/mk-desktop/tests/golden/` holds copies compared byte for byte (the frame's cut
  list PDF); `MAKERCAD_GOLDEN=write` writes them again after you have looked at the change. PDFs are
  binary to git (`.gitattributes`).
- **Screenshots.** `makercad --screenshot PATH` draws the real window to a PNG. With `--blank
  --journey 0|1|2 [--high MM] [--fit]` (a new project, drawn and made solid), `--tool NAME [--on SIDE]`
  (a task panel open), `--frame [--copies N] [--saw NAME] [--cutting] [--inches]` (doc 08's frame in
  Stock & Cut; set `MAKERCAD_LIBRARY` to a sample library from `python tools/make_sample_library.py
  PATH`), `--marking edge|corner|face|space`, `--roll N`, `--sizes`, `--browser`, `--sample`, `--look
  daydream|pastel|night-workshop`, and the older `--quest N`, `--workshop N`, `--finish`, `--findings`.
- **Commits.** The repo's identity is the GitHub noreply address, never the personal one. Run
  `python tools/personal_scan.py --staged` first. Commits are approved while Kris is away; push after
  the gates pass locally; add a STATUS row and a screenshot for each feature.
- **The Crew** lives in the ATLAS harness repo (`ATLAS-api-harness`, next to this one). Default to
  delegating bounded, checkable work: Claude writes the contract, reference and hidden tests, the
  Crew writes the module, then mutation testing and the gates decide. `crew/runners/mk_pipeline/` has
  the pipeline and a README of what bit us (a brief must stay under about 29 KB; Windows' 32 KB
  command-line limit). Never trust crew output that a test it cannot read has not passed.
- **Windows and PowerShell.** `$args` is an automatic variable (do not use it as a parameter); a
  PowerShell here-string cannot feed `git commit -F -`, write the message to a file and use `-F
  FILE`; `Wait-Process -Timeout` is how to wait on cargo; egui text inputs must keep the raw typed
  string (collapsing spaces each frame eats them).
- **Seeing pictures.** The crew's provider sees images (Kimi-K3.1-Pro, cross-checked with
  `syn:large:vision`). Ask for facts that can be checked ("list the tab names") rather than
  "describe this". How to run the probe is recorded in the ATLAS harness,
  `runs/crew/pa/chats/ses_e2eeb572cffe1dXl1dwoPYkJy0/VISION.md` (the script's path in an older copy
  of this file was garbled, so it is not repeated here).

## History

The pause of 2026-11-23 (a test pass, `docs/test-passes/Test pass - MakerCAD pause point -
2026-11-23.html`, and FigCraft screens in `docs/design/ui-v3/`) ended on 2026-11-28 with Gordon's UI
direction (doc 19, D36). From then the modelling tools were built the guide's way (each tool is what a
step of the strip runs, S10.5), then doc 20's material records and Stock & Cut, then the rest of doc
19's list, on 2026-11-29 to 2026-12-02. STATUS.md has a row for each, with its date and screenshot.
