//! The same trusted System VM and binding editor stay available during play.
//! Only a launcher handoff brings a profile. Explicit CLI runs remain isolated.
use super::{Bindings, Controls, Guide, Launcher, Library};
use crate::{Failure, Result, launcher::progress::Progress, local::Seats, video::Player};
use ax_core::{
    cartridge::{
        Artwork,
        budget::{Budgets, Reservation},
    },
    game::{MatchResult, OutcomeKind},
    host::HostVm,
};
use ax_graphics::canvas::Quad;
use mlua::{Function, Table};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};
use winit::{
    event::{MouseButton, WindowEvent},
    keyboard::{KeyCode, PhysicalKey},
};

// Players are still pressing buttons when a match ends. Ignore them briefly.
const RESULTS_LOCK: Duration = Duration::from_millis(500);

/// How the player left the results screen or the pause menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Stay,
    Rematch,
    Launcher,
    Quit,
}

struct Score {
    name: String,
    value: String,
    won: bool,
}

/// One result, in seat or team order. AX never says that a higher score wins,
/// so only winners and ranks name a winner here.
struct Results {
    title: String,
    scores: Vec<Score>,
    opened: Instant,
}

impl Results {
    fn new(result: &MatchResult) -> Self {
        let outcome = &result.outcome;
        let name = |id: u8| {
            if outcome.teams {
                format!("Team {id}")
            } else {
                format!("P{id}")
            }
        };
        let first: Vec<u8> = match outcome.kind {
            OutcomeKind::Winners => outcome.values.keys().copied().collect(),
            OutcomeKind::Ranks => {
                let best = outcome.values.values().min();
                let ids = outcome
                    .values
                    .iter()
                    .filter(|(_, rank)| Some(*rank) == best);
                ids.map(|(&id, _)| id).collect()
            }
            OutcomeKind::Draw | OutcomeKind::Scores => vec![],
        };
        let title = match (outcome.kind, first.as_slice()) {
            (OutcomeKind::Draw, _) => "Draw".into(),
            (_, []) => "Match over".into(),
            (_, &[id]) => format!("{} wins", name(id)),
            (_, &[a, b]) => format!("{} and {} win", name(a), name(b)),
            (_, ids) => format!("{} winners", ids.len()),
        };
        let listed = match outcome.kind {
            OutcomeKind::Scores | OutcomeKind::Ranks => true,
            // The title already names one or two winners.
            OutcomeKind::Winners => first.len() > 2,
            OutcomeKind::Draw => false,
        };
        let scores = outcome.values.iter().filter(|_| listed);
        let scores = scores
            .map(|(&id, &value)| Score {
                name: name(id),
                value: match outcome.kind {
                    OutcomeKind::Scores => value.to_string(),
                    OutcomeKind::Ranks => format!("#{value}"),
                    _ => String::new(),
                },
                won: first.contains(&id),
            })
            .collect();
        Self {
            title,
            scores,
            opened: Instant::now(),
        }
    }

    fn view(&self, lua: &mlua::Lua) -> mlua::Result<Table> {
        let data = lua.create_table()?;
        data.set("title", self.title.as_str())?;
        let scores = lua.create_table()?;
        for score in &self.scores {
            let row = lua.create_table()?;
            row.set("name", score.name.as_str())?;
            row.set("value", score.value.as_str())?;
            row.set("won", score.won)?;
            scores.push(row)?;
        }
        data.set("scores", scores)?;
        Ok(data)
    }
}

pub(crate) struct Playing {
    // Any connected controller can use a menu, whoever it plays as.
    pads: [crate::local::ButtonCapture; ax_core::input::GAMEPADS],
    results: Option<Results>,
    // A game can keep playing after its first result. Offer the screen once.
    offered: bool,
    choice: Option<Choice>,
    // Quitting closes the Console, because this game was opened with it.
    exits: bool,
    quit: Rc<Cell<bool>>,
    warning: Option<crate::launcher::progress::Warning>,
    vm: Rc<HostVm>,
    handler: Function,
    bindings: Bindings,
    library: Option<Library>,
    digest: [u8; 32],
    players: Vec<u8>,
    online: bool,
    sound: Option<crate::audio::Playback>,
    device: Option<&'static str>,
    shared: bool,
    pointer: [f64; 2],
    message: &'static str,
}

impl Launcher<'_> {
    pub(crate) fn local_player(&self) -> Player<'_> {
        let progress = self.preset.as_ref().and(self.progress.as_ref());
        self.player(self.local_controls(), self.digest, false, progress)
    }

    pub(in crate::launcher) fn peer_player<'a>(
        &self,
        controls: Controls<'a>,
        round: &crate::direct::Round<'_>,
        progress: Option<&Progress>,
    ) -> Player<'a> {
        // A recording has a cartridge identity but no live binding editor.
        if round.live_layout().is_none() {
            Player::new(controls, &self.video, *round.digest())
        } else {
            self.player(controls, *round.digest(), true, progress)
        }
    }

    fn player<'a>(
        &self,
        controls: Controls<'a>,
        digest: [u8; 32],
        online: bool,
        progress: Option<&Progress>,
    ) -> Player<'a> {
        let mut player = Player::new(controls, &self.video, digest);
        player.progress = progress.and_then(Progress::sink);
        player.live.menu = Some(Box::new(Playing {
            pads: Default::default(),
            results: None,
            offered: false,
            choice: None,
            exits: !online
                && self.startup.is_some()
                && self.startup.as_ref() == self.selected.as_ref().map(|game| &game.path),
            quit: self.quit.clone(),
            warning: progress.map(|p| p.warning.clone()),
            vm: self.vm.clone(),
            handler: self.handler.clone(),
            bindings: Bindings {
                profile: player.controls.profile.clone(),
                guide: None,
            },
            digest,
            library: self.library.clone(),
            online,
            players: vec![],
            shared: false,
            sound: None,
            device: None,
            pointer: [-1.; 2],
            message: "",
        }));
        player
    }
}

impl Playing {
    pub fn active(&self) -> bool {
        self.bindings.guide.is_some()
    }

    pub fn attach_audio(&mut self, sound: crate::audio::Playback) {
        let levels = self
            .library
            .as_ref()
            .and_then(Library::audio)
            .unwrap_or_default();
        sound.set_levels(levels);
        self.device = Some(sound.status());
        self.sound = Some(sound);
    }

    pub fn open<Id: Copy + Eq>(
        &mut self,
        seats: &Seats<Id>,
        slots: Option<&[u8]>,
        art: &Artwork,
    ) -> Result<()> {
        self.players = seats.players(slots);
        self.shared = seats.shared_mouse();
        self.pointer = [-1.; 2];
        self.pads = Default::default();
        self.message = "";
        self.bindings.guide = Some(Guide {
            library: self.library.clone(),
            digest: self.digest,
            pads: Some(seats.assigned_pads()),
            layout: crate::local::Layout::with_profile(
                seats.schema(),
                self.players.len(),
                &self.bindings.profile,
            ),
            seat: 0,
            listening: None,
            conflict: None,
            help: (0, 0),
        });
        self.dispatch("open", [-1.; 2], art)?;
        Ok(())
    }

    /// Whether a local match waits for this menu. Its results screen does not
    /// stop the game's own ending.
    pub fn pauses(&self) -> bool {
        self.active() && !self.online && self.results.is_none()
    }

    /// The player closed the window. Close the Console too if it opened this game.
    pub fn close_window(&self) {
        self.quit.set(self.exits);
    }

    /// Whether this play has not shown its result yet.
    pub fn awaits_result(&self) -> bool {
        !self.offered && !self.active()
    }

    pub fn open_results<Id: Copy + Eq>(
        &mut self,
        seats: &Seats<Id>,
        slots: Option<&[u8]>,
        art: &Artwork,
        result: &MatchResult,
    ) -> Result<()> {
        self.offered = true;
        self.results = Some(Results::new(result));
        self.open(seats, slots, art)
    }

    /// The choice that closed this menu, once.
    pub fn take_choice(&mut self) -> Option<Choice> {
        self.choice.take()
    }

    fn choose(&mut self, choice: Choice) {
        self.quit.set(choice == Choice::Quit && self.exits);
        self.choice = Some(choice);
        self.results = None;
        self.bindings.guide = None;
    }

    fn dispatch(
        &self,
        event: &str,
        [x, y]: [f64; 2],
        art: &Artwork,
    ) -> Result<(Option<Table>, Option<Table>)> {
        self.vm
            .run(|lua| {
                let p = lua.create_table()?;
                self.bindings.view(lua, &p, Some(art))?;
                p.set("players", self.players.as_slice())?;
                p.set("message", self.message)?;
                p.set(
                    "warning",
                    self.warning.as_ref().and_then(|w| w.get().copied()),
                )?;
                p.set("online", self.online)?;
                p.set("exits", self.exits)?;
                if let Some(results) = &self.results {
                    p.set("results", results.view(lua)?)?;
                }
                if let Some(sound) = &self.sound
                    && let Some(levels) = sound.levels()
                {
                    let audio = lua.create_table()?;
                    audio.set("music", levels.music)?;
                    audio.set("sfx", levels.sfx)?;
                    audio.set("musicMuted", levels.music_muted)?;
                    audio.set("sfxMuted", levels.sfx_muted)?;
                    audio.set("muted", sound.muted())?;
                    audio.set("device", sound.status())?;
                    p.set("sound", audio)?;
                }
                p.set("x", x)?;
                p.set("y", y)?;
                let layout = &self.bindings.guide.as_ref().unwrap().layout;
                let data: Table = p.get("bindings")?;
                for (name, key) in [
                    ("f1", KeyCode::F1),
                    ("f3", KeyCode::F3),
                    ("f4", KeyCode::F4),
                ] {
                    data.set(name, layout.keyboard(key).is_some())?;
                }
                if layout.transfer {
                    data.set("transfer", true)?;
                    data.set("handoff", self.shared)?;
                    data.set("mouse", self.players[usize::from(!self.shared)])?;
                }
                self.handler.call(("playing", event, p))
            })
            .map_err(|_| Failure::host("system", "controls"))
    }

    pub fn paint<'a>(
        &self,
        budgets: &'a Budgets,
        art: &Artwork,
    ) -> Result<(Vec<Quad>, Reservation<'a>)> {
        let (_, rows) = self.dispatch("paint", [-1.; 2], art)?;
        let (quads, _temporary) = self
            .vm
            .run(|_| crate::rows::paint(rows.unwrap(), budgets))
            .map_err(|_| Failure::host("frame_memory", "controls"))?;
        // Cache until the next System event, without occupying Game scratch
        // while simulation, corrections and presentation continue.
        let display = budgets
            .reserve(crate::Pool::Display, quads.capacity() * size_of::<Quad>())
            .map_err(|_| Failure::host("target_memory", "controls"))?;
        Ok((quads, display))
    }

    pub fn poll(&mut self, seats: &Seats, art: &Artwork) -> Result<bool> {
        if let Some(results) = &self.results
            && results.opened.elapsed() < RESULTS_LOCK
        {
            return Ok(false);
        }
        if self.poll_guide(seats) {
            return Ok(true);
        }
        if self.bindings.listening() {
            return Ok(false);
        }
        let mut pads = self.pads.iter_mut().zip(0..);
        match pads.find_map(|(pad, i)| pad.menu(i)) {
            Some("Menu") if self.results.is_none() => self.bindings.guide = None,
            Some("Rematch") if self.results.is_none() => return Ok(false),
            Some("Menu") | None => return Ok(false),
            Some(action) => self.action(action, [-1.; 2], art)?,
        }
        Ok(true)
    }

    fn poll_guide(&mut self, seats: &Seats) -> bool {
        let Some(g) = &mut self.bindings.guide else {
            return false;
        };
        if let Some(c) = &mut g.listening
            && let Some(button) = seats.capture_pad(g.seat, &mut c.pad)
        {
            self.message = self.bindings.bind_button(Some(button));
            // The new button is still held. Wait for its release.
            self.pads = Default::default();
            return true;
        }
        let state = self.sound.as_ref().map(|sound| sound.status());
        std::mem::replace(&mut self.device, state) != state
    }

    // Return whether the System surface changed. Window lifecycle events
    // (resize, redraw, close) still belong to the presentation host.
    pub fn event(
        &mut self,
        event: &WindowEvent,
        focused: bool,
        size: [u32; 2],
        art: &Artwork,
    ) -> Result<bool> {
        if self.bindings.capture(event, focused, &mut self.message) {
            return Ok(true);
        }
        let locked = self
            .results
            .as_ref()
            .is_some_and(|results| results.opened.elapsed() < RESULTS_LOCK);
        let action = match event {
            WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. } if locked => {
                return Ok(false);
            }
            WindowEvent::Focused(false)
            | WindowEvent::CursorLeft { .. }
            | WindowEvent::Resized(_) => {
                self.pointer = [-1.; 2];
                "blur"
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = (*position).into();
                return Ok(false);
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } if focused => {
                if state.is_pressed() {
                    "down"
                } else {
                    "up"
                }
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if focused && event.state.is_pressed() && !event.repeat => match event.physical_key {
                PhysicalKey::Code(KeyCode::ArrowLeft) => "Left",
                PhysicalKey::Code(KeyCode::ArrowRight) => "Right",
                PhysicalKey::Code(KeyCode::F5) if self.results.is_some() => "Rematch",
                PhysicalKey::Code(KeyCode::F9) if !self.bindings.listening() => {
                    if let Some(sound) = &self.sound {
                        sound.toggle();
                        return Ok(true);
                    }
                    return Ok(false);
                }
                _ => {
                    let Some(action) =
                        crate::desktop::navigation(&event.logical_key, event.physical_key)
                    else {
                        return Ok(false);
                    };
                    action
                }
            },
            _ => return Ok(false),
        };
        let point = crate::desktop::canvas(size)
            .pointer(self.pointer)
            .unwrap_or([-1.; 2]);
        self.action(action, point, art)?;
        Ok(true)
    }

    fn action(&mut self, event: &str, point: [f64; 2], art: &Artwork) -> Result<()> {
        let (request, _) = self.dispatch(event, point, art)?;
        let Some(request) = request else {
            return Ok(());
        };
        let invalid = |_| Failure::host("system", "controls");
        let op: String = request.get("binding").map_err(invalid)?;
        let audio = || {
            self.sound
                .as_ref()
                .ok_or_else(|| Failure::host("system", "controls"))
        };
        self.message = "";
        match op.as_str() {
            "rematch" => self.choose(Choice::Rematch),
            "quit" => self.choose(Choice::Quit),
            "launcher" => self.choose(Choice::Launcher),
            "close" if self.results.is_some() => self.choose(Choice::Stay),
            "close" => self.bindings.guide = None,
            "show" => {
                let g = self.bindings.guide.as_mut().unwrap();
                let seat: usize = request.get("seat").map_err(invalid)?;
                g.seat = seat - 1;
                g.help = (0, 0);
            }
            "master" => audio()?.toggle(),
            "reconnect" => audio()?.reconnect(),
            "levels" => {
                let sound = audio()?;
                let data: Table = request.get("levels").map_err(invalid)?;
                let levels = crate::audio::Levels {
                    music: data.get("music").map_err(invalid)?,
                    sfx: data.get("sfx").map_err(invalid)?,
                    music_muted: data.get("musicMuted").map_err(invalid)?,
                    sfx_muted: data.get("sfxMuted").map_err(invalid)?,
                };
                if !levels.valid() {
                    return Err(Failure::host("system", "controls"));
                }
                if sound.levels() != Some(levels) {
                    sound.set_levels(levels);
                    if self
                        .library
                        .as_ref()
                        .is_none_or(|lib| lib.save_audio(&levels).is_err())
                    {
                        self.message = "Could not save audio levels.";
                    }
                }
            }
            _ => {
                self.message = self
                    .bindings
                    .request(&op, &request, Some(art))
                    .err()
                    .unwrap_or("")
            }
        }
        Ok(())
    }

    pub fn profile(&self) -> &crate::local::Profile {
        &self.bindings.profile
    }
}

#[cfg(test)]
#[test]
fn online_guide_follows_admitted_cartridge_and_real_local_order() {
    use crate::local::Control;
    use ax_core::cartridge::export::build;
    crate::ax_compile_worker();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(
        root.join("ax.toml"),
        concat!(
            "entry='main.luau'\nactions=[['jump','button']]\n",
            "[controls]\njump={description='Jump the gap'}\n"
        ),
    )
    .unwrap();
    std::fs::write(
        root.join("main.luau"),
        "return {init=function() end,update=function() end,draw=function() end}",
    )
    .unwrap();
    let path = root.join("jump.axrom");
    build(root).unwrap().publish(&path).unwrap();
    let budgets = Budgets::new(32 << 20);
    let mut app = Launcher::new(&budgets).unwrap();
    app.open_library(root);
    app.select(path.clone()).unwrap();
    let schema = app.schema().unwrap();
    let digest = app.digest;
    let (_, mut art) = app.media();
    art.finish_upload();
    std::fs::remove_file(path).unwrap();
    app.back("");
    let mut panel = app
        .player(Controls::default(), digest, true, None)
        .live
        .menu
        .unwrap();
    let mut seats = Seats::<u8>::new(&schema, 2, 0).unwrap();
    seats.assign(&[2, 4], &[4, 2]);
    panel.open(&seats, Some(&[2, 4]), &art).unwrap();
    let shows = |p: &Playing, text: &str| {
        p.dispatch("paint", [-1.; 2], &art)
            .unwrap()
            .1
            .unwrap()
            .sequence_values::<Table>()
            .any(|r| r.unwrap().get::<String>(5).unwrap().contains(text))
    };
    let press = |p: &mut Playing, event| p.action(event, [-1.; 2], &art).unwrap();
    assert!(shows(&panel, "Leave match") && !shows(&panel, "Restart") && !shows(&panel, "Sound"));
    assert!(shows(&panel, "The match continues.") && !panel.pauses());
    for key in ["Down", "Down", "Enter"] {
        press(&mut panel, key);
    }
    assert!(shows(&panel, "Esc Disconnect") && !shows(&panel, "F5") && !shows(&panel, "F9"));
    assert!(shows(&panel, "F3 Connection details"));
    for key in ["Escape", "Up", "Enter"] {
        press(&mut panel, key);
    }
    assert!(shows(&panel, "Online controls    P4") && shows(&panel, "Jump the gap"));
    assert!(!shows(&panel, "Assign controllers"));
    press(&mut panel, "Enter");
    assert!(shows(&panel, "Online controls    P2"));
    for key in ["Down", "Enter", "Enter"] {
        press(&mut panel, key)
    }
    assert!(panel.bindings.listening());
    assert!(shows(&panel, "Esc Cancel") && !shows(&panel, "Enter Select"));
    panel.bindings.bind_button(Control::keyboard(KeyCode::F1));
    assert!(shows(&panel, "Change    F1"));
    for _ in 0..2 {
        press(&mut panel, "Escape")
    }
    for key in ["Down", "Enter"] {
        press(&mut panel, key)
    }
    assert!(shows(&panel, "Ctrl+F1"));
    for key in ["Escape", "Up", "Enter", "Down", "Enter", "Enter"] {
        press(&mut panel, key)
    }
    assert!(panel.bindings.listening());
    panel.bindings.bind_button(Control::keyboard(KeyCode::F3));
    for _ in 0..2 {
        press(&mut panel, "Escape")
    }
    for key in ["Down", "Enter"] {
        press(&mut panel, key)
    }
    let rows = panel.dispatch("paint", [-1.; 2], &art).unwrap().1.unwrap();
    let line = rows
        .sequence_values::<Table>()
        .map(|r| r.unwrap())
        .find(|r| {
            r.get::<String>(5)
                .unwrap()
                .contains("Ctrl+F3 Connection details")
        })
        .unwrap();
    let label = line.get::<String>(5).unwrap();
    assert!(8 + label.len() * 8 <= line.get::<usize>(3).unwrap());
    press(&mut panel, "Escape");
    press(&mut panel, "Escape");
    assert!(!panel.active());
    assert!(panel.profile().changed(1));
    assert_eq!(panel.profile(), &app.load_profile(&digest, &schema));
    assert!(!app.load_profile(&app.digest, &schema).changed(1));

    let sound = crate::audio::Playback::default();
    panel.attach_audio(sound.clone());
    panel.open(&seats, Some(&[2, 4]), &art).unwrap();
    for key in ["Down", "Down", "Enter", "Left", "Left", "Right"] {
        press(&mut panel, key);
    }
    assert!(shows(&panel, "Music    90%"));
    assert!(!panel.paint(&budgets, &art).unwrap().0.is_empty());
    let click = |p: &mut Playing, x, y| {
        for event in ["down", "up"] {
            p.action(event, [x, y], &art).unwrap();
        }
    };
    click(&mut panel, 370., 110.);
    assert!(shows(&panel, "SFX    100%    Muted"));
    click(&mut panel, 40., 144.);
    assert!(sound.muted());
    sound.toggle();
    assert!(!sound.muted() && sound.levels().unwrap().sfx_muted);
    click(&mut panel, 40., 163.);
    assert!(shows(&panel, "Sound connecting"));
    press(&mut panel, "Escape");
    assert!(panel.active() && shows(&panel, "Resume"));
    press(&mut panel, "Escape");
    assert!(!panel.active());

    let mut next = Launcher::new(&budgets).unwrap();
    next.open_library(root);
    let mut other = next
        .player(Controls::default(), [2; 32], false, None)
        .live
        .menu
        .unwrap();
    let reopened = crate::audio::Playback::default();
    other.attach_audio(reopened.clone());
    assert!(!reopened.muted() && reopened.levels() == sound.levels());
}

#[cfg(test)]
#[test]
fn results_offer_a_rematch_and_only_quit_a_game_opened_with_the_console() {
    use ax_core::{cartridge::export::build, game::Outcome};
    crate::ax_compile_worker();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(
        root.join("ax.toml"),
        "entry='main.luau'\nactions=[['jump','button']]\n",
    )
    .unwrap();
    std::fs::write(
        root.join("main.luau"),
        "return {init=function() end,update=function() end,draw=function() end}",
    )
    .unwrap();
    let path = root.join("jump.axrom");
    build(root).unwrap().publish(&path).unwrap();
    let budgets = Budgets::new(32 << 20);
    let result = |kind, teams, values: &[(u8, i32)]| MatchResult {
        tick: 0,
        outcome: Outcome {
            kind,
            teams,
            values: values.iter().copied().collect(),
        },
    };
    for (startup, online) in [(true, false), (false, false), (true, true)] {
        let mut app = Launcher::new(&budgets).unwrap();
        if startup {
            app.select_startup(path.clone(), true).unwrap();
        } else {
            app.select(path.clone()).unwrap();
        }
        let schema = app.schema().unwrap();
        let (_, mut art) = app.media();
        art.finish_upload();
        let mut panel = app
            .player(Controls::default(), app.digest, online, None)
            .live
            .menu
            .unwrap();
        let seats = Seats::<u8>::new(&schema, 2, 0).unwrap();
        let texts = |p: &Playing| -> Vec<String> {
            let rows = p.dispatch("paint", [-1.; 2], &art).unwrap().1.unwrap();
            rows.sequence_values::<Table>()
                .map(|r| r.unwrap().get::<String>(5).unwrap().trim().to_owned())
                .filter(|text| !text.is_empty())
                .collect()
        };
        for (outcome, want) in [
            (
                result(OutcomeKind::Scores, false, &[(1, 5), (2, 3)]),
                &["Match over", "P1", "5", "P2", "3"][..],
            ),
            (
                result(OutcomeKind::Ranks, false, &[(1, 2), (2, 1), (3, 3)]),
                &["P2 wins", "P1  #2", "P2  #1", "P3  #3"],
            ),
            (
                result(OutcomeKind::Winners, true, &[(2, 1)]),
                &["Team 2 wins"],
            ),
            (result(OutcomeKind::Draw, false, &[]), &["Draw"]),
        ] {
            panel.open_results(&seats, None, &art, &outcome).unwrap();
            assert!(!panel.paint(&budgets, &art).unwrap().0.is_empty());
            let shown = texts(&panel);
            assert_eq!(shown[..want.len()], *want);
            assert_eq!(shown.contains(&"Rematch".into()), !online);
            assert_eq!(shown.contains(&"Quit".into()), startup && !online);
            assert_eq!(shown.contains(&"Quit to My games".into()), !startup);
            // Never act on a button still held from the match.
            assert!(
                !panel
                    .poll(&Seats::new(&schema, 2, 0).unwrap(), &art)
                    .unwrap()
            );
            panel.action("Escape", [-1.; 2], &art).unwrap();
            assert_eq!(panel.take_choice(), Some(Choice::Stay));
            assert!(!panel.active() && !panel.awaits_result());
        }
        let draw = result(OutcomeKind::Draw, false, &[]);
        let mut choose = |events: &[&str]| {
            panel.open_results(&seats, None, &art, &draw).unwrap();
            for event in events {
                panel.action(event, [-1.; 2], &art).unwrap();
            }
            panel.take_choice()
        };
        if online {
            assert_eq!(choose(&["Rematch"]), None);
            assert_eq!(choose(&["Enter"]), Some(Choice::Stay));
            assert_eq!(choose(&["Down", "Enter"]), Some(Choice::Quit));
        } else {
            assert_eq!(choose(&["Enter"]), Some(Choice::Rematch));
            assert_eq!(choose(&["Rematch"]), Some(Choice::Rematch));
            assert_eq!(choose(&["Down", "Enter"]), Some(Choice::Stay));
            assert!(!app.leave());
            assert_eq!(choose(&["Up", "Enter"]), Some(Choice::Quit));
        }
        // An online room and a game picked from the library stay open.
        assert_eq!(app.leave(), startup && !online);
        // The pause menu stops only a local match and offers the same exits.
        panel.open(&seats, None, &art).unwrap();
        assert_eq!(panel.pauses(), !online);
        let shown = texts(&panel);
        for (label, want) in [
            ("Paused", !online),
            ("Restart", !online),
            ("AX launcher", startup && !online),
            ("Quit", startup && !online),
            ("Leave match", online),
        ] {
            assert_eq!(shown.contains(&label.into()), want, "{label}");
        }
        for (choice, steps) in [(Choice::Quit, 1), (Choice::Launcher, 2)] {
            if choice == Choice::Launcher && (online || !startup) {
                continue;
            }
            panel.open(&seats, None, &art).unwrap();
            for _ in 0..steps {
                panel.action("Up", [-1.; 2], &art).unwrap();
            }
            panel.action("Enter", [-1.; 2], &art).unwrap();
            assert_eq!(panel.take_choice(), Some(choice));
            assert_eq!(app.leave(), choice == Choice::Quit && startup && !online);
        }
        panel.close_window();
        assert_eq!(app.leave(), startup && !online);
    }
}
