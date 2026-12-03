# 19 - The UI and interaction style guide

**Canonical rule set.** The illustrated version, with the reference screenshots and the
annotated figures, is `makercad_v5/UI_direction/MakerCAD UI direction.html` beside this
repository (its source is `MakerCAD-UI-direction.source.html` there, rebuilt with `build.py`).
It is kept out of this repository because the references in it are third-party images. If the
two disagree, this file wins and both are fixed in the same change.

**Enforced, not remembered.** `tools/style_lint.py` (run by the cloud build) fails on a text
size, corner radius or line width off its ladder (S3.6 to S3.8) and on a colour named outside
`apps/mk-desktop/src/theme.rs` (S3.3); `--fix` moves a literal to its ladder step.

Written 2026-11-28 for Claude as PA and for the Crew. Read this before any work on a screen,
a panel, a control, an icon, a message, or a flow. Where this document and an older design
doc disagree, this document wins and the older one is corrected (the same rule as
`docs/design/00_README.md`).

## Why this exists

The PM's words, 2026-11-28:

> "The design work so far has been fine, but Claude often chooses specific design ideas
> repeated too often. This program is supposed to help folks unfamiliar with 'making'
> working them through the steps and towards an achievable final product. The pieces are
> starting to come together, but not the polish needed to help new users navigate
> comfortably and experienced users to enjoy the added structure instead of skipping."

Three failures to design against, in the order they cost us most:

1. **The repeated idea.** One good pattern (a card, a strip, a badge, a chip) gets applied
   to every surface until it means nothing. The fix is S9: every idea has one home, and a
   register the PA must read before adding a second.
2. **The novice is dropped.** The window shows everything a CAD program has and nothing
   that says "do this next". The fix is S4 and S5: one next action, always, in Guided mode.
3. **The experienced user is slowed.** Guided structure that cannot be dismissed becomes
   the thing experts route around. The fix is S6: structure is collapsed, never removed.

## How the reference images were read

The PA is a text model and cannot see pictures, so the six visual references were measured
(pixel palettes) but never described. On 2026-11-28 that was fixed: the crew's provider serves
working vision models, and **Kimi-K3.1-Pro** read all six correctly, cross-checked with
**syn:large:vision**. What they reported is the table in S3 and it changed the palette (a warm
accent, not a cool one) and added five rules (graph paper, hatching, drawn dimensions, the line
ladder as drafting weights, washes only in Atelier).

The full record - which models work, which silently ignore images, and the exact command - is
`runs/crew/pa/chats/ses_e2eeb572cffe1dXl1dwoPYkJy0/VISION.md` in the ATLAS harness, and the
tool is `MakerCAD/tools/vision_probe.py`. Use it before writing a rule about how something
looks: a fluent wrong description and a right one are impossible to tell apart without a check.

## The design position

**S1.1** MakerCAD is a **project workspace that contains a CAD environment**, not a CAD
program with a project add-on. Every screen belongs to a project; the canvas is one surface
of that project, not the whole program.

**S1.2** The unit of work is the **project**. The unit of the canvas is the **design**. A
project has one or more designs.

**S1.3** The program must be legible to someone who has never used CAD: at any moment, one
next thing is named, in words they already know.

**S1.4** The program must never slow down someone who has used CAD: every guided affordance
is one click to dismiss, has a keyboard equivalent, and the choice is remembered per project.

**S1.5** The environment (floor, wall, bench, reference objects) is **not geometry**. It never
takes a click, a snap, a measurement, a selection or an export. It is drawn behind everything
and answers nothing.

## The surfaces

**S2.1** There are **five surfaces and one spine**, and no sixth surface:

| Surface | Where | Holds |
|---|---|---|
| Application bar | top, full width | project name, save state, undo/redo, mode switch, search, help |
| Ribbon | under the application bar | environment tabs, then groups of commands |
| Browser | left | the project tree: intent, space, components, bodies, sketches, origins, materials, log |
| Canvas | centre | the stage and the design |
| Timeline | bottom | the design's features, in order |

The spine is the **Project rail** (S2.2): the project's stages, always in the same order.

**S2.2** The stages are fixed and always spelled the same way: **Intent, Space, Sketch,
Model, Material, Plan, Build, Log.** They are the same eight in every project. A stage with
nothing in it is still shown, greyed, never hidden: a person must be able to see where they
are in the whole job.

**S2.3** **Panel budget: two.** At most two side panels are open at once (the browser counts
as one). The canvas never falls below 55% of the window's width. When a third panel would
open, the oldest closes.

**S2.4** **One dialog type.** Core work happens in a task panel attached to the ribbon (the
same as the way SolidCraft and Fusion present a feature's parameters). There are no floating
windows for modelling, no nested modals, and no dialog that opens a dialog.

**S2.5** A surface never moves between modes. Guided and Direct (S4) change what a surface
shows, never where it is.

## The visual language: drawn, not rendered

The PM's direction: *"slightly hand drawn but fully capable CAD program that works like
Fusion 360."* The two halves are not in conflict because they apply to different pixels.

**What the references actually are (checked 2026-11-28, with vision models).** The six visual
references in `makercad_v5/UI_examples` are not abstract mood boards. Two vision models, asked
independently, agreed on all six:

| Ref | What it is | What it teaches |
|---|---|---|
| 1 | Blue ballpoint architectural floor plans on faint graph paper, with a dark pen | graph paper as the ground; one ink; loose annotation arrows |
| 2 | Ink-and-pencil technical study of a shell roof (Los Manantiales), plan + sections, on aged paper | bold structural line, hairline construction line, dense hatching |
| 3 | Ink architectural concept sheet: floor plan, two elevations, a perspective, with dimensions and notes | dimension notation as part of the drawing; light washes over ink |
| 4 | Watercolour interior rendering of a foyer over light pencil | the *rendered* register: soft washes, ivory/beige, one deep red accent |
| 5 | Monochrome engineering drawing of a flange housing: orthographic, section, shaded isometric | the *plate* register: black/grey linework, uniform precision, callouts |
| 6 | Hand-drawn front elevation of a house in red-maroon pen on pale blue-green | a two-colour hierarchy: calm neutral ground, one warm accent defining structure |

Two registers run through the set, and they are the two the program needs: the **plate**
(precise, monochrome, dimensioned, for building from) and the **rendering** (washed, warm,
for deciding and presenting). MakerCAD's Workshop mode is the plate. Its Atelier mode is the
rendering.

**S3.1 The boundary is the canvas edge.** Chrome (bars, panels, ribbons, buttons, the timeline,
labels, icons) may look drawn by hand. Geometry (edges, faces, dimensions, the grid, the model)
is **exact**: crisp, anti-aliased, never wobbled, never stylised. If a person cannot trust an
edge to be where it is drawn, the program is broken.

**S3.2** "Drawn" means, concretely, and only this: a warm paper surface; an ink line that is
allowed 0.5 px of asymmetry at corners; graphite-blue shadows instead of black; labels in a
humanist sans; hatching and dimension notation where a draftsman would use them; no gloss, no
bevel, no 3D chrome. It does **not** mean: sketches of tools, hand lettering, torn paper, tape,
doodles, wobbly panel outlines, or anything that costs a redraw per frame.

**S3.3 Five colour roles, and no sixth.** A colour belongs to exactly one role:

| Role | Job | Value | Note |
|---|---|---|---|
| `env` | the stage: floor, wall, background | `#dfe6e4` pale blue-green | the ground in refs 1, 4 and 6 |
| `surface` | panels, bars, the paper | `#f4f2ec` warm paper | refs are ivory/aged paper, never white |
| `ink` | text, icons, and every line | `#26292b` with a blue bias; `#6b7075` muted | refs use one dark ink, not black |
| `material` | the model's own colour | per material, muted | refs 3 and 4 use taupe, timber, ivory |
| `accent` | selection, and the one next action | `#b5763c` ochre / terracotta | refs 3 and 6 put one warm accent on a neutral |
| `alert` | warning, danger, refusal | `#8f2f1f` brick red, always with an icon and a word | refs use red as annotation, so an alert must be more than red |

**S3.4** `accent` is used for selection and for **one** next action at a time. If two things on a
screen are accented, one of them is wrong. Accent is **warm** (ochre); the earlier teal proposal
is retired because no reference uses a cool accent for emphasis.

**S3.5** `alert` is never used for emphasis, never for "new", never for "look here". Because the
references use warm red for ordinary annotation, an alert is **red plus a symbol plus a word**;
colour alone is never the signal.

**S3.6 The line ladder maps to drafting practice, not to a design system.** Three weights:
3 px is the structure (a silhouette, a selected edge, a cut boundary); 1.5 px is a visible
edge; 1 px is a hidden edge, a construction line, a dimension or a divider. This is why the
drawings read so clearly: the weight carries the meaning.

**S3.7** **Radius ladder: three values.** 4 px (chips, small controls), 10 px (panels, buttons),
16 px (the one card shape). Nothing else. A drawing sheet has no rounded corners; the radii exist
only so the software feels soft, and they are small on purpose.

**S3.8** **Type ladder: four sizes.** 11 (labels, secondary), 13 (body), 16 (a panel heading),
22 (a screen heading). Two weights only: regular and strong. No italics for emphasis, no
letter-spaced capitals except an 11 px section label. **Numbers in a drawing use the mono face**,
because a dimension is data, not prose.

**S3.9** **Elevation: one level.** One shadow value, used only for the task panel and the notice.

**S3.10** **Icons:** 24 px grid, 1.5 px stroke, one idea each, no text inside, no colour except
`ink`; selected or disabled changes opacity, never hue.

**S3.11** **Motion: none that carries meaning.** No animation is the only way to know something
happened. A transition is at most 120 ms and may be switched off entirely.

**S3.12 The stage's grid is graph paper.** 10 mm minor and 50 mm major lines, faint blue-grey,
drawn on the `env` colour. Not a generic 3D grid, not a perspective floor of dots. It is the
cheapest way to say "this is a drawing" and it is in three of the six references.

**S3.13 Hatching is the material language.** A cut or a material face is shown with a hatch
pattern (wood grain lines, ply cross-hatch, foam dots, metal 45-degree lines), never with a
photographic texture and never with a saturated fill. This replaces textures entirely: it is
cheaper on the HD 530, it matches every reference, and it survives printing.

**S3.14 Dimensions are drawn, not floated.** A dimension is an extension line, a dimension line
with two arrowheads, and a number on it, in the mono face. A bare number beside a face is not a
dimension and must not be used where a person is checking a measurement.

**S3.15 Washes belong to Atelier, never to the model.** A watercolour wash is allowed on the
inspiration board, the project log, the empty state and the Atelier stage. It is never applied to
the model, never behind a dimension, and never behind body text.

**S3.16 A title block is allowed, once.** A small sheet-title block at the bottom-right of the
canvas (project name, design name, scale, date, revision) is in the reference language and costs
almost nothing. It is one block per canvas, never repeated in panels.

## Two modes: Guided and Direct

This is the single mechanism that serves both the novice and the expert. It is not two
programs; it is one program with two levels of disclosure.

**S4.1** The same canvas, the same commands, the same data, the same file. A mode changes
**what is disclosed**, never what is possible.

**S4.2** **Guided** is the default for a person's first project. **Direct** is never a
default; it is chosen, and remembered per person (and can be set per project).

**S4.3** The switch is **one control**, always in the same place in the application bar,
showing the current mode in a word plus its state. It is never inside a menu.

**S4.4** Guided adds exactly **three** things, and nothing else:

1. the **Project rail** (the eight stages), expanded;
2. the **step strip** (S5), which names one next action;
3. the **why line**: one sentence under the step strip saying why that is next.

**S4.5** Direct removes exactly those three. It changes no colour, no layout, no command.

**S4.6** A person may switch at any time, in the middle of a task, and lose nothing. The
switch never asks a question, never warns, never restarts a flow.

**S4.7** Guided is not a wizard. There is no "step 3 of 12", no progress bar for the whole
project, and no way to be "off the path": every stage is reachable at any time.

## The step strip (Guided)

**S5.1 One next action, never two.** At any moment the strip names exactly one thing to do.
If several are possible, the one that unblocks the most is chosen, and the rest wait.

**S5.2 Anatomy of a step, in this order:** a verb phrase ("Draw the outline"), the object
("of the shelf"), one line of why ("so the model knows what to pull up"), and the key that
does it. No more than 12 words in the verb phrase.

**S5.3 Steps are derived, not scripted.** The next action comes from the project's stage
and the design's actual state (no sketch, an empty sketch, a sketch that is not closed, a
body with no material). It is a rule over facts, like Sancho's findings, so it cannot drift
from the design.

**S5.4 A step can be skipped.** Skipping is recorded in the project log and is never
repeated, never counted against the person, and never shown as incomplete.

**S5.5 No step is a modal, ever.** The strip sits above the timeline and never covers the
canvas. A person can ignore it and use the ribbon directly; the strip updates to match what
they did.

**S5.6 Advancing is silent.** When a step is done the strip shows the next one. No
animation, no sound, no modal, no check-mark celebration.

**S5.7** If the same step returns more than twice, the step is wrong (a rule over facts is
wrong, or the action does not do what the step says). Fix the rule, do not re-word the step.

## The fast lane (Direct)

**S6.1** Every command is reachable in **two actions**: command search, or one shortcut.
No command may exist only at the bottom of a group menu.

**S6.2** Search ranks by **what is possible now**: a command that needs a face ranks below
one that needs nothing when nothing is selected. Alphabetical order is never the ranking.

**S6.3** The marking menu (right-click on the canvas) shows at most **8** items and is
context-sensitive: a face, an edge, a point and empty space each give a different set.

**S6.4** Shortcuts follow Fusion 360 where Fusion has one, because that is the muscle memory
a CAD user arrives with: E extrude, H hole, Q press/pull, F fillet, M move, L line, R
two-point rectangle, C centre-diameter circle, D dimension, T trim, O offset, I measure,
P project, X construction, S command search, V visibility, Delete delete.

**S6.5 Structure is collapsed, never removed.** A Direct user can open the rail and the
strip at any time, and finds them exactly as a Guided user left them.

## Voice

**S7.1** Second person, present tense, imperative for actions: "Pick the face you want to
hollow." Not "The face can be selected by the user."

**S7.2** Name the object, not the abstraction: "the top board", not "the selected feature".

**S7.3** Say what will happen before it happens: "This will cut a 6 mm hole through both
boards."

**S7.4** No exclamation marks. No "Oops", no "Congratulations", no "Great job". The program
is a colleague, not a coach.

**S7.5** An error is three sentences at most: what happened, why, what to do next. It names
the thing that refused and the value that was refused.

**S7.6** Sancho has his own voice and the chrome does not borrow it. A button never says
what Sancho would say.

## Sancho's three presences

**S8.1 The guide.** A small portrait in the step strip, with at most one line of speech. He
speaks when the facts change, not on a timer.

**S8.2 The scale figure.** In the canvas, at true size, beside the model. He is the ruler:
he makes a 2 m dresser and a 20 mm bracket feel different.

**S8.3 The companion.** In the Plan and Build stages he stands beside the material stack or
the assembly step, as a visual guide.

**S8.4** He never delivers an alert (decision D32). A warning lives where the fact is: on the
part, in the panel, on the plan. Sancho may react to it; he may never be the only place it
appears.

**S8.5** Mute is instant and complete: one control, remembered, and it costs nothing.

## The repetition register

This is the rule that answers "Claude often chooses specific design ideas repeated too
often". Every design idea is a **pattern with an ID and one home**.

**S9.1** Before using a pattern, read the register below. If the pattern has a home and this
is not it, do not use it.

**S9.2** Using a pattern outside its home needs one written sentence in the pull request:
why this screen cannot do its job without it.

**S9.3** A new pattern that does the same job as an existing one must **retire** the
existing one in the same change. Two patterns for one job is a defect.

**S9.4** Per screen, at most: one card shape, one strip, one badge, one chip style, one
notice. A second of any of these is a defect unless the register says otherwise.

**S9.5** A pattern is described by its job, never by its look: "the thing that names the next
action" (the step strip), not "the blue bar".

### The register (as at 2026-11-28)

| ID | Pattern | Its job | Its one home | Do not use it for |
|---|---|---|---|---|
| P1 | Step strip | names the one next action | Guided mode, above the timeline | progress, status, tips, anything with two items |
| P2 | Project rail | shows the eight stages and where you are | left edge, Guided mode | navigation between designs, a menu |
| P3 | Task panel | collects a command's parameters | attached to the ribbon | settings, wizards, confirmations |
| P4 | Finding | one rule's judgement about the design | the Findings panel | tips, praise, onboarding, Sancho's speech |
| P5 | Chip | one small fact about a thing (a tool's days, a material's scope) | inline, next to the thing | navigation, filters, tags-on-everything |
| P6 | Card | one project, in a list of projects | the opening screen | panels, steps, findings, settings |
| P7 | Badge | a count on an icon | the application bar | status words, labels, categories |
| P8 | Notice | a transient confirmation of something **just done** | over the canvas, bottom centre | errors that need an action, hints, tips |
| P9 | Empty state | what to do when a panel has nothing | inside that panel | the canvas (the canvas shows the stage) |
| P10 | Inline why | one sentence explaining a rule's reasoning | inside a finding's detail, and the why line | tooltips, help text, every label |

## The journey: keeping the flow from being skipped

The PM, 2026-11-28: *"I want more direct instruction on how to better make the entire flow of the
project feel seamless and part of the journey, rather than something everyone skips to get to the
tools."*

The measured facts behind this section. A vision model was asked to look at five real MakerCAD
screens and say, bluntly, what a beginner would do. Three findings, quoted:

- The opening screen: *"Sancho says 'Tell me what you want to make', echoed by 'Start something
  new', but there's no obvious button or input. A beginner must guess the whole card is
  clickable... no strong primary CTA... nothing actually looks like CAD yet."*
- The Quest: *"Solid, Stock & Cut, Plan, Sancho and the Intent card are unexplained jargon... the
  center is crowded, text is tiny and low-contrast, and huge empty areas waste space."*
- The Design workspace: the only thing pointing at a next action is a search box reading
  *"Search or say what to do..."* and a note reading *"Sketch and make tools come next."*

That is the whole problem in three quotes. The journey is a **separate place** (a screen you leave),
it **asks before it gives**, and it **speaks in the program's words, not the maker's**.

**S10.1 The journey is not a screen. There is no screen you leave to do it.** The project opens
with the design and the canvas already there, and every question is asked over that canvas, in the
task panel or the strip. A person who has to navigate somewhere to "do the journey" will learn to
skip that place, and they will be right to.

**S10.2 Never ask before showing.** The canvas is never empty. A new project opens with a starter
body on the stage, framed, with Sancho beside it - something to turn while the first question is
answered. "Nothing actually looks like CAD yet" is a defect, not a first impression.

**S10.3 Every question has a visible consequence, in the same breath.** If answering changes
nothing a person can see, it is homework and it will be skipped. Each stage's answer must change
the canvas or the title block immediately (the table below is the contract).

**S10.4 Every question has a default, and Enter accepts it.** No question is unanswerable, none
requires a number the person does not know yet, and none blocks. A person can press Enter through
the whole journey in under a minute and get a sensible project; the answers are then editable in
place, at any time, with the same effect.

**S10.5 The journey *is* the first use of each tool.** "Draw the outline" is not a step before the
sketch tool; it is the sketch tool, opened with the plane and the size already filled in from what
the person said. There is no seam between the guided path and the tools because the guided path
*runs* the tools. This is the single most important rule in this section: a step that does not
invoke a real command is a tutorial, and tutorials are what people skip.

**S10.6 Answers are asked at the moment of need, not up front.** Do not ask about material at the
start. Ask when the first feature needs a thickness, in that feature's task panel, with a default,
and say what it is for. Anything the project can infer is inferred and shown, never asked.

**S10.7 One primary action, always in one place.** At every moment there is exactly one filled
button, in the same position (bottom of the step strip, right-aligned), in `accent`, with the verb
in it: "Draw the outline", "Make it solid", "Next: your materials". It is the only filled control
on the canvas. Kimi's "no strong primary CTA" is what its absence looks like.

**S10.8 The maker's words, not the program's.** The eight stages are shown in plain words, with the
program's word available on hover and in search:

| Stage | Shown as | On hover |
|---|---|---|
| Intent | **What it is for** | Intent |
| Space | **Where it goes** | Space |
| Sketch | **Draw it** | Sketch |
| Model | **Make it solid** | Model |
| Material | **What it's made of** | Material |
| Plan | **How to cut it** | Stock & Cut |
| Build | **How it goes together** | Build |
| Log | **What happened** | Log |

"Solid", "Stock & Cut", "Plan" and "Sancho" are not shown to a person who has not met them: each is
introduced once, in the sentence where it is first used, and never as a label alone.

**S10.9 What each answer changes.** This is the contract behind S10.3. Nothing is asked unless the
right-hand column exists.

| Stage | The question | What changes on the canvas at once | Where the answer is reused |
|---|---|---|---|
| Intent | What is it for? | the title block's description line; Sancho's first remark | the log's opening line; Sancho's findings |
| Space | Where will it live? | the stage (bench, room, floor) and Sancho's size | snap limits, maximum dimensions |
| Sketch | What shape? | the profile appears | the extrude's profile |
| Model | How thick / how tall? | the body appears, hatched | the part in the cut list |
| Material | What is it made of? | the hatch changes; the wall thickness and stock size follow | cut list, cost, warnings |
| Plan | How do I cut it? | the boards lay out on a sheet | the shopping list and the offcut count |
| Build | How does it go together? | the assembly steps number on the model | the printed instructions |
| Log | What happened? | the finished page appears | the exported document |

**S10.10 Skipping is a collapsed strip, not a different program.** "Skip to designing" collapses
the strip to a single line ("Steps are hidden. Show them.") and leaves the rail in place, greyed.
It changes no mode, no layout, no tool. One click brings the steps back, at the same stage, with
every answer intact.

**S10.11 The skip is honest about what it costs.** When a skipped stage becomes relevant, the strip
says so once, in terms of the work already done: "You haven't said what it's made of. The wall is
3 mm; plywood needs 6 mm." Never "please complete your profile". Never twice.

**S10.12 The journey is continuous in place.** Between stages the camera does not move, the layout
does not change, and the model does not disappear. Progress is the model becoming more complete and
the title block filling in - not a bar, not a percentage, not a new screen. If a stage transition
can be noticed at all, it is a line of text changing.

**S10.13 Undo covers the journey.** An answer given in a task panel is one undo step, the same as a
feature. A person who answers wrongly presses Ctrl+Z and is back where they were, with the
question still open.

## The checklist before a UI commit

Answer all fourteen. A "no" is a change, not a note.

1. Which of the five surfaces did this change, and did it stay in its home? (S2.1, S2.5)
2. Is there exactly one accented thing on the screen? (S3.4)
3. Is every colour one of the five roles, and is `alert` doing only its job? (S3.3–S3.5)
4. Are the line, radius and type values from the ladders? (S3.6–S3.8)
5. Does Guided still name exactly one next action? (S5.1)
6. Can a Direct user do this in two actions? (S6.1)
7. Would an experienced user have to dismiss anything? If so, is it remembered? (S1.4, S4.6)
8. Does any new pattern duplicate an existing one? (S9.3)
9. Is the text second person, imperative, and specific? (S7)
10. Is any meaning carried only by motion or only by colour? (S3.11, S8.4)
11. Did you look at the screen you changed, as a picture, before committing? (AGENTS.md)
12. Is the stage grid graph paper, and is any material shown by a hatch rather than a
    fill? (S3.12, S3.13)
13. Are dimensions drawn with lines and arrowheads, numbers in the mono face? (S3.14)
14. Is the accent warm, and is any alert more than colour alone? (S3.4, S3.5)

## Open decisions for the PM

These are the questions this guide cannot answer alone. Each has a recommendation, not a
decision.

1. **The mode's name.** "Guided" and "Direct" are placeholders. The words a person sees
   matter more than the mechanism.
2. **Where the mode switch lives.** Recommendation: application bar, right of undo/redo,
   as a two-word control.
3. **Whether a new project always starts Guided,** even for someone who chose Direct on
   their last one. Recommendation: yes for the first three projects, then their choice.
4. **The stage order.** Recommendation: Intent, Space, Sketch, Model, Material, Plan, Build,
   Log. "Space" before "Sketch" because a room-sized job measures first.
5. **Whether the rail shows all eight stages or only those the project uses.** Recommendation:
   all eight, greyed, because the whole job is the point.
6. **Whether Sancho's portrait counts as a sixth surface.** Recommendation: no, he is part
   of the step strip.
7. **Whether the hand-drawn look extends to icons.** Recommendation: yes for the stroke, no
   for the shape: one consistent 1.5 px stroke, no sketchy double lines.
8. **The precision shown on screen.** Already decided as 1/64 in for imperial and 0.01 mm
   for metric (D34); confirm the metric default is right for a maker.
9. **The accent's contrast** (found while building it, 2026-11-28). Ink on `#b5763c` measures
   3.9:1: enough for bold or large text (WCAG 3:1), short of the 4.5:1 small body text needs.
   The one filled button carries strong 13 px text. Recommendation: keep `#b5763c`, or lighten it
   to `#c98a4e` (5.0:1) if the button's label must pass as small text.
10. **The muted ink** (found the same way). `#6b7075` measures 4.1:1 on a chip (`#eae7df`), under
    4.5:1. The program uses `#62676c` (4.6:1 on a chip, 5.1:1 on the paper), a shade darker.
    Recommendation: adopt `#62676c` in S3.3.

## Where the program stands against this guide (2026-11-28)

Built in the first pass (`theme.rs`, `shell.rs`, `journey.rs`, `home.rs`; STATUS.md has the
evidence):

- The five colour roles and the three ladders, in every look (S3.3 to S3.9), held by
  `tools/style_lint.py`. The stage is flat `env`, not a sky; hover is never the accent.
- Icons in ink only (S3.10, *2026-12-02*): the Crew's coloured icons are drawn at runtime in the
  look's ink and surface, a material's or a tint's fill a faint wash of ink and the coloured part
  an icon is about a strong one, so an icon reads by shape and darkness; the SVGs are kept as
  drawn (`icons::ink_only`).
- Alerts are a mark and a word as well as brick red (S3.5): the Findings panel's rows.
- The cutting mat is graph paper, 10 mm and 50 mm lines (S3.12; the bench stage only).
- Guided and Direct, one switch in the application bar right of undo and redo, remembered
  (S4.2 to S4.6), also in command search.
- The Project rail: the eight stages in the maker's words, the program's word on hover, done,
  now and later told apart by shape (S2.2, S10.8).
- The step strip: one next action derived from the project's facts (`journey::next_step`, S5.3),
  its why line, the one filled accent button when the command exists, and "comes in P3" when it
  does not; "Hide steps" folds it to one line (S10.10).
- The left toolbox column is gone: the view commands are a view bar on the canvas, and the
  title block (name, what it is for, units, date) sits once at the canvas's bottom right (S3.16).
- Moving around the view is SolidCraft's and Fusion's (PM direction 2026-11-29): a view cube at
  the canvas's top right (faces, edges and corners, in our paper and ink), the Fusion mouse
  (right drag turns, middle drag moves), the wheel zooming toward the pointer, and every view
  asked for easing in rather than jumping. The camera is SolidCraft's; its compass and
  navigation bar are brand material and stay out.
- The opening screen has one filled button: "Start a project", or "Open it" when one is under way
  (S10.7). Its project rows show the eight stages.

- The first two tools are the strip's first two steps (S10.5): "Draw the outline" (a rectangle
  on the bench top, its width and depth filled in) and "Make it solid" (a height), each a task
  panel over the real SolidCraft commands and **one undo step** named after the step (S10.13).
- Answers stay editable in place (S10.4): the outline's width and depth and the height are named
  sizes; "Change a size" (search, or a done stage in the rail) changes any of them at once, one
  undo step.
- The outline can be drawn with the mouse: while its panel is open, a drag on the bench draws
  the rectangle, its corners snapped to the mat's 10 mm lines (a quarter inch in an imperial
  project), and fills in the width and depth; a dashed preview with its sizes shows the answer
  before Enter (S10.3). Right-drag turns the view and middle-drag moves it meanwhile.
- "Drill a hole" (command search: "put a hole for a screw"): a click on the part's top places
  it, each place measured from the left and the front edge the way you would mark it with a
  square and snapped to the grid; a dashed circle and the two marking lines with their
  distances show it first; it goes right through, one undo step, its diameter a named size.
- "Round over" (command search: "rounded", "soften the edges"): the top edges, the corners or
  every edge of the part, and how round; the chosen edges are drawn heavy before the bit goes
  in; one undo step, its radius a named size; a radius too big for the part is refused with
  the kernel's largest that fits.
- "Circle" (command search: "a round coaster", "disc"): a round outline dragged from its middle
  outward or typed as a diameter, snapped and previewed like the rectangle; "Make it solid"
  pulls it up the same way; its diameter a named size.

Not built yet, in the order the journey needs them:

1. **More of the modelling tools**: *built as of 2026-12-02*. Drawing on a part's sides ("Draw
   on" offers its top, front, right side, back and left side), and a shape's sides as named
   sizes ("side1", "side2", …, held level and upright where they nearly are, the rest settled
   by SolidCraft's auto-constrain). (Shapes from points, holes that stop short, holes sized for a screw, picking single
   edges to round, and drawing on a part's top to add onto it or cut a pocket are done. So is
   "Bevel", 2026-12-02: the same edges as Round over taken off at 45 degrees, how far back from
   the edge a named size.) Each one is opened by a step or by command search, never only from a menu.
   (The mat is ruled in the project's units now: every quarter inch and bolder every inch in an
   inch project, where a drag snaps.)
2. **The Quest moved over the canvas** (S10.1, S10.2, S10.4, S10.6): today it is still a separate
   screen of nine questions; it should become the task panel and the strip, each question asked
   at its moment with a default that Enter accepts. *Asked at their moment so far*: what it is
   for (the first task panel), where it goes (a task panel; the space drawn round the part and
   the fit said at once), the budget, how many to make and the saw it is cut with (Stock & Cut,
   where the cost and the cuts show the answer at once; the saw's kerf lays the cuts out again).
   Still on the old screen: the other tools, materials, the date, inspiration and what goes in
   the box. *These wait on where their answers show (S10.3), 2026-12-02*: the date on the Plan
   (P5), inspiration on a mood board, what goes in the box with packaging (P7, doc 05); the
   materials are asked per part ("What it's made of") and kept in My workshop (D37).
3. Skipping a step recorded in the project log (S5.4, S10.11) and undo covering answers (S10.13).
   *Skipping is built (2026-12-01)*: "Skip this step" on the strip, a line in `log/steps.jsonl`,
   the rail's dash, and the cost said once. Undo already covers the modelling and material
   answers; *since 2026-12-02 the "what it is for" answer and a skip are undo steps too*, taken
   back and put back in turn with the engine's own (an undone skip is an "unskipped" line in the
   log, which is only ever added to).
4. The browser tree, the timeline, ribbon groups under the tabs, the marking menu and the
   Fusion shortcuts (S2.1, S6.3, S6.4). *The shortcuts for the tools that exist are built
   (2026-12-02)*: R, C, L, D, E, H, F, F6 and S. *So are the Design tab's ribbon* (Sketch,
   Create, Modify and Choose, each tool its command's icon) *and the timeline* (the features in
   order along the canvas's foot; a click changes their sizes) *and the marking menu* (a
   right-click: a part's set or empty space's, eight at most) *and the browser* (what it is
   for, where it goes, parts shown or hidden, drawings, sizes) *and an edge's and a corner's
   marking menus* (the four sets S6.3 names; on an edge or a corner the menu says what it found,
   shows it, and offers to round it) *and rolling the timeline back* (the marker after the steps
   that are built, dragged back or on; a step's right-click; "Play to the end"; each move one undo
   step). Item 4 is built. *Since 2026-12-03 each ribbon group's name opens its menu*, as
   Fusion's do (each tool with its icon, name and key), and the Join group's sorts the joints
   by what My workshop's tools make (doc 21).
5. Hatching for materials and drawn dimensions (S3.13, S3.14); Sancho's portrait in the strip
   (S8.1); graph paper on the floor stage (*built 2026-12-02*: 100 mm squares, bolder every
   500 mm, or 3 in and a foot; SolidCraft's grid is gone). *Drawn dimensions
   are built for the tools' previews (2026-12-02)*: extension lines, arrowheads and a mono number
   on the line (`drafting.rs`), and leaders for a hole's and a round-over's size; and the
   finished part's overall sizes, from the view bar's Sizes button. *Hatching is built for the flat drawings (2026-12-02)*: the material
   swatches, a stock line's picture and every part in Stock & Cut's cut drawings carry their
   kind's hatch (`hatch.rs`: grain along a board, ply cross-hatched, MDF and cardboard dotted,
   metal at 45 degrees); the model in the 3D view still shows the kind's colour only.
