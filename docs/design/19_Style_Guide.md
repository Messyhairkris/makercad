# 19 - The UI and interaction style guide

**Canonical rule set.** The illustrated version, with the reference screenshots and the
annotated figures, is the chat artifact
`runs/crew/pa/chats/ses_e2eeb572cffe1dXl1dwoPYkJy0/ui-guide/MakerCAD-UI-direction.html`
(kept out of this repository because the references in it are third-party images).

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

**S3.1 The boundary is the canvas edge.** Chrome (bars, panels, ribbons, buttons, the
timeline, labels, icons) may look drawn by hand. Geometry (edges, faces, dimensions, the
grid, the model) is **exact**: crisp, anti-aliased, never wobbled, never stylised. If a
person cannot trust an edge to be where it is drawn, the program is broken.

**S3.2** "Drawn" means, concretely, and only this: a paper-toned surface; a 1 px ink line
that is allowed a 0.5 px asymmetry at corners; a slight blue-grey tint in the shadows
instead of black; labels in a humanist sans; no gloss, no bevel, no gradient, no 3D chrome.
It does **not** mean: sketches of tools, hand lettering, torn paper, tape, doodles, or any
decoration that costs a redraw.

**S3.3 Five colour roles, and no sixth.** A colour belongs to exactly one role:

| Role | Job | Rule |
|---|---|---|
| `env` | the stage: floor, wall, background | the quietest colour in the window |
| `surface` | panels, bars, the paper | never used for text |
| `ink` | text and icons | one ink, one muted ink |
| `material` | the model's own colour | never used for chrome |
| `accent` | selection and the one next action | the only saturated colour on a screen |
| `alert` | warning, danger, refusal | semantic only; never themed, never pastelised |

**S3.4** `accent` is used for selection and for **one** next action at a time. If two things
on a screen are accented, one of them is wrong.

**S3.5** `alert` is never used for emphasis, never for "new", never for "look here". It means
something can be lost or hurt.

**S3.6** **Line ladder: three weights.** 1 px (dividers, hairlines), 2 px (a surface border,
a focused control), 3 px (the selection outline). Nothing else.

**S3.7** **Radius ladder: three values.** 4 px (chips, small controls), 10 px (panels,
buttons), 16 px (the one card shape). Nothing else.

**S3.8** **Type ladder: four sizes.** 11 (labels, secondary), 13 (body), 16 (a panel
heading), 22 (a screen heading). Two weights only: regular and strong. No italics for
emphasis (use weight), no letter-spaced capitals except a 11 px section label.

**S3.9** **Elevation: one level.** One shadow value, used only for the task panel and the
notice. Nothing else floats.

**S3.10** **Icons:** 24 px grid, 1.5 px stroke, one idea each, no text inside, no colour
except `ink`; a selected or disabled icon changes its opacity, never its hue.

**S3.11** **Motion: none that carries meaning.** No animation is the only way to know
something happened. A transition is at most 120 ms and may be switched off entirely.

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

## The checklist before a UI commit

Answer all eleven. A "no" is a change, not a note.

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
