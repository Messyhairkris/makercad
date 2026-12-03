# 21 Joinery v1

Doc 14 P3 names joinery v1: butt, dado, rabbet, pocket screw, dowel and cam lock. Doc 06 §6.2 says
each joint is a timeline feature between parts that knows the tool capabilities it needs, so the
joint menu sorts by "you can do this"; doc 10 says each joint gives a build step ("cut a dado 6 mm
deep for the bottom panel"). PM direction 2026-12-02: joinery v1 is next, finishing P3.

This document is the plan, written so any part of it can be picked up (by Claude, or by Gordon and
the Crew as a bounded module): what each joint is, how it is made from SolidCraft's own commands,
its starting values, what it needs, and how the cut list and the build follow.

## 21.1 What a joint is in MakerCAD

- A joint is made between **two parts that touch**: the part that is **let in** or fastened (a
  shelf, a rail) and the part it **goes into** (a side, a leg). The person picks the two (on the
  view, or by name); MakerCAD finds where they touch from their boxes and names the joint from that.
- It is **one undo step** named after the joint ("Dado"), its sizes are **named sizes** ("dado",
  "dado2") that "Change a size" changes in place, and it shows on the timeline.
- It asks only what it cannot work out, each with a default (doc 19 S10.4, S10.6), and shows the
  joint before Enter (S10.3).
- It changes the parts' real sizes where it should (a shelf let into a dado is longer by the dado's
  depth), so **the cut list follows with no extra work**: Stock & Cut measures the parts.
- Parts that do not touch are refused with what to do ("Move the shelf against the side first").

## 21.2 The joints, how each is made, and what it needs

Starting values are the usual ones (not sourced to a standard; the hardware's own sheet wins), in
the project's system (D34), and every one can be changed.

| Joint | Made from SolidCraft's commands | Starting values | Needs (doc 04 capabilities) |
|---|---|---|---|
| **Dado** (a groove across the middle of a part, a shelf in it) | `solid.press_pull` the let-in part's end face into the other part by the depth, then `solid.combine` cut the other part with it, keeping it: the groove is exactly the part's size | depth one third of the part it goes into (rounded to the grid) | a router, a table saw with a dado stack, or a saw and chisel (`cut.groove`) |
| **Rabbet** (the same at a part's edge, open on one side) | the same two commands; it is a rabbet because the let-in part meets the other at its edge | depth half the part it goes into | as a dado |
| **Butt** (end against face, fastened) | no change to the parts; the fasteners are holes (`solid.hole`: clearance through the outer part, countersunk, pilot into the end of the other) | screws 4 mm (#8), 2.5 times the outer part long, 25 mm (1 in) from each edge and about every 125 mm (5 in) between, as dowels | a drill (`drill.hole`), a screwdriver (`join.screw`) |
| **Dowel** | `solid.cylinder` with `operation: cut` into both parts, centred on where they touch | diameter half the thinner part (8 mm in 18 mm stock, 3/8 in in 3/4 in), 30 mm (1 1/4 in) long, 2 for a joint under 150 mm wide, then one each 100 to 150 mm | a drill and a dowel jig (`join.dowel`) |
| **Pocket screw** | a pocket: the stepped bit's two cuts (9.5 mm / 3/8 in pocket, 3.5 mm / 9/64 in pilot) as `solid.cylinder` cuts along a direction 15 degrees from the face of the part with the pocket (not `solid.hole`: see §21.5 step 3) | 2 pockets, 150 mm (6 in) apart at most, screw length from the stock (32 mm / 1 1/4 in for 18 to 19 mm) | a pocket-hole jig (`drill.pocket`) |
| **Cam lock** (knock-down, doc 13) | the cam's housing `solid.hole` in the face of one part (15 mm, 13 mm deep, 34 mm from its edge) and the bolt's hole `solid.hole` in the end of the other (8 mm) | as the usual 15 mm cam and its bolt | a drill with a 15 mm Forstner bit |

The joint menu lists all six and sorts the ones the workshop's tools can make first, saying why
("With your router"), as doc 06 asks; one the tools cannot make stays listed, last, with what it needs.

*Correction, 2026-12-02*: the taxonomy (generated from the ATLAS contract) has no `cut.groove`.
A groove is made with `shape.route` (a router, a router table, a CNC router) or with
`cut.straight` and `shape.plane` together (a saw and chisels). `tools::joint_ways` holds what
each joint takes, by the taxonomy's own capabilities. Adding a groove capability is a contract
change, so it is Kris's (and Gordon's) to make, not the app's.

## 21.3 Finding where two parts touch

From each part's box (`document.inspect`, measured): two boxes touch when, along one axis, one
box's face lies on the other's (within 0.01 mm) and they overlap across the other two axes. The
touching face of the let-in part is where its end is pushed from. A **dado** is when that face lands
inside the other part's face; a **rabbet** is when it reaches the other part's edge across its thin
side. Parts drawn already overlapping are refused for now ("These two parts overlap: make the joint
from parts that touch"), as are parts that are not boxes on that face.

## 21.4 The cut list and the build

- **Stock & Cut** needs nothing new for a dado or a rabbet: the let-in part is longer by the depth,
  and its box says so. Dowels, screws and cam locks are hardware: they go on the shopping list as
  their own lines (a later step: hardware in the workshop, doc 20).
  *Built 2026-12-02*: a feature carries no words but its name, so each joint names the step that
  holds each piece of hardware with what it is and its size in brackets, in the project's system
  ("Dowel (8 × 30 mm)", "Wood screw (#8 × 1 3/4")", "Pocket screw (32 mm)", "Cam lock (15 mm)";
  then "… 2", "… 3"), and its other steps plainly ("Dowel hole", "Pilot hole", "Cam bolt way").
  `Design::hardware` counts the built, switched-on steps with those names, so the design itself
  says what to buy, saved with it, and a joint undone, rolled back or switched off takes its
  pieces with it. Stock & Cut's "To buy" lists them under "For the joints", times how many are
  made ("6 dowels, 8 × 30 mm"). The timeline shows the same names. Not yet: the hardware kept in
  My workshop (a box of screws is stock too, doc 20), so the list does not yet take away what is
  on the shelf.
- **The build** (P5, doc 10): each joint gives a step from its maker words ("Cut a dado 6 mm deep
  across the side for the shelf"), after the parts are cut and before they are assembled; the step
  says which tool, from the workshop's.
  *Built 2026-12-02, ahead of the Build environment*: each joint, when it is made, writes its
  instructions in the project's system (`design::joint_words`), every distance from a side a
  rule can be put to (a part's front, bottom or left end): "Cut a dado in Side for Shelf: 18 mm
  wide, 6 mm deep and 300 mm long. Its near edge is 200 mm from Side's bottom. It runs right
  across Side. Shelf is 6 mm longer to sit in it: 406 mm from end to end."; dowels and screws
  say where to mark on each part, the bit, the depth into each; pocket screws the jig setting;
  cam locks the housing, the bolt's way and the bolt's hole. They are kept with the design by
  the name of the joint's first step (`Design::joint_notes`, `Design::joints`), so a joint
  undone or rolled back drops out, saved in the project as `project/joints.json`, shown in
  Stock & Cut under "How it goes together" and printed on the cut list after "To buy". The
  Build environment (P5) is to take them as its steps, with the tool from the workshop's.
- **Sancho and the Findings** (later): a dado deeper than half the part, a dowel thicker than half,
  a screw too long for the stock, are facts on the panel and the Findings, never Sancho's speech
  (D32).

## 21.5 Order of building

1. **Dado and rabbet** (one command, "Dado or rabbet", its button "Let it in", named by where the parts meet). *Built 2026-12-02* (STATUS.md, `docs/screens/2026-12-02-dado.png`): picked by name for now, not yet by clicking the parts.
2. **Dowels** (holes across the joint in both parts). *Built 2026-12-02* (STATUS.md,
   `docs/screens/2026-12-02-dowels.png`): "Dowels" in the Join group of the ribbon, its button "Add
   the dowels". It opens on the same pair "Dado or rabbet" would, starting with the thickest
   standard dowel no more than half the let-in part's thickness (6, 8, 10 or 12 mm; 1/4, 5/16, 3/8
   or 1/2 in) and 30 mm (1 1/4 in) long; a dowel as thick as that part is refused. Places along the
   joint: 25 mm in from each end (a quarter of a short joint), one about every 125 mm between, two
   at least. Each dowel goes into the outer part min(half its length, two thirds of that part's
   thickness), the rest into the let-in part, so a 30 mm dowel in an 18 mm side goes 12 mm into the
   side and 18 mm into the shelf's end. One undo step, "Dowels", the diameter a named size
   (`dowel`) that "Change a size" changes in place; the holes are `solid.cylinder` cuts. Not yet: the dowels as hardware lines on the shopping list (§21.4).
3. **Butt with screws** and **pocket screws** (holes; the pocket's angle). *Butt with screws built
   2026-12-02* (STATUS.md, `docs/screens/2026-12-02-screws.png`): "Screws" in the Join group, its
   button "Screw it together", on the same two parts, at the same places as dowels. It starts with
   a 4 mm (#8) wood screw through a part 12 mm thick or more (3.5 mm or #6 through a thinner
   one), as long as the longest standard length no more than two and a half times that part's
   thickness (45 mm through 18 mm, 1 3/4 in through 3/4 in); the screw is picked from the
   household sizes of the project's system (3.5, 4, 4.5, 5 mm; #6, #8, #10). Each screw is a hole
   it passes through freely, right through the outer part from its far face and countersunk for
   the head (90 degrees metric, 82 inch), and a pilot it bites into, as deep into the let-in
   part's end as the screw goes, all `solid.hole`. The usual clearance, pilot and head sizes are
   in `design::WOOD_SCREWS` (not sourced to a standard; the box's own sheet wins). A screw no
   longer than the outer part is thick, or long enough to come out of the far end, is refused. One
   undo step, "Screws", the length a named size (`screw`) the pilots follow. *Pocket screws built
   2026-12-02* (`docs/screens/2026-12-02-pockets.png`): "Pocket screws" in the Join group, its
   button "Drill the pockets". The pockets go in the let-in part's lower face across its thin
   side (a shelf's underside), at the joint's places, 15 degrees from the face, each coming out
   at the middle of the part's end; the stepped bit is 9.5 mm (3/8 in) with a 3.5 mm (9/64 in)
   pilot (`design::POCKET_*`). The screw starts from a jig's chart by the pocketed part's
   thickness: 25 mm (1 in) under 14 mm, 32 mm (1 1/4 in) to 20 mm, 38 mm (1 1/2 in) to 26 mm,
   63 mm (2 1/2 in) thicker. It goes on into the other part just over half its length, stopping
   3 mm short of that part's far face; the pocket's floor, where the head sits, follows from
   that. Refused, in the project's units (`design::NoPocket`): a part under 12 mm thick, a screw
   too long for the part (its head would sit outside the pocket), or one that would hardly go
   into the other part. Nothing is drilled in the other part. One undo step, "Pocket screws".
   **Made with `solid.cylinder`, not `solid.hole`**: SolidCraft starts a hole's tool only a
   little way behind its mouth (1% of the model's size, `hole_reach` in the engine's
   `doc/src/eval.rs`), which at 15 degrees leaves a lip at the back of the pocket that a real bit
   cuts. Measured: with `solid.hole` the 18 mm shelf lost 145.7 mm³ more per pocket than a hole
   starting at its mouth would, and 121 mm³ less than a bit coming in from outside takes (the
   wedge behind the mouth is 2/3·r³·cot 15° = 266.6 mm³; a 5 mm run-on takes 145.7 of it). With a cylinder started
   far enough back to clear the face, the wedge past the mouth below the face equals the wedge
   behind it, and each pocket takes exactly π·4.75²·(the pocket's depth) plus the pilot, to
   1 mm³. Worth raising with SolidCraft: a hole's run-on could follow its angle to the face.
4. **Cam lock**. *Built 2026-12-02* (STATUS.md, `docs/screens/2026-12-02-cams.png`): "Cam locks"
   in the Join group, its button "Fit the cam locks", on the same two parts, at the joint's
   places. Each is three square holes (`solid.hole`): the cam's 15 mm housing up into the let-in
   part's lower face, half its thickness and 4.5 mm more deep (13.5 mm in 18 mm), its middle 34 mm
   from the part's end to start with (24 mm is the other usual one); the bolt's 8 mm way from the
   part's end, at the middle of its thickness, to the cam's middle; and the 5 mm hole the bolt
   screws into, 11 mm into the other part's face (3 mm short of its far face if thinner). The
   sizes are `design::CAM_*`, metric in any project because the hardware is. Refused in the
   project's units (`design::NoCam`): a part outside 15 to 22 mm thick, a cam that would break
   out of the end or sit past the far end, another part under 8 mm. One undo step, "Cam locks".
   Measured to 1 mm³, the way's run into the housing worked out across its width.
5. The joint menu sorted by the workshop's tools; the joints on the cut list and the shopping list;
   maker words on the timeline. *Picking the two parts by clicking them built 2026-12-02*
   (`docs/screens/2026-12-02-pick-parts.png`): with any joint's panel open, a click on a part (the
   engine's exact pick, `Design::body_at`) fills the chooser whose turn it is, the part let in and
   then the part it goes into, and the panel says which the next click sets; the lists still
   work. *What the workshop makes each joint with built 2026-12-02*: each joint's panel says, by
   the taxonomy's capabilities and the maker's own names for the tools, "With your router.",
   "With your hand saw and chisels." (no router), or "Needs a dowel jig: not in My workshop
   yet."; nothing when the workshop lists no tools (`tools::joint_tools`). *The joint menu built
   2026-12-03* (`docs/screens/2026-12-03-joint-menu.png`): each ribbon group's name opens its
   menu, as Fusion's do (each tool with its icon, name and key); the Join group's lists the
   five joint commands with the ones My workshop's tools make first, each saying with which,
   and the rest after in the group's order, each saying what it still needs
   (`tools::joint_menu`, read from My workshop only while the menu is open). The ribbon's
   buttons keep their places, so nothing moves under the hand. *Maker words on the timeline
   built 2026-12-03*: a joint's holes say what each is ("a hole for a dowel", "a pocket for a
   screw", "a cam's housing") with the joint's own icon, known by the names the joint gives its
   steps (`design::JOINT_STEPS`), and a dado's or rabbet's cut says "cut where another part goes
   in". Still to come: the instructions as the Build environment's steps (P5).

**For the Crew**: the starting values in §21.2 as one table-driven function (two parts' sizes and a
joint kind in; the joint's sizes and each part's change out, in the project's system), with hidden
tests from the table, is a bounded module (see HANDOFF.md).
