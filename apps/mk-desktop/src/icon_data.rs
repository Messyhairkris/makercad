//! The icon SVGs the app ships, by id. Written by `tools/icons_land.py` when a reviewed Crew
//! icon set lands in `assets/icons/`; edit that folder and run the tool, not this file.

/// (id, SVG document).
pub const SVGS: &[(&str, &str)] = &[
    ("app.budget", include_str!("../assets/icons/app.budget.svg")),
    ("app.close", include_str!("../assets/icons/app.close.svg")),
    ("app.due", include_str!("../assets/icons/app.due.svg")),
    (
        "app.findings",
        include_str!("../assets/icons/app.findings.svg"),
    ),
    ("app.fits", include_str!("../assets/icons/app.fits.svg")),
    ("app.help", include_str!("../assets/icons/app.help.svg")),
    ("app.home", include_str!("../assets/icons/app.home.svg")),
    ("app.intent", include_str!("../assets/icons/app.intent.svg")),
    (
        "app.journal",
        include_str!("../assets/icons/app.journal.svg"),
    ),
    ("app.look", include_str!("../assets/icons/app.look.svg")),
    (
        "app.materials",
        include_str!("../assets/icons/app.materials.svg"),
    ),
    ("app.new", include_str!("../assets/icons/app.new.svg")),
    ("app.open", include_str!("../assets/icons/app.open.svg")),
    ("app.parts", include_str!("../assets/icons/app.parts.svg")),
    ("app.redo", include_str!("../assets/icons/app.redo.svg")),
    ("app.sancho", include_str!("../assets/icons/app.sancho.svg")),
    ("app.save", include_str!("../assets/icons/app.save.svg")),
    ("app.search", include_str!("../assets/icons/app.search.svg")),
    (
        "app.settings",
        include_str!("../assets/icons/app.settings.svg"),
    ),
    (
        "app.toolbox",
        include_str!("../assets/icons/app.toolbox.svg"),
    ),
    ("app.undo", include_str!("../assets/icons/app.undo.svg")),
    ("app.units", include_str!("../assets/icons/app.units.svg")),
    (
        "app.workshop",
        include_str!("../assets/icons/app.workshop.svg"),
    ),
    ("env.add", include_str!("../assets/icons/env.add.svg")),
    ("env.build", include_str!("../assets/icons/env.build.svg")),
    ("env.cnc", include_str!("../assets/icons/env.cnc.svg")),
    ("env.design", include_str!("../assets/icons/env.design.svg")),
    (
        "env.drawings",
        include_str!("../assets/icons/env.drawings.svg"),
    ),
    ("env.fold", include_str!("../assets/icons/env.fold.svg")),
    ("env.laser", include_str!("../assets/icons/env.laser.svg")),
    ("env.motion", include_str!("../assets/icons/env.motion.svg")),
    ("env.plan", include_str!("../assets/icons/env.plan.svg")),
    ("env.print", include_str!("../assets/icons/env.print.svg")),
    (
        "env.projector",
        include_str!("../assets/icons/env.projector.svg"),
    ),
    (
        "env.publish",
        include_str!("../assets/icons/env.publish.svg"),
    ),
    ("env.quick", include_str!("../assets/icons/env.quick.svg")),
    ("env.render", include_str!("../assets/icons/env.render.svg")),
    ("env.soft", include_str!("../assets/icons/env.soft.svg")),
    ("env.space", include_str!("../assets/icons/env.space.svg")),
    ("env.stock", include_str!("../assets/icons/env.stock.svg")),
    ("join.cam", include_str!("../assets/icons/join.cam.svg")),
    (
        "join.pocket",
        include_str!("../assets/icons/join.pocket.svg"),
    ),
    ("join.screw", include_str!("../assets/icons/join.screw.svg")),
    ("make.bevel", include_str!("../assets/icons/make.bevel.svg")),
    ("make.box", include_str!("../assets/icons/make.box.svg")),
    ("make.cut", include_str!("../assets/icons/make.cut.svg")),
    (
        "make.extrude",
        include_str!("../assets/icons/make.extrude.svg"),
    ),
    ("make.hole", include_str!("../assets/icons/make.hole.svg")),
    (
        "make.hollow",
        include_str!("../assets/icons/make.hollow.svg"),
    ),
    ("make.join", include_str!("../assets/icons/make.join.svg")),
    ("make.move", include_str!("../assets/icons/make.move.svg")),
    (
        "make.repeat",
        include_str!("../assets/icons/make.repeat.svg"),
    ),
    (
        "make.revolve",
        include_str!("../assets/icons/make.revolve.svg"),
    ),
    ("make.round", include_str!("../assets/icons/make.round.svg")),
    ("make.split", include_str!("../assets/icons/make.split.svg")),
    ("sketch.arc", include_str!("../assets/icons/sketch.arc.svg")),
    (
        "sketch.circle",
        include_str!("../assets/icons/sketch.circle.svg"),
    ),
    (
        "sketch.dimension",
        include_str!("../assets/icons/sketch.dimension.svg"),
    ),
    (
        "sketch.finish",
        include_str!("../assets/icons/sketch.finish.svg"),
    ),
    (
        "sketch.line",
        include_str!("../assets/icons/sketch.line.svg"),
    ),
    (
        "sketch.lock",
        include_str!("../assets/icons/sketch.lock.svg"),
    ),
    (
        "sketch.mirror",
        include_str!("../assets/icons/sketch.mirror.svg"),
    ),
    ("sketch.new", include_str!("../assets/icons/sketch.new.svg")),
    (
        "sketch.rect",
        include_str!("../assets/icons/sketch.rect.svg"),
    ),
    (
        "sketch.trim",
        include_str!("../assets/icons/sketch.trim.svg"),
    ),
    (
        "stock.assign",
        include_str!("../assets/icons/stock.assign.svg"),
    ),
    (
        "stock.board",
        include_str!("../assets/icons/stock.board.svg"),
    ),
    ("stock.kerf", include_str!("../assets/icons/stock.kerf.svg")),
    (
        "stock.layout",
        include_str!("../assets/icons/stock.layout.svg"),
    ),
    (
        "stock.meter",
        include_str!("../assets/icons/stock.meter.svg"),
    ),
    (
        "stock.offcut",
        include_str!("../assets/icons/stock.offcut.svg"),
    ),
    (
        "stock.sheet",
        include_str!("../assets/icons/stock.sheet.svg"),
    ),
    (
        "stock.shopping",
        include_str!("../assets/icons/stock.shopping.svg"),
    ),
    ("view.fit", include_str!("../assets/icons/view.fit.svg")),
    ("view.front", include_str!("../assets/icons/view.front.svg")),
    ("view.iso", include_str!("../assets/icons/view.iso.svg")),
    (
        "view.measure",
        include_str!("../assets/icons/view.measure.svg"),
    ),
    ("view.orbit", include_str!("../assets/icons/view.orbit.svg")),
    ("view.pan", include_str!("../assets/icons/view.pan.svg")),
    ("view.right", include_str!("../assets/icons/view.right.svg")),
    (
        "view.section",
        include_str!("../assets/icons/view.section.svg"),
    ),
    ("view.top", include_str!("../assets/icons/view.top.svg")),
    ("view.zoom", include_str!("../assets/icons/view.zoom.svg")),
];
