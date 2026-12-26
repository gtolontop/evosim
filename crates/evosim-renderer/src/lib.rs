//! A window on the jungle, to watch the lizards climb.

mod lizard;
mod paint;
mod scenery;

use std::path::PathBuf;

use bevy::{
    prelude::*,
    render::{
        camera::ScalingMode,
        view::{
            screenshot::{save_to_disk, Screenshot, ScreenshotCaptured},
            NoFrustumCulling,
        },
    },
    sprite::AlphaMode2d,
};
use evosim_core::{body::PELVIS, Creature, Tree, DT, GROUND_Y, TRUNK_HALF_WIDTH};
use evosim_genetics::Genome;

use paint::{rgb, Painter};

/// Metres visible from the bottom to the top of the window.
const VIEW_HEIGHT: f32 = 9.0;
/// Seconds spent looking at the result before starting again.
const PAUSE_AT_THE_END: f32 = 2.0;
const SPEEDS: [f32; 5] = [0.1, 0.25, 0.5, 1.0, 2.0];
const NORMAL_SPEED: usize = 3;

/// From the left of the window to the labels, in pixels.
const MARGIN: f32 = 36.0;
const INK: u32 = 0x17301f;
const WORSE: u32 = 0xa32414;

/// The champion of one generation.
pub struct Champion {
    pub generation: u32,
    /// Metres climbed in ten seconds, on average over the exam trees.
    pub height: f32,
    pub genome: Genome,
}

/// Returns the champions born since the last call.
pub type News = Box<dyn FnMut() -> Vec<Champion> + Send + Sync>;

/// What to show in the window.
pub struct Show {
    /// From the oldest to the latest. Must not be empty.
    pub champions: Vec<Champion>,
    /// Index of the first one to show.
    pub start: usize,
    /// Whether to show bones and muscles.
    pub xray: bool,
    /// Follow a run in progress, moving on to the latest champion after each climb.
    pub news: Option<News>,
    /// Take a picture at this time of the climb, in seconds, then exit.
    pub screenshot: Option<(PathBuf, f32)>,
}

/// Opens the window. Returns once it is closed.
pub fn watch(show: Show) {
    let mut stage = Stage {
        creature: Creature::new(&show.champions[show.start].genome, &Tree::exam(0)),
        tree: 0,
        champions: show.champions,
        current: show.start,
        previous: None,
        xray: show.xray,
        paused: false,
        speed: NORMAL_SPEED,
        pending: 0.0,
        ended_for: 0.0,
    };

    let window =
        Window { title: "evosim".into(), resolution: (1280.0_f32, 720.0_f32).into(), ..default() };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }))
        .add_systems(Startup, (load_font, (scenery::spawn, spawn_stage)).chain());

    if let Some((path, seconds)) = show.screenshot {
        while stage.creature.time() < seconds && !stage.creature.is_finished() {
            stage.creature.step();
        }
        stage.paused = true;
        app.insert_resource(Picture { path, frame: 0 }).add_systems(Update, take_picture);
    }
    if let Some(news) = show.news {
        app.insert_resource(Feed { news, timer: Timer::from_seconds(1.0, TimerMode::Repeating) })
            .add_systems(Update, read_news.before(live));
    }

    app.insert_resource(stage)
        .add_systems(
            Update,
            (read_keys, live, draw_lizard, follow_lizard, draw_curve, update_texts).chain(),
        )
        .run();
}

#[derive(Resource)]
struct Stage {
    champions: Vec<Champion>,
    current: usize,
    /// The one shown before, to compare with.
    previous: Option<usize>,
    /// Number of the exam tree.
    tree: u32,
    creature: Creature,
    xray: bool,
    paused: bool,
    /// Index in [`SPEEDS`].
    speed: usize,
    /// Time not simulated yet.
    pending: f32,
    ended_for: f32,
}

impl Stage {
    fn show(&mut self, index: usize) {
        if index != self.current {
            self.previous = Some(self.current);
        }
        self.current = index;
        self.creature = Creature::new(&self.champions[index].genome, &Tree::exam(self.tree));
        self.pending = 0.0;
        self.ended_for = 0.0;
    }
}

#[derive(Resource)]
struct Feed {
    news: News,
    timer: Timer,
}

fn read_news(time: Res<Time>, mut feed: ResMut<Feed>, mut stage: ResMut<Stage>) {
    if feed.timer.tick(time.delta()).just_finished() {
        stage.champions.extend((feed.news)());
    }
}

#[derive(Resource)]
struct Geist(Handle<Font>);

fn load_font(mut commands: Commands, mut fonts: ResMut<Assets<Font>>) {
    let bytes = include_bytes!("../font/Geist-Medium.ttf").to_vec();
    let font = Font::try_from_bytes(bytes).expect("the built-in font is valid");
    commands.insert_resource(Geist(fonts.add(font)));
}

#[derive(Component)]
struct LizardMesh;

#[derive(Component)]
struct CurveMesh;

#[derive(Component)]
enum Label {
    Generation,
    Height,
    /// How much better or worse than the champion shown before.
    Change,
}

fn spawn_stage(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    font: Res<Geist>,
) {
    let material = materials.add(ColorMaterial { alpha_mode: AlphaMode2d::Blend, ..default() });
    // Their shapes change all the time, so Bevy cannot know when they are off screen.
    let mut moving_mesh = || {
        let mesh = meshes.add(Painter::default().into_mesh());
        (Mesh2d(mesh), MeshMaterial2d(material.clone()), NoFrustumCulling)
    };
    commands.spawn((LizardMesh, moving_mesh()));

    let projection = OrthographicProjection {
        scaling_mode: ScalingMode::FixedVertical { viewport_height: VIEW_HEIGHT },
        ..OrthographicProjection::default_2d()
    };
    commands.spawn((Camera2d, projection)).with_child((
        CurveMesh,
        moving_mesh(),
        Transform::from_xyz(0.0, 0.0, 10.0),
    ));

    let corner = Node {
        position_type: PositionType::Absolute,
        top: Val::Px(28.0),
        left: Val::Px(MARGIN),
        flex_direction: FlexDirection::Column,
        ..default()
    };
    commands.spawn(corner).with_children(|corner| {
        for (label, size) in
            [(Label::Generation, 20.0), (Label::Height, 64.0), (Label::Change, 20.0)]
        {
            corner.spawn((
                label,
                Text::default(),
                TextFont { font: font.0.clone(), font_size: size, ..default() },
                TextColor(rgb(INK)),
            ));
        }
    });
}

fn read_keys(keys: Res<ButtonInput<KeyCode>>, mut stage: ResMut<Stage>) {
    let last = stage.champions.len() - 1;
    if keys.just_pressed(KeyCode::ArrowRight) && stage.current < last {
        let next = stage.current + 1;
        stage.show(next);
    }
    if keys.just_pressed(KeyCode::ArrowLeft) && stage.current > 0 {
        let previous = stage.current - 1;
        stage.show(previous);
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        stage.speed = (stage.speed + 1).min(SPEEDS.len() - 1);
    }
    if keys.just_pressed(KeyCode::ArrowDown) {
        stage.speed = stage.speed.saturating_sub(1);
    }
    if keys.just_pressed(KeyCode::KeyX) {
        stage.xray = !stage.xray;
    }
    if keys.just_pressed(KeyCode::Space) {
        stage.paused = !stage.paused;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        let current = stage.current;
        stage.show(current);
    }
}

fn live(time: Res<Time>, feed: Option<Res<Feed>>, mut stage: ResMut<Stage>) {
    if stage.paused {
        return;
    }
    if stage.creature.is_finished() {
        stage.ended_for += time.delta_secs();
        if stage.ended_for > PAUSE_AT_THE_END {
            let next = if feed.is_some() { stage.champions.len() - 1 } else { stage.current };
            stage.tree += 1;
            stage.show(next);
        }
        return;
    }
    // Same fixed step as during evolution, so the climb is exactly the same.
    stage.pending += time.delta_secs().min(0.1) * SPEEDS[stage.speed];
    while stage.pending >= DT && !stage.creature.is_finished() {
        stage.creature.step();
        stage.pending -= DT;
    }
}

fn draw_lizard(
    stage: Res<Stage>,
    mesh: Single<&Mesh2d, With<LizardMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let mut painter = Painter::default();
    scenery::draw_patches(&mut painter, stage.creature.tree());
    lizard::draw(&mut painter, &stage.creature, stage.xray);
    scenery::draw_falling_branches(&mut painter, &stage.creature);
    meshes.insert(&mesh.0, painter.into_mesh());
}

/// The climb of every generation so far, under the labels.
fn draw_curve(
    stage: Res<Stage>,
    window: Single<&Window>,
    projection: Single<&OrthographicProjection, With<Camera2d>>,
    mesh: Single<&Mesh2d, With<CurveMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    /// In pixels, like the labels.
    const PLACE: Rect = Rect { min: Vec2::new(MARGIN, 186.0), max: Vec2::new(280.0, 246.0) };
    const POINTS: usize = 120;

    let champions = &stage.champions;
    let last = champions.len() - 1;
    let highest = champions.iter().map(|c| c.height).fold(1.0, f32::max);
    let pixel = VIEW_HEIGHT / window.height();
    let corner = Vec2::new(projection.area.min.x, projection.area.max.y);
    let at = |index: usize| {
        let x = PLACE.min.x + PLACE.width() * index as f32 / last.max(1) as f32;
        let y = PLACE.max.y - PLACE.height() * champions[index].height.max(0.0) / highest;
        corner + Vec2::new(x, -y) * pixel
    };

    let steps = last.clamp(1, POINTS);
    let line: Vec<(Vec2, f32)> =
        (0..=steps).map(|i| (at(last * i / steps), 1.25 * pixel)).collect();
    let mut painter = Painter::default();
    painter.ribbon(&line, rgb(INK), rgb(INK));
    painter.circle(at(stage.current), 5.0 * pixel, rgb(INK));
    meshes.insert(&mesh.0, painter.into_mesh());
}

fn follow_lizard(
    stage: Res<Stage>,
    time: Res<Time>,
    camera: Single<&mut Transform, With<Camera2d>>,
    mut layers: Query<(&scenery::Layer, &mut Transform), Without<Camera2d>>,
    mut placed: Local<bool>,
) {
    let mut camera = camera.into_inner();
    let lowest = GROUND_Y - 1.2 + VIEW_HEIGHT * 0.5;
    let target = (stage.creature.height() + 0.4).max(lowest);
    let blend = if *placed { 1.0 - (-6.0 * time.delta_secs()).exp() } else { 1.0 };
    *placed = true;
    camera.translation.y += (target - camera.translation.y) * blend;
    // Some lizards take off, very fast and away from the tree.
    let x = stage.creature.position(PELVIS).x;
    let aside = if x.abs() > TRUNK_HALF_WIDTH + 1.0 { x } else { 0.0 };
    camera.translation.x += (aside - camera.translation.x) * blend;
    let near = |at: f32, wanted: f32| at.clamp(wanted - 2.0, wanted + 2.0);
    if aside != 0.0 {
        camera.translation.x = near(camera.translation.x, aside);
        camera.translation.y = near(camera.translation.y, target);
    }

    for (layer, mut transform) in &mut layers {
        // Layers are drawn as seen from the ground, except the sky, which is centred.
        let origin = if layer.follow == 1.0 { 0.0 } else { lowest };
        if layer.follow > 0.0 {
            transform.translation.x = camera.translation.x;
        }
        transform.translation.y = (camera.translation.y - origin) * layer.follow;
    }
}

fn update_texts(stage: Res<Stage>, mut labels: Query<(&Label, &mut Text, &mut TextColor)>) {
    let champion = &stage.champions[stage.current];
    for (label, mut text, mut color) in &mut labels {
        text.0 = match label {
            Label::Generation => format!("Generation {}", champion.generation),
            Label::Height => format!("{:.1} m", stage.creature.height()),
            Label::Change => {
                let average = format!("average {:.1} m", champion.height);
                let Some(previous) = stage.previous.map(|i| &stage.champions[i]) else {
                    text.0 = average;
                    continue;
                };
                let change = champion.height - previous.height;
                color.0 = rgb(if change < -0.05 { WORSE } else { INK });
                format!("{average}  {change:+.1}")
            }
        };
    }
}

#[derive(Resource)]
struct Picture {
    path: PathBuf,
    frame: u32,
}

/// Leaves the window a few frames to load, then saves what it shows.
fn take_picture(mut commands: Commands, mut picture: ResMut<Picture>) {
    picture.frame += 1;
    if picture.frame == 30 {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(picture.path.clone()))
            .observe(|_: Trigger<ScreenshotCaptured>, mut exit: EventWriter<AppExit>| {
                exit.send(AppExit::Success);
            });
    }
}
