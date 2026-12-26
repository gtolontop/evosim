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
    sprite::{AlphaMode2d, Anchor},
};
use evosim_core::{body::PELVIS, Creature, DT, GROUND_Y};
use evosim_genetics::Genome;

use paint::{rgb, Painter};

/// Metres visible from the bottom to the top of the window.
const VIEW_HEIGHT: f32 = 9.0;
/// Seconds spent looking at the result before starting again.
const PAUSE_AT_THE_END: f32 = 2.0;
const SPEEDS: [f32; 5] = [0.1, 0.25, 0.5, 1.0, 2.0];
const NORMAL_SPEED: usize = 3;

/// What to show in the window.
pub struct Show {
    /// Generation and genome of each lizard. Must not be empty.
    pub lizards: Vec<(u32, Genome)>,
    /// Index of the first one to show.
    pub start: usize,
    /// Whether to show bones and muscles.
    pub xray: bool,
    /// Take a picture at this time of the climb, in seconds, then exit.
    pub screenshot: Option<(PathBuf, f32)>,
}

/// Opens the window. Returns once it is closed.
pub fn watch(show: Show) {
    let mut stage = Stage {
        creature: Creature::new(&show.lizards[show.start].1),
        lizards: show.lizards,
        current: show.start,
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
        .add_systems(Startup, (scenery::spawn, spawn_stage));

    if let Some((path, seconds)) = show.screenshot {
        while stage.creature.time() < seconds && !stage.creature.is_finished() {
            stage.creature.step();
        }
        stage.paused = true;
        app.insert_resource(Picture { path, frame: 0 }).add_systems(Update, take_picture);
    } else {
        app.add_systems(Startup, spawn_help);
    }

    app.insert_resource(stage)
        .add_systems(Update, (read_keys, live, draw_lizard, follow_lizard, update_texts).chain())
        .run();
}

#[derive(Resource)]
struct Stage {
    lizards: Vec<(u32, Genome)>,
    current: usize,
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
        self.current = index;
        self.creature = Creature::new(&self.lizards[index].1);
        self.pending = 0.0;
        self.ended_for = 0.0;
    }
}

#[derive(Component)]
struct LizardMesh;

#[derive(Component)]
struct HeightTag;

#[derive(Component)]
enum Panel {
    Body,
    Run,
}

fn spawn_stage(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let projection = OrthographicProjection {
        scaling_mode: ScalingMode::FixedVertical { viewport_height: VIEW_HEIGHT },
        ..OrthographicProjection::default_2d()
    };
    commands.spawn((Camera2d, projection));

    let material = ColorMaterial { alpha_mode: AlphaMode2d::Blend, ..default() };
    commands.spawn((
        LizardMesh,
        Mesh2d(meshes.add(Painter::default().into_mesh())),
        MeshMaterial2d(materials.add(material)),
        // Its shape changes all the time, so Bevy cannot know when it is off screen.
        NoFrustumCulling,
    ));
    commands.spawn((
        HeightTag,
        Text2d::default(),
        TextFont { font_size: 44.0, ..default() },
        Anchor::Center,
        Transform::from_scale(Vec3::splat(0.0065)),
    ));

    let corner = Node { position_type: PositionType::Absolute, top: Val::Px(18.0), ..default() };
    let left = Node { left: Val::Px(20.0), ..corner.clone() };
    let right = Node { right: Val::Px(20.0), ..corner };
    for (panel, node, justify) in
        [(Panel::Body, left, JustifyText::Left), (Panel::Run, right, JustifyText::Right)]
    {
        commands.spawn(sign(node)).with_child((
            panel,
            Text::default(),
            TextFont { font_size: 20.0, ..default() },
            TextLayout::new_with_justify(justify),
        ));
    }
}

/// A dark rounded box for some text.
fn sign(node: Node) -> impl Bundle {
    (
        Node { padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)), ..node },
        BackgroundColor(rgb(0x1e2a22).with_alpha(0.72)),
        BorderRadius::all(Val::Px(8.0)),
    )
}

fn spawn_help(mut commands: Commands) {
    let node = Node {
        position_type: PositionType::Absolute,
        bottom: Val::Px(14.0),
        left: Val::Px(20.0),
        ..default()
    };
    commands.spawn(sign(node)).with_child((
        Text::new("Left/Right: generation   Up/Down: speed   X: x-ray   Space: pause   R: restart"),
        TextFont { font_size: 15.0, ..default() },
    ));
}

fn read_keys(keys: Res<ButtonInput<KeyCode>>, mut stage: ResMut<Stage>) {
    let last = stage.lizards.len() - 1;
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

fn live(time: Res<Time>, mut stage: ResMut<Stage>) {
    if stage.paused {
        return;
    }
    if stage.creature.is_finished() {
        stage.ended_for += time.delta_secs();
        if stage.ended_for > PAUSE_AT_THE_END {
            let current = stage.current;
            stage.show(current);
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
    tag: Single<(&mut Transform, &mut Text2d), With<HeightTag>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let creature = &stage.creature;
    let mut painter = Painter::default();
    lizard::draw(&mut painter, creature, stage.xray);

    // The height, in a small sign pointing at the lizard.
    let center = Vec2::new(creature.position(PELVIS).x - 2.1, creature.height());
    let half = Vec2::new(0.58, 0.2);
    let color = rgb(0x1e2a22).with_alpha(0.85);
    painter.rect(center - half, center + half, color);
    let edge = center + Vec2::X * half.x;
    painter.triangle([edge - Vec2::Y * 0.1, edge + Vec2::X * 0.13, edge + Vec2::Y * 0.1], color);

    let (mut transform, mut text) = tag.into_inner();
    transform.translation = center.extend(1.0);
    text.0 = format!("{:.1} m", creature.height());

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

    for (layer, mut transform) in &mut layers {
        // Layers are drawn as seen from the ground, except the sky, which is centred.
        let origin = if layer.follow == 1.0 { 0.0 } else { lowest };
        transform.translation.y = (camera.translation.y - origin) * layer.follow;
    }
}

fn update_texts(stage: Res<Stage>, mut panels: Query<(&Panel, &mut Text)>) {
    let creature = &stage.creature;
    let phenotype = creature.phenotype();
    for (panel, mut text) in &mut panels {
        text.0 = match panel {
            Panel::Body => format!(
                "cycle   {:.2} s\nenergy  {:.0}\nmuscle  {:.1}",
                phenotype.period,
                creature.evaluation().energy,
                phenotype.muscle_mass(),
            ),
            Panel::Run => {
                let speed = SPEEDS[stage.speed];
                let speed = if speed == 1.0 { String::new() } else { format!("  x{speed}") };
                format!(
                    "Generation {}\n{:.1} s{speed}",
                    stage.lizards[stage.current].0,
                    creature.time()
                )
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
